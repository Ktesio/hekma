//! The Windows [`ProcessBackend`] (spine AD-4) — one Job Object per instance.
//!
//! Every Agent Instance is spawned and then assigned to its OWN Job Object. An
//! ATTACHED (supervised) spawn configures the job with
//! `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: stopping terminates the whole job with
//! `TerminateJobObject`, which kills EVERY process in the job — the parent agent
//! and any child processes it spawned — the Windows equivalent of the Unix
//! process-group kill behind AC3 "no process of the instance survives"; closing
//! the job handle (on drop) also kills the tree, so a dropped handle never leaks
//! processes. A DETACHED spawn (story 12-1 AMENDMENT, `kt agent start --detach`)
//! gets the SAME job but WITHOUT kill-on-close: the job exists purely so a
//! `stop` escalation's `TerminateJobObject` still reaches the whole tree
//! (descendants included — parity with Unix `killpg`), while closing the handle
//! at engine exit kills NOTHING and the child survives to be re-adopted via the
//! unchanged fingerprint path.
//!
//! This module is the allowlisted home for OS-conditional code (it is
//! `#[cfg(windows)]`-gated at its `mod` declaration in `backends/mod.rs`). It
//! uses raw `windows-sys` Job-Object FFI.
//!
//! ## Assign-after-spawn race (documented `[ASSUMPTION]`)
//!
//! `std::process::Command` does not expose the child's main-thread handle, so a
//! `CREATE_SUSPENDED` + resume dance is not possible with std alone. We instead
//! spawn the child and assign it to the job IMMEDIATELY (before it does
//! meaningful work). Any descendant the child spawns AFTER assignment is in the
//! job and dies with it; the sub-millisecond window before assignment is
//! acceptable for the runner's supervised agents (and the test agent sleeps
//! before spawning children, so assignment always wins). `TerminateJobObject`
//! plus kill-on-close guarantee the parent + all post-assignment descendants
//! die. This mirrors how established Job-Object supervisors handle the std
//! limitation.
//!
//! ## Graceful shutdown on Windows (documented `[ASSUMPTION]`)
//!
//! A console agent has no portable "please shut down" signal equivalent to
//! SIGTERM that std can deliver to an arbitrary child. This backend therefore
//! implements the graceful step as "give the process the window to exit on its
//! own, then terminate the job": it waits up to `graceful_window` for the
//! process to exit, and if it has not, escalates to `TerminateJobObject`
//! (`forced == true`), then CONFIRMS death bounded to
//! [`crate::ports::KILL_CONFIRM_TIMEOUT`] (fix pass, review of #80 follow-up
//! — the CRITICAL finding: a thread stuck in kernel-mode I/O is not
//! terminated until it returns to user mode, so termination can be sent
//! successfully yet the process still not actually exit for a while — see
//! that constant's docs). If the process exits within the graceful window,
//! the stop is graceful (`forced == false`). Richer graceful mechanisms (a
//! `CTRL_BREAK_EVENT` to the process group, or an adapter-specific shutdown
//! request) are a later refinement; the no-survivor guarantee is unchanged.
//!
//! ## Cooperative best-effort pause/resume (documented `[ASSUMPTION]`, AD-4)
//!
//! Windows has NO clean GUARANTEED whole-process suspend from `std`: the closest
//! primitives (`NtSuspendProcess`, or per-thread `SuspendThread` enumeration) are
//! undocumented / brittle, and `std::process::Command` does not even expose the
//! child's thread handles. Per AD-4 the honest Windows pause is therefore
//! **adapter-cooperative only** — never an undocumented suspend API. So
//! [`WindowsBackend::pause`] / [`WindowsBackend::resume`] succeed WITHOUT a hard
//! suspension: they are no-ops that report success. This is honest because the
//! engine only ever calls the backend pause/resume on the GUARANTEED dispatch
//! path; on Windows the mock/manifest declare pause `best-effort`, which the
//! SUPERVISOR handles by transitioning state AND emitting a VISIBLE best-effort
//! qualifier (a `pause-best-effort` transition cause + a CLI stderr note) — the
//! qualifier, not a silent fake in the backend, is what makes it "surfaced not
//! silent". These methods are BEHAVIOR-verified only on the `windows-latest` CI
//! matrix; on Unix hosts they are compile-checked only.
//!
//! ## Start-time fingerprint + orphan adoption (story 1-6, spine AD-5)
//!
//! [`WindowsBackend::fingerprint`] reads the process CREATION TIME via the
//! documented `GetProcessTimes` (a `FILETIME`, folded to a u64 of 100ns ticks) —
//! stable per process, different across a PID reuse. [`WindowsBackend::adopt`]
//! re-opens a live pid with `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION |
//! PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)` and compares its creation time to
//! the recorded
//! fingerprint (the PID-reuse guard); a match yields an ADOPTED handle that holds
//! the process HANDLE (no Job — the process is already running and may already be
//! in one), so a subsequent `stop` uses `TerminateProcess` on that handle. No
//! undocumented API. Behavior-verified on the `windows-latest` CI leg;
//! compile-checked on Unix.

use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetHandleInformation, SetHandleInformation, FILETIME, HANDLE, HANDLE_FLAG_INHERIT,
    WAIT_FAILED, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Console::{
    GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, TerminateProcess, WaitForSingleObject,
    CREATE_NEW_PROCESS_GROUP, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE,
};

#[cfg(test)]
use crate::ports::LogCaptureMode;
use crate::ports::{
    write_stdin_bounded, BackendError, LogCapture, ProcessBackend, ProcessFingerprint,
    ProcessStatus, SecretError, SharedLogTailer, SpawnSpec, StdinState, StopOutcome,
    KILL_CONFIRM_TIMEOUT, STDIN_WRITE_TIMEOUT,
};

/// `STILL_ACTIVE` (259): the exit code a process reports while still running.
const STILL_ACTIVE: u32 = 259;

/// How often the graceful-stop wait polls for the process to exit.
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// AI-14 (loop 2): how many times the spawn path attempts the creation-time
/// read before failing closed, and how long it waits between attempts — enough
/// to absorb the spawn-race window without masking a genuine platform outage.
const START_TIME_READ_ATTEMPTS: usize = 3;
const START_TIME_READ_RETRY_DELAY: Duration = Duration::from_millis(10);

/// A running process on Windows.
///
/// For a FRESHLY SPAWNED ATTACHED process, `child` is `Some` and `job` owns the
/// process tree (kill-on-close configured). For an ADOPTED process (story 1-6,
/// re-acquired on engine start), `child` is `None`, `job` is null, and
/// `adopted` holds a process HANDLE opened via `OpenProcess` (for liveness +
/// `TerminateProcess`) — this engine is not the parent, so it holds no reap-able
/// [`Child`] and did not create a job. For a DETACHED spawned process (story
/// 12-1 AMENDMENT), `child` is `Some` and `job` is NON-null but carries NO
/// kill-on-close — the job exists only so a `stop` escalation's
/// `TerminateJobObject` reaches the whole tree (descendants included, parity
/// with the Unix process-group kill); closing the job handle at drop or engine
/// exit kills NOTHING (no kill-on-close), which IS the disarm that lets the
/// child survive to be re-adopted. Dropping any form releases its OS handles;
/// only the ATTACHED job'd form kills the tree (via kill-on-close).
pub struct WindowsProcess {
    /// The owned child handle if THIS engine spawned the process (drives
    /// waits/exit-code). `None` for an adopted process (not our child).
    child: Option<Child>,
    /// The Job Object handle for a spawned process — kill-on-close CONFIGURED
    /// for an attached spawn (the supervised no-survivor guarantee), created
    /// WITHOUT kill-on-close for a detached spawn (story 12-1 AMENDMENT: it
    /// exists only as the `stop` escalation's tree-kill target); null for an
    /// adopted one.
    job: HANDLE,
    /// The opened process HANDLE for an ADOPTED process (liveness +
    /// TerminateProcess); null for a spawned one (which uses its Child/job).
    adopted: HANDLE,
    /// The child pid, cached for diagnostics and the 1-6 adoption fingerprint.
    pid: u32,
    /// The verified process creation-time token (spine AD-5) — the write-ahead
    /// fingerprint's PID-reuse guard. AI-14: captured + VERIFIED at spawn (a
    /// failed read FAILS the spawn, so the engine's own paths never record the
    /// `0` sentinel) or at adoption (`adopt` returns `None` when it cannot read
    /// one). Windows adopted-handle liveness uses the opened process HANDLE (no
    /// start-time re-check needed — parity with the Unix backend's spawned-path
    /// reasoning), so this field exists to make [`WindowsBackend::fingerprint`]
    /// return exactly the token the spawn/adopt verified, never a second,
    /// separately-fallible read that could silently produce `0`.
    start_time: u64,
    /// The child's stdin channel state (story 4.1, spine AD-12; fix pass —
    /// CRITICAL/HIGH findings, review of #79). `Live` only for a FRESHLY
    /// SPAWNED process whose declared `Capability::Interaction` was
    /// `Guaranteed`/`BestEffort` on this OS (`SpawnSpec::pipe_stdin`);
    /// `NoPipe` for an ADOPTED process (a pipe handle cannot be recovered
    /// from a bare PID — no undocumented API; parity with the Unix backend
    /// and this module's own pause `[ASSUMPTION]` precedent) or a freshly
    /// spawned one that was never piped (interaction `Unsupported`);
    /// `TimedOut` once a bounded write on this handle has exceeded
    /// [`STDIN_WRITE_TIMEOUT`] and can never be safely retried. `send_input`
    /// on anything but a `Live` state must therefore fail honestly
    /// (`EngineError::InteractionUnavailable` /
    /// `EngineError::InteractionTimedOut`), never silently succeed.
    stdin: StdinState,
    /// The output-capture pipeline handle (story 4-2, AD-12; fix pass,
    /// review of #80), if this handle has one. `Some` for a FRESHLY SPAWNED
    /// handle whenever the caller gave us somewhere to capture; `None` for
    /// an ADOPTED process — no live tailer thread survives the engine
    /// process that spawned it (parity with `stdin`'s `NoPipe`-on-
    /// adoption). Not a functional gap for `kt agent logs`/`--follow`
    /// (AC-H): reading only needs the crash-immune raw FILES, which the
    /// agent process itself keeps writing to directly (never through any
    /// engine-held handle) for as long as it lives.
    log_capture: Option<LogCapture>,
    /// Story 14-1 (spine AD-19): the child's stdout read half when
    /// [`SpawnSpec::pipe_stdout`] was set — the `acp` transport's protocol
    /// stream, held until the supervisor takes it via
    /// [`ProcessBackend::take_stdout`]. `None` for every other spawn (file
    /// redirect) and for every adopted handle.
    stdout: Option<ChildStdout>,
}

// The raw Job / process HANDLEs are owned OS resources this struct is solely
// responsible for; it is safe to move across threads (tokio's blocking pool).
unsafe impl Send for WindowsProcess {}

impl Drop for WindowsProcess {
    /// Fix pass (review of #80): ALSO signals the output-capture pipeline's
    /// background tailer thread to stop (one final catch-up pass, then
    /// exit) — unconditionally, mirroring the Unix backend's identical
    /// addition. Purely local bookkeeping; the agent process's crash
    /// resilience comes entirely from the raw capture files being direct,
    /// engine-independent OS redirects, never from this signal.
    ///
    /// Story 12-1 AMENDMENT (review loop 1): a DETACHED spawned handle (child
    /// `Some`, job non-null WITHOUT kill-on-close, adopted null) drops WITHOUT
    /// killing anything — closing a job that never had kill-on-close armed
    /// terminates nothing, and a bare `Child` drop never terminates the
    /// process, which is precisely the disarm that lets the child outlive this
    /// engine and be re-adopted later. (The pre-amendment draft reached the
    /// same disarm by creating NO job at all — that variant also disarmed the
    /// `stop` escalation's descendant reach, which the job-without-kill-on-
    /// close shape restores.)
    fn drop(&mut self) {
        if let Some(capture) = &self.log_capture {
            capture.signal_stop();
        }
        // Spawned ATTACHED: closing the job handle kills the tree
        // (kill-on-close), then releases it. Spawned DETACHED: the same close
        // only RELEASES the job (no kill-on-close — the disarm). Adopted:
        // SIGKILL-equivalent is not applied on drop for a process we merely
        // re-opened (parity with Unix would kill it; but on Windows an adopted
        // process has no job, and the cross-lifetime handle is dropped at
        // engine shutdown — we terminate it in `stop`, and on drop we only
        // release the opened handle so we do not leak it). Best-effort.
        if !self.job.is_null() {
            unsafe {
                CloseHandle(self.job);
            }
            self.job = std::ptr::null_mut();
        }
        if !self.adopted.is_null() {
            unsafe {
                CloseHandle(self.adopted);
            }
            self.adopted = std::ptr::null_mut();
        }
    }
}

/// The Windows process backend (AD-4).
///
/// Stateless — each running process is owned by its [`WindowsProcess`] handle.
/// Constructed via [`crate::backends::current`].
#[derive(Clone, Debug, Default)]
pub struct WindowsBackend {
    tailer: SharedLogTailer,
}

impl WindowsBackend {
    /// Construct the backend with its engine-owned O(1) adaptive log tailer.
    pub fn new() -> Self {
        WindowsBackend {
            tailer: SharedLogTailer::new(),
        }
    }
}

/// The OS-baseline environment FLOOR (review finding 7): the variables an
/// `inherit_env: false` child keeps BEYOND its declared mappings — the
/// plumbing the Windows CRT/process startup reads (`SystemRoot`,
/// `SystemDrive`, `ComSpec`) plus temp dirs (`TEMP`, `TMP`), program
/// resolution (`PATH`), and the home directory (`HOME` — not set by Windows
/// itself, but the de-facto plumbing every POSIX-derived toolchain the child
/// may shell out to reads: Git-for-Windows, MSYS, SSH, node/python CLIs).
/// Stripping them breaks real children outright. NOT host-environment
/// leakage: the declared-env contract is unchanged for everything else (see
/// the spawn guard + docs/commands.md). Mirrors the Unix backend's identical
/// floor shape (`PATH`, `HOME`).
const ENV_FLOOR: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "ComSpec",
    "TEMP",
    "TMP",
    "PATH",
    "HOME",
];

/// Make `path` owner-only: on Windows a fresh file in the user's profile
/// already is (the secrets file's documented portable posture), so this
/// changes nothing.
pub fn restrict_to_owner(_path: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}

/// Story 22-2: Windows — nothing is changed (crash-report behaviour is
/// documented per OS in the hosting docs).
pub fn harden_host_memory() -> Result<(), String> {
    Ok(())
}

/// The home-pointing variables home isolation rewrites (story 22-2; see
/// `backends::isolated_home_env_vars`). The profile variables, matched
/// case-insensitively by the spawn (like the floor itself); tools that
/// reach the known-folder APIs bypass them, which the docs name as the
/// residual limit.
pub fn isolated_home_env_vars() -> &'static [&'static str] {
    &["USERPROFILE", "APPDATA", "LOCALAPPDATA", "HOME"]
}

impl WindowsBackend {
    /// Construct the backend.
    pub fn new() -> Self {
        WindowsBackend
    }
}

impl ProcessBackend for WindowsBackend {
    type Handle = WindowsProcess;

    fn spawn(&self, spec: &SpawnSpec) -> Result<Self::Handle, BackendError> {
        // EVERY spawn — attached or DETACHED — gets a Job Object, and the child
        // is assigned to it (story 12-1 AMENDMENT, review loop 1). What differs
        // is ONE limit flag:
        //
        // * ATTACHED: `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` is armed, so a
        //   dropped handle (or a crash of the engine) tears down the tree —
        //   the supervised no-survivor guarantee.
        // * DETACHED: the job is created with NO limits — kill-on-close is
        //   deliberately never armed, so closing the job handle at engine exit
        //   (or a Drop) kills NOTHING and the child survives to be re-adopted.
        //   The job still exists so a `stop` escalation can
        //   `TerminateJobObject` the WHOLE tree — parent AND descendants —
        //   exactly like the Unix backend's process-group kill. The first
        //   (reverted) draft skipped the job entirely for detached spawns;
        //   that leaked descendants on a detached force-stop (terminate only
        //   reaches the direct child via `TerminateProcess`) — the platform-
        //   asymmetric gap this closes. There is no breakaway needed: the
        //   child never LEAVES the job; the job just never kills it on close.
        //
        // The trade stays honest and documented: until re-adoption a detached
        // child has no crash detection / enforcement, and a hard engine crash
        // cannot reap it (no kill-on-close) — adoption is the recovery, exactly
        // as on Unix.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(BackendError::Spawn {
                exec: spec.exec.clone(),
                detail: format!("CreateJobObjectW failed (os error {})", last_error()),
            });
        }
        // Wrap the job handle in a guard so any early return closes it. For a
        // DETACHED job, closing kills nothing (no kill-on-close) — the guard is
        // purely a handle-leak guard there; for an ATTACHED job it also reaps
        // the just-spawned child (which is exactly the fail-closed behavior the
        // early returns want).
        let guard = JobGuard { job };

        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        if !spec.detach {
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }
        let ok = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                core::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            return Err(BackendError::Spawn {
                exec: spec.exec.clone(),
                detail: format!("SetInformationJobObject failed (os error {})", last_error()),
            });
        }

        let mut command = Command::new(&spec.exec);
        command.args(&spec.args);
        command.current_dir(&spec.working_dir);
        // Story 17-2: `inherit_env: false` (the Host's `child_env_allowlist`)
        // clears the inherited environment FIRST so the child sees ONLY the
        // declared mappings below — plus the OS-baseline FLOOR (review
        // finding 7): on Windows a child stripped of SystemRoot/SystemDrive/
        // ComSpec/TEMP/TMP cannot reliably start a process at all (CRT
        // initialization reads them), and a child without PATH/HOME loses
        // program resolution and the POSIX-ecosystem plumbing (Git-for-
        // Windows, MSYS) real agents shell out to. Mirrors the Unix backend's
        // identical guard + floor shape (`PATH`, `HOME` on both). The floor is
        // NOT host-environment leakage: it is documented OS plumbing (see
        // docs/commands.md), and everything ELSE ambient still never passes.
        // `true` (the default) is the pre-17-2 `envs`-on-top semantics.
        if !spec.inherit_env {
            command.env_clear();
            for (key, value) in std::env::vars_os() {
                // Env NAMES are case-insensitive on Windows (the CRT resolves
                // them so), and the ambient block's spelling is not under our
                // control — the CI runner rebuilds the step environment and
                // may change the case of the system variables. Match the
                // floor case-insensitively and pass the key through VERBATIM
                // (its ambient case), so the documented plumbing always
                // reaches the child instead of being dropped on a spelling.
                let is_floor = key
                    .as_os_str()
                    .to_str()
                    .is_some_and(|k| ENV_FLOOR.iter().any(|f| k.eq_ignore_ascii_case(f)));
                if is_floor {
                    command.env(key, value);
                }
            }
        }
        for (key, value) in &spec.env {
            command.env(key, value);
        }
        // Story 4-2 (AD-12, AC-E), fix pass (review of #80): stdout/stderr
        // capture is UNCONDITIONAL and capability-independent — each stream
        // is redirected DIRECTLY to its OWN regular file (crash-immune, NOT
        // a pipe) whenever the caller gave us somewhere to write all THREE
        // capture destinations (every PRODUCTION spawn does; the supervisor
        // always computes `log_file`/`stderr_log_file`/`attributed_log_path`
        // together from the SAME Registry path authority). Mirrors the Unix
        // backend's identical branch — see its comment for the full
        // rationale (including why `None`/`None`/`None` is a narrow
        // test-fixture convenience, not a capability gate).
        debug_assert!(
            spec.log_file.is_some() == spec.attributed_log_path.is_some()
                && spec.log_file.is_some() == spec.stderr_log_file.is_some(),
            "SpawnSpec's three capture-path fields must be all Some or all None together"
        );
        let capture = match (
            &spec.log_file,
            &spec.stderr_log_file,
            &spec.attributed_log_path,
        ) {
            (Some(stdout_raw), Some(stderr_raw), Some(attributed)) => {
                Some((stdout_raw.clone(), stderr_raw.clone(), attributed.clone()))
            }
            _ => None,
        };
        // Fail FAST (mirrors the pre-story eager log_file-open validation)
        // if any destination cannot be opened — never a silent no-capture
        // outcome an operator would only notice from an unexpectedly-empty
        // log later. `stdout_target`/`stderr_target` are the SAME open
        // `File`s handed directly to `Stdio::from` below (a successful open
        // IS the fail-fast proof); the attributed path is validated then
        // dropped (whichever of the background tailer thread or an inline
        // `send_engine_line` call reopens it per-append). Mirrors the Unix
        // backend's identical logic.
        let (stdout_target, stderr_target) = match &capture {
            Some((stdout_raw, stderr_raw, attributed)) => {
                let open = |path: &std::path::Path, label: &str| {
                    std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(path)
                        .map_err(|e| BackendError::Spawn {
                            exec: spec.exec.clone(),
                            detail: format!("could not open {label} {}: {e}", path.display()),
                        })
                };
                let stdout_file = open(stdout_raw, "log file")?;
                let stderr_file = open(stderr_raw, "stderr log file")?;
                drop(open(attributed, "attributed output log")?);
                (Some(stdout_file), Some(stderr_file))
            }
            None => (None, None),
        };
        // DIRECT, crash-immune redirects (never `Stdio::piped()`): the
        // agent's `write()` to either stream succeeds or fails based ONLY
        // on this regular file, never on whether the engine process is even
        // still alive to read anything.
        // Story 14-1 (`SpawnSpec::pipe_stdout`): an `acp` spawn's stdout IS
        // the protocol stream the connection's reader consumes (and
        // re-records into the raw log), so the pipe replaces the direct
        // file redirect for that one stream. Mirrors the Unix backend's
        // identical branch (AD-4 — the framing is OS-uniform).
        command.stdout(if spec.pipe_stdout {
            Stdio::piped()
        } else {
            match stdout_target {
                Some(file) => Stdio::from(file),
                None => Stdio::null(),
            }
        });
        command.stderr(match stderr_target {
            Some(file) => Stdio::from(file),
            None => Stdio::null(),
        });
        // Piped ONLY when the caller (the supervisor, at spawn time) resolved
        // the declared Capability::Interaction level to Guaranteed/BestEffort
        // on this OS (story 4.1 fix pass, HIGH finding — review of #79;
        // supersedes the story's original unconditional `Stdio::piped()`).
        // An adapter that declares no interaction support gets Stdio::null()
        // — the pre-story-4.1 safe default — so a process that blocks
        // reading stdin at startup (a common "sniff for piped input" real-CLI
        // idiom) sees immediate EOF instead of hanging forever on a pipe
        // whose write end this engine holds open for its whole supervised
        // lifetime. Mirrors the Unix backend's identical branch.
        command.stdin(if spec.pipe_stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        // A new process group isolates console signals (so a stray Ctrl-C to the
        // engine's console does not hit the agent). We do NOT create the child
        // suspended: std does not expose the main-thread handle needed to resume
        // it, so instead we spawn and assign to the job IMMEDIATELY (see the
        // module docs on the sub-millisecond assign-after-spawn window).
        command.creation_flags(CREATE_NEW_PROCESS_GROUP);

        // Story 15-4 (the detached stdio leak): std's default Windows spawn
        // passes NO PROC_THREAD_ATTRIBUTE_HANDLE_LIST while bInheritHandles
        // stays TRUE, and EVERY stdio std provides (Stdio::from(File), null(),
        // piped()) is created/duplicated INHERITABLE — so a detached child
        // would inherit EVERY inheritable handle in this process's table,
        // INCLUDING our own stdout/stderr pipe write-ends when a script
        // captures US. Disarm exactly those three for the spawn window (the
        // capture files still inherit through std's own deliberate dups).
        let _stdio_disarm = spec.detach.then(StdioInheritDisarm::disarm_spawner_stdio);
        let mut child = command.spawn().map_err(|e| BackendError::Spawn {
            exec: spec.exec.clone(),
            detail: e.to_string(),
        })?;
        drop(_stdio_disarm); // restore immediately: inheritance happens at spawn
        let pid = child.id();

        // Assign the child to the job immediately (before it does meaningful
        // work). From here, the child and every descendant it spawns are in the
        // job: an ATTACHED job kills them at TerminateJobObject/job-handle
        // close (AC3); a DETACHED job only ever dies by an explicit
        // `TerminateJobObject` from `stop` — the handle close at engine exit
        // kills nothing (no kill-on-close), which IS the detach disarm.
        let job = {
            let child_handle = child.as_raw_handle() as HANDLE;
            let assigned = unsafe { AssignProcessToJobObject(guard.job, child_handle) };
            if assigned == 0 {
                let detail = format!(
                    "AssignProcessToJobObject failed (os error {})",
                    last_error()
                );
                // Kill the child we just created so nothing leaks — EXPLICITLY
                // via the owned child handle (review round 2): the assignment
                // FAILED, so the child is in NO job, and neither
                // `TerminateJobObject` (which kills MEMBERS of the job) nor
                // the attached job's kill-on-close (fired by the guard's Drop,
                // also members-only) can reach a process that never joined.
                // This holds for BOTH shapes — attached and detached — so the
                // kill does not branch on `spec.detach`. There is no test seam
                // for this branch: `AssignProcessToJobObject` is a raw FFI call
                // three lines after the spawn, with no injectable indirection
                // (std::process::Command exposes no pre-assign hook), so the
                // failure cannot be forced from a hosted test — the branch is
                // kept minimal and reviewed instead.
                let _ = child.kill();
                let _ = child.wait();
                return Err(BackendError::Spawn {
                    exec: spec.exec.clone(),
                    detail,
                });
            }
            // Assignment succeeded — release the job handle from its guard.
            guard.into_inner()
        };

        // AI-14: verify the child's creation-time token NOW — a failed read
        // FAILS the spawn (fail closed) instead of recording the
        // `start_time = 0` sentinel, which would silently downgrade every later
        // orphan adoption to a pid-only match. Placed BEFORE the handle is
        // returned: on failure the ATTACHED job's kill-on-close reaps the
        // just-spawned child when the handle closes below — and a DETACHED
        // job (no kill-on-close) has its child killed EXPLICITLY in that same
        // fail-closed branch — so no orphan, no unrecorded process, either
        // shape. Loop 2: a read that fails because the pid is ALREADY GONE is
        // surfaced as an instant agent exit (not a platform failure), and the
        // few-attempt retry absorbs the spawn-race window.
        let start_time = {
            let mut token = None;
            for attempt in 0..START_TIME_READ_ATTEMPTS {
                match process_start_time(pid) {
                    Some(t) => {
                        token = Some(t);
                        break;
                    }
                    None if attempt + 1 < START_TIME_READ_ATTEMPTS => {
                        if matches!(child.try_wait(), Ok(Some(_))) {
                            break;
                        }
                        std::thread::sleep(START_TIME_READ_RETRY_DELAY);
                    }
                    None => {}
                }
            }
            match token {
                Some(t) => t,
                None => {
                    let exited_instantly = matches!(child.try_wait(), Ok(Some(_)));
                    let detail = if exited_instantly {
                        format!(
                            "the spawned agent exited immediately, before its process \
                             creation time could be read for pid {pid} — the agent failed \
                             at startup (check its logs); this is not a platform \
                             start-time-source failure"
                        )
                    } else {
                        format!(
                            "could not read the process creation time for the spawned pid \
                             {pid} — no usable process start-time source on this platform; \
                             cannot guarantee pid-reuse safety, so refusing to record a \
                             start-time-less fingerprint (sentinel 0): the write-ahead \
                             spawn record needs the real token for orphan adoption"
                        )
                    };
                    // The job handle was released from its guard right after a
                    // successful assignment, so the fail-closed path must do
                    // the guard's old cleanup itself. The ATTACHED job reaps
                    // its tree at handle close (kill-on-close). The DETACHED
                    // job has NO kill-on-close (that is the whole disarm), so
                    // its child is killed EXPLICITLY here — either way the
                    // just-spawned child is never leaked.
                    if spec.detach {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    unsafe {
                        CloseHandle(job);
                    }
                    return Err(BackendError::Spawn {
                        exec: spec.exec.clone(),
                        detail,
                    });
                }
            }
        };
        // Capture the piped stdin now, for a FRESHLY SPAWNED handle only
        // (story 4.1) — `child.stdin` is `Some` exactly when `spec.pipe_stdin`
        // was true above (Stdio::piped() populates it; Stdio::null() never
        // does), so branching on std's own answer is simpler and more robust
        // than re-deriving it from `spec.pipe_stdin` a second time. An
        // adopted handle never has one (see `adopt` below).
        let stdin = match child.stdin.take() {
            Some(s) => StdinState::Live(s),
            None => StdinState::NoPipe,
        };
        // Story 14-1: capture the piped stdout when the caller asked for it
        // (`spec.pipe_stdout` — the acp transport's protocol stream).
        let stdout = child.stdout.take();
        // Story 4-2 (Task 3), fix pass (review of #80): a FRESHLY SPAWNED
        // handle gets the output-capture pipeline whenever `capture` is
        // `Some`. `spawn_output_capture` takes only the raw files' PATHS
        // (never `child.stdout`/`child.stderr` — those stay `None` here,
        // since neither stream was piped) — the tailer it starts reopens
        // them by path on every poll, which is what makes this crash-immune.
        let log_capture = capture.map(|(stdout_raw_path, stderr_raw_path, attributed_log_path)| {
            self.tailer.spawn_capture(
                stdout_raw_path,
                stderr_raw_path,
                attributed_log_path,
                spec.instance_name.clone(),
                spec.capture_mode,
            )
        });
        Ok(WindowsProcess {
            child: Some(child),
            job,
            adopted: std::ptr::null_mut(),
            pid,
            start_time,
            stdin,
            log_capture,
            stdout,
        })
    }

    fn stop(
        &self,
        handle: &mut Self::Handle,
        graceful_window: Duration,
    ) -> Result<StopOutcome, BackendError> {
        // Already exited? Reap and report a graceful stop.
        if handle.reap_if_exited()?.is_exited() {
            return Ok(StopOutcome { forced: false });
        }

        // Graceful step: give the process the window to exit on its own. (See
        // module docs on Windows graceful semantics.)
        let deadline = Instant::now() + graceful_window;
        loop {
            if handle.reap_if_exited()?.is_exited() {
                return Ok(StopOutcome { forced: false });
            }
            if Instant::now() >= deadline {
                break;
            }
            sleep(STOP_POLL_INTERVAL.min(deadline.saturating_duration_since(Instant::now())));
        }

        // Escalate. Spawned (attached OR detached — story 12-1 AMENDMENT):
        // terminate the whole job, which kills the parent AND every descendant
        // it spawned after assignment — the Windows parity with the Unix
        // process-group kill. (The reverted first draft sent a detached spawn
        // down a direct-child `TerminateProcess` arm, which stranded its
        // descendants — the job-without-kill-on-close shape exists precisely
        // so this one arm covers both.) Adopted (no job, no child): terminate
        // the opened process HANDLE with `TerminateProcess`.
        if !handle.job.is_null() {
            let ok = unsafe { TerminateJobObject(handle.job, 1) };
            if ok == 0 {
                return Err(BackendError::Control {
                    op: "terminate",
                    detail: format!("TerminateJobObject failed (os error {})", last_error()),
                });
            }
        } else if !handle.adopted.is_null() {
            let ok = unsafe { TerminateProcess(handle.adopted, 1) };
            if ok == 0 {
                return Err(BackendError::Control {
                    op: "terminate",
                    detail: format!("TerminateProcess failed (os error {})", last_error()),
                });
            }
        }
        // CONFIRM death — bounded to KILL_CONFIRM_TIMEOUT (fix pass, review
        // of #80 follow-up — the CRITICAL finding; see that constant's docs
        // for the full mechanism, which applies identically on Windows: a
        // thread stuck in kernel-mode I/O is not terminated until it returns
        // to user mode, so `TerminateJobObject`/`TerminateProcess` can be
        // sent successfully yet the process still does not actually exit
        // for a while). A single unified polling loop via `reap_if_exited`
        // (NON-BLOCKING on both the spawned — `try_wait` +
        // `WaitForSingleObject(_, 0)` — and adopted branches) replaces the
        // OLD unbounded `child.wait()` (spawned) / a fire-and-forget
        // `WaitForSingleObject(_, 5000)` whose result was discarded (adopted
        // — it silently returned `Ok` even if the process was still alive
        // after its own 5s wait).
        confirm_death(handle, KILL_CONFIRM_TIMEOUT)?;
        Ok(StopOutcome { forced: true })
    }

    fn poll(&self, handle: &mut Self::Handle) -> Result<ProcessStatus, BackendError> {
        handle.reap_if_exited()
    }

    fn pause(&self, handle: &mut Self::Handle) -> Result<(), BackendError> {
        // Cooperative best-effort pause on Windows (AD-4): NO guaranteed
        // whole-process suspend is available from std, and we do NOT reach for an
        // undocumented API (see the module `[ASSUMPTION]` block). Succeed without
        // a hard suspension — the VISIBLE best-effort qualifier the supervisor/CLI
        // emit (never a silent fake here) carries the honesty. We still touch the
        // liveness guard for parity with the Unix body and to reap a gone child.
        let _ = handle.reap_if_exited()?;
        Ok(())
    }

    fn resume(&self, handle: &mut Self::Handle) -> Result<(), BackendError> {
        // Cooperative best-effort resume on Windows — the counterpart of `pause`.
        let _ = handle.reap_if_exited()?;
        Ok(())
    }

    fn pid(&self, handle: &Self::Handle) -> u32 {
        handle.pid
    }

    fn fingerprint(&self, handle: &Self::Handle) -> ProcessFingerprint {
        // The handle's OWN creation-time token — VERIFIED at spawn (AI-14: the
        // spawn FAILS when the read fails, so a spawned handle always carries a
        // real, non-zero token) or at adoption (`adopt` returns `None` when it
        // cannot read one). No second, separately-fallible read that could
        // silently produce a `0` sentinel on the write-ahead record.
        ProcessFingerprint::new(handle.pid, handle.start_time)
    }

    fn adopt(
        &self,
        fingerprint: &ProcessFingerprint,
        detached: bool,
    ) -> Result<Option<Self::Handle>, BackendError> {
        // `detached` (story 12-1 AMENDMENT, review loop 1): the record's
        // detach flag. On Windows the DISARM is inherent to the adopted shape
        // — this handle holds only an opened process HANDLE, and its Drop
        // NEVER terminates anything (it releases handles; see `Drop for
        // WindowsProcess`) — so the flag needs no field here. It is still
        // accepted (and named) because the port is the cross-OS contract: the
        // Unix backend re-holds a detached record's handle with its Drop
        // disarmed, and this backend's adopted shape is ALREADY drop-disarmed.
        // What the flag does NOT change on Windows either way: `stop` on the
        // adopted detached handle works via `TerminateProcess` on the
        // re-opened direct process (there is no documented way to re-open the
        // spawn-time Job Object from a bare pid — the job's kill-descendants
        // escalation is a property of the SPAWNING engine's handle; this
        // parity boundary is shared by every adopted Windows instance).
        let _ = detached;
        // Open the pid for query + terminate + SYNCHRONIZE. A gone pid →
        // OpenProcess fails → Ok(None). Then compare the CURRENT creation time
        // to the recorded one (the PID-reuse guard, AD-5): a mismatch → a
        // different process → Ok(None).
        //
        // The SYNCHRONIZE right is NOT optional here (story 12-1 review fix,
        // found by `a_detached_spawn_survives_drop_and_stops_in_process` on
        // the windows-latest leg): `reap_if_exited`'s adopted branch confirms
        // death with `WaitForSingleObject(handle, 0)`, and a handle opened
        // without SYNCHRONIZE answers WAIT_FAILED on EVERY call — so stop's
        // `TerminateProcess` succeeded while `confirm_death` could never
        // observe the death, deterministically reporting `StopUnconfirmed`
        // for every adopted stop (the child DID die; the confirmation was
        // blind). The exit-code-probe fallback in `reap_if_exited` keeps the
        // branch correct even for a handle opened without the right.
        let h = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                0,
                fingerprint.pid,
            )
        };
        if h.is_null() {
            return Ok(None);
        }
        let live_start = match process_start_time(fingerprint.pid) {
            Some(t) => t,
            None => {
                unsafe {
                    CloseHandle(h);
                }
                return Ok(None);
            }
        };
        if live_start != fingerprint.start_time {
            // PID reused by a different process — do NOT adopt.
            unsafe {
                CloseHandle(h);
            }
            return Ok(None);
        }
        // Same process. Hold the opened handle for liveness + TerminateProcess
        // (no Job — the process is already running and may be in one already).
        //
        // `stdin: StdinState::NoPipe` (story 4.1): an adopted handle has no
        // recoverable pipe — there is no OS-portable, documented way to
        // reopen a `ChildStdin` from a bare pid. `send_input` against this
        // handle fails with `EngineError::InteractionUnavailable`, never
        // silently succeeding.
        //
        // `log_capture: None` (story 4-2, fix pass review of #80): no live
        // tailer thread survives the engine process that spawned it, so an
        // adopted handle gets no capture pipeline either. Reading/following
        // this instance's output still works (AC-H) — it needs only the
        // crash-immune raw FILES the agent process itself keeps writing to
        // directly, for as long as it lives.
        Ok(Some(WindowsProcess {
            child: None,
            job: std::ptr::null_mut(),
            adopted: h,
            pid: fingerprint.pid,
            start_time: live_start,
            stdin: StdinState::NoPipe,
            log_capture: None,
            // Story 14-1: no recoverable stdout pipe either — an adopted acp
            // instance gets NO ACP connection (the surfaced adoption note is
            // the supervisor's; story 14-2 adds the session resume).
            stdout: None,
        }))
    }

    fn self_fingerprint(&self) -> Option<ProcessFingerprint> {
        // The owner stamp for the live-owner adoption boundary: THIS
        // process's own pid + creation-time token, read through the same
        // GetProcessTimes source `adopt` verifies against. None = the
        // documented degraded fallback (a record with no owner keeps the
        // pre-owner adoption posture).
        let pid = std::process::id();
        process_start_time(pid).map(|start_time| ProcessFingerprint::new(pid, start_time))
    }

    fn probe_alive(&self, fingerprint: &ProcessFingerprint) -> Option<bool> {
        // The owner-liveness probe without re-holding a handle: open by pid
        // (query + synchronize), verify IDENTITY (the creation time still
        // equals the recorded one — the PID-reuse guard; a reused pid's
        // creation time differs), then verify LIVENESS (the handle is not
        // signaled). IDENTITY ALONE IS NOT LIVENESS HERE: a TERMINATED
        // process whose handles are still open somewhere (a parent that has
        // not closed them, a job object, the test runner) remains openable
        // and keeps reporting its original creation time — reading that as
        // a live owner would strand the record (exactly the windows-latest
        // failure shape: the engine-death helper's exited process stays
        // queryable, so the row never reconciled). The signaled/unsignaled
        // distinction is the same primitive `reap_if_exited`'s branches
        // use. A pid that cannot be OPENED reads as Some(false): on Windows
        // that is a gone pid or an access-denied one, and the
        // consequence-free direction applies (an adopted Windows handle
        // never kills at drop, so a wrongly-deemed-dead owner can never cost
        // the agent its life here).
        let h = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                fingerprint.pid,
            )
        };
        if h.is_null() {
            return Some(false);
        }
        let verdict = (|| -> Option<bool> {
            let mut creation = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let mut exit = creation;
            let mut kernel = creation;
            let mut user = creation;
            let ok =
                unsafe { GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user) };
            if ok == 0 {
                return None;
            }
            let ticks = ((creation.dwHighDateTime as u64) << 32) | (creation.dwLowDateTime as u64);
            if ticks == 0 || ticks != fingerprint.start_time {
                // Gone, or reused by a DIFFERENT process — not the owner.
                return Some(false);
            }
            // Same identity: alive iff the handle is not signaled.
            Some(unsafe { WaitForSingleObject(h, 0) } != WAIT_OBJECT_0)
        })();
        unsafe { CloseHandle(h) };
        verdict
    }

    fn has_stdin(&self, handle: &Self::Handle) -> bool {
        handle.stdin.is_live()
    }

    fn stdin_timed_out(&self, handle: &Self::Handle) -> bool {
        handle.stdin.is_timed_out()
    }

    fn write_stdin(&self, handle: &mut Self::Handle, data: &[u8]) -> Result<(), BackendError> {
        // Story 4.1 fix pass (CRITICAL finding, review of #79): bounded via
        // the shared, portable thread+channel+recv_timeout mechanism — see
        // `write_stdin_bounded`'s docs. Identical to the Unix backend's body
        // (this file and `backends/unix/mod.rs` intentionally share ONE
        // implementation via this call, rather than two separate OS timeout
        // implementations, since the mechanism has no OS-specific part: a
        // `ChildStdin` write is portable `std` on both).
        write_stdin_bounded(&mut handle.stdin, data, STDIN_WRITE_TIMEOUT)
    }

    fn log_capture(&self, handle: &Self::Handle) -> Option<LogCapture> {
        handle.log_capture.clone()
    }

    fn take_stdin(&self, handle: &mut Self::Handle) -> Option<StdinState> {
        // Story 14-1: the acp transport takes exclusive ownership of the
        // child's stdin (the connection's ONE bounded-writer mutex replaces
        // the handle-map path). Mirrors the Unix backend's identical body —
        // the mechanism has no OS-specific part.
        match std::mem::replace(&mut handle.stdin, StdinState::NoPipe) {
            state @ StdinState::Live(_) => Some(state),
            other => {
                handle.stdin = other;
                None
            }
        }
    }

    fn take_stdout(&self, handle: &mut Self::Handle) -> Option<ChildStdout> {
        handle.stdout.take()
    }
}

impl WindowsProcess {
    /// Non-blocking: reap the child if it has exited, returning its status.
    ///
    /// SPAWNED (`child: Some`): `Child::try_wait` (authoritative), double-checked
    /// via the raw handle. ADOPTED (`child: None`, story 1-6): this engine is not
    /// the parent, so liveness is `WaitForSingleObject(adopted, 0)` +
    /// `GetExitCodeProcess` on the opened handle; a gone process reports its exit
    /// code if still readable, else `Exited { code: None }`.
    fn reap_if_exited(&mut self) -> Result<ProcessStatus, BackendError> {
        match self.child.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(Some(status)) => Ok(ProcessStatus::Exited {
                    code: status.code(),
                }),
                Ok(None) => {
                    // Double-check via the raw handle (defensive; try_wait is
                    // authoritative but this keeps parity with the Unix poll).
                    let h = child.as_raw_handle() as HANDLE;
                    let waited = unsafe { WaitForSingleObject(h, 0) };
                    if waited == WAIT_OBJECT_0 {
                        let mut code: u32 = 0;
                        let ok = unsafe { GetExitCodeProcess(h, &mut code) };
                        if ok != 0 && code != STILL_ACTIVE {
                            return Ok(ProcessStatus::Exited {
                                code: Some(code as i32),
                            });
                        }
                    }
                    Ok(ProcessStatus::Alive)
                }
                Err(e) => Err(BackendError::Control {
                    op: "wait",
                    detail: e.to_string(),
                }),
            },
            // Adopted: liveness via the opened process handle. The PRIMARY
            // signal is the wait (valid when the handle holds SYNCHRONIZE —
            // see `adopt`); the exit-code probe below is the fallback for a
            // BLIND handle only — one that answers WAIT_FAILED (no
            // SYNCHRONIZE), so death confirmation never depends on the wait
            // right alone. It must NOT run for WAIT_TIMEOUT: a process whose
            // termination is only INITIATED still answers WAIT_TIMEOUT (the
            // object signals when teardown COMPLETES) while GetExitCodeProcess
            // already reports the exit code TerminateProcess recorded at
            // initiation — probing there reports a false `Exited` for a
            // process that still exists (windows-latest triage 2026-10-24,
            // layer 8 of the detached-wedge drill: `stop`'s `confirm_death`
            // passed on its first poll while the wedged listener still
            // accepted connections, so the forced-stop "succeeded" with the
            // port still bound — deterministic on a loaded runner where
            // teardown always outlives the immediately-following probe, and
            // impossible on Unix, where the SIGKILL ladder confirms via
            // waitpid before returning).
            None => {
                if self.adopted.is_null() {
                    // No handle at all — treat as gone (defensive; not normally
                    // reachable, an adopted handle always opens a process handle).
                    return Ok(ProcessStatus::Exited { code: None });
                }
                let waited = unsafe { WaitForSingleObject(self.adopted, 0) };
                if waited == WAIT_FAILED {
                    // BLIND handle (no SYNCHRONIZE — `adopt` always opens the
                    // right, so this is the defensive arm): the exit-code probe
                    // is the only available signal.
                    let mut code: u32 = 0;
                    let ok = unsafe { GetExitCodeProcess(self.adopted, &mut code) };
                    if ok != 0 && code != STILL_ACTIVE {
                        return Ok(ProcessStatus::Exited {
                            code: Some(code as i32),
                        });
                    }
                    return Ok(ProcessStatus::Alive);
                }
                if waited != WAIT_OBJECT_0 {
                    // WAIT_TIMEOUT: the process exists but is not signaled —
                    // alive, including the termination-initiated-but-not-yet-
                    // complete window (see the branch comment above).
                    return Ok(ProcessStatus::Alive);
                }
                let mut code: u32 = 0;
                let ok = unsafe { GetExitCodeProcess(self.adopted, &mut code) };
                if ok != 0 && code != STILL_ACTIVE {
                    return Ok(ProcessStatus::Exited {
                        code: Some(code as i32),
                    });
                }
                return Ok(ProcessStatus::Exited { code: None });
            }
        }
    }
}

/// Read a process's creation time via `GetProcessTimes`, folded to a u64 of
/// 100ns ticks — stable per process, different across a PID reuse (spine AD-5).
/// Opens a short-lived query handle by pid. Returns `None` if the process cannot
/// be opened/queried (gone, or insufficient rights). No undocumented API.
fn process_start_time(pid: u32) -> Option<u64> {
    // PROCESS_QUERY_LIMITED_INFORMATION suffices for GetProcessTimes and is the
    // least-privileged right that works across integrity levels.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = creation;
    let mut kernel = creation;
    let mut user = creation;
    let ok = unsafe { GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user) };
    unsafe {
        CloseHandle(h);
    }
    if ok == 0 {
        return None;
    }
    let ticks = ((creation.dwHighDateTime as u64) << 32) | (creation.dwLowDateTime as u64);
    if ticks == 0 {
        return None;
    }
    Some(ticks)
}

/// A guard that closes a Job handle unless [`JobGuard::into_inner`] is called.
///
/// Ensures an early return between `CreateJobObjectW` and handing the handle to
/// the [`WindowsProcess`] does not leak the job.
struct JobGuard {
    job: HANDLE,
}

impl JobGuard {
    /// Release the handle from the guard (the caller now owns it).
    fn into_inner(self) -> HANDLE {
        let job = self.job;
        std::mem::forget(self);
        job
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        if !self.job.is_null() {
            unsafe {
                CloseHandle(self.job);
            }
        }
    }
}

/// The last OS error code (`GetLastError`) as a `u32`, for diagnostics.
fn last_error() -> u32 {
    // SAFETY: GetLastError is always safe to call and has no preconditions.
    unsafe { windows_sys::Win32::Foundation::GetLastError() }
}

// ---------------------------------------------------------------------------
// Story 15-4 — the detached-spawn stdio-inherit disarm (the Windows pipe
// write-end leak fix).
// ---------------------------------------------------------------------------

/// One stdio handle whose `HANDLE_FLAG_INHERIT` was cleared, remembering the
/// ORIGINAL flags so [`Drop`] restores exactly what was there (a handle that
/// never carried the flag is restored without it — the disarm never leaves
/// the spawner's stdio MORE inheritable than it found it).
struct DisarmedStdio {
    handle: HANDLE,
    original_flags: u32,
}

/// The spawn-window guard clearing `HANDLE_FLAG_INHERIT` on the SPAWNING
/// process's own three stdio handles around a DETACHED spawn (story 15-4).
///
/// Why this exists: std's default Windows `Command::spawn` passes no
/// `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` while `bInheritHandles` is always
/// TRUE, and every stdio value std provides (`Stdio::from(File)`, `null()`,
/// `piped()`) is created or duplicated INHERITABLE. A detached child would
/// therefore inherit EVERY inheritable handle in the parent's table —
/// including the parent's own stdout/stderr pipe WRITE-ENDS when a script
/// captures the `hekma` command. Clearing the flag on exactly those three
/// for the spawn window removes them from the inheritance sweep while the
/// INTENDED inheritance (the capture-file handles std dups for the child's
/// own stdio) is untouched. Best-effort per handle: a stdio slot with no
/// retrievable handle (already closed, or a console pseudo-handle the flag
/// does not apply to) is skipped — the RESIDUAL risk is any OTHER
/// inheritable handle in the process (none known) still leaking.
///
/// Panic-safe by construction: [`Drop`] restores even when the spawn between
/// disarm and restore fails or panics.
struct StdioInheritDisarm {
    disarmed: Vec<DisarmedStdio>,
}

impl StdioInheritDisarm {
    /// Clear `HANDLE_FLAG_INHERIT` on the spawner's stdin/stdout/stderr,
    /// returning the guard that restores them. Handles whose flags cannot be
    /// read or cleared are skipped (best-effort, see the type docs).
    fn disarm_spawner_stdio() -> Self {
        let mut disarmed = Vec::new();
        for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            // SAFETY: GetStdHandle has no preconditions; a null return means
            // the slot has no handle (skipped, not an error).
            let handle = unsafe { GetStdHandle(which) };
            if handle.is_null() {
                continue;
            }
            let mut flags: u32 = 0;
            // SAFETY: the handle comes straight from GetStdHandle; the out-
            // pointer is a valid u32. Failure (e.g. a handle the information
            // does not apply to) skips the slot.
            if unsafe { GetHandleInformation(handle, &mut flags) } == 0 {
                continue;
            }
            // SAFETY: same handle; clearing only the INHERIT bit. Failure is
            // best-effort-skipped (the leak persists for that one handle —
            // the documented residual).
            if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } == 0 {
                continue;
            }
            disarmed.push(DisarmedStdio {
                handle,
                original_flags: flags,
            });
        }
        Self { disarmed }
    }

    /// Whether the given handle currently carries `HANDLE_FLAG_INHERIT`
    /// (test seam; `None` when the flags cannot be read).
    #[cfg_attr(not(test), allow(dead_code))]
    fn is_inheritable(handle: HANDLE) -> Option<bool> {
        let mut flags: u32 = 0;
        // SAFETY: read-only query on a live handle.
        (unsafe { GetHandleInformation(handle, &mut flags) } != 0)
            .then(|| flags & HANDLE_FLAG_INHERIT != 0)
    }
}

impl Drop for StdioInheritDisarm {
    fn drop(&mut self) {
        for disarmed in &self.disarmed {
            // SAFETY: the handle was captured from GetStdHandle in this
            // process and the flags value was read from the OS at disarm
            // time; restoring applies the same single bit.
            unsafe {
                SetHandleInformation(
                    disarmed.handle,
                    HANDLE_FLAG_INHERIT,
                    disarmed.original_flags & HANDLE_FLAG_INHERIT,
                );
            }
        }
    }
}

/// Poll `handle` (via the NON-BLOCKING [`WindowsProcess::reap_if_exited`])
/// until it reports exited, or `timeout` elapses — the bounded
/// death-confirmation primitive [`WindowsBackend::stop`]'s escalation phase
/// uses (fix pass, review of #80 follow-up — the CRITICAL finding). Mirrors
/// the Unix backend's identical `confirm_death` helper.
///
/// `timeout` is a PARAMETER (never hardcoded in this function) so it stays
/// directly unit-testable with a SHORT duration for fast, deterministic
/// coverage of the bound-enforcement logic itself — mirrors
/// [`write_stdin_bounded`]'s existing "timeout as a parameter, tested
/// directly with a short value" precedent (story 4.1 fix pass); production
/// calls this with [`KILL_CONFIRM_TIMEOUT`]. Returns `Ok(())` once confirmed
/// dead; [`BackendError::StopUnconfirmed`] if `timeout` elapses first
/// (naming the ACTUAL `timeout` passed); any other [`BackendError`] from
/// `reap_if_exited` propagates unchanged.
fn confirm_death(handle: &mut WindowsProcess, timeout: Duration) -> Result<(), BackendError> {
    let deadline = Instant::now() + timeout;
    loop {
        if handle.reap_if_exited()?.is_exited() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            // Release the caller (never keep blocking): the process is NOT
            // confirmed dead — it may be alive, stuck. The caller
            // (`Supervisor::stop_inner`) must not claim `stopped`.
            return Err(BackendError::StopUnconfirmed {
                timeout_secs: timeout.as_secs(),
            });
        }
        sleep(STOP_POLL_INTERVAL.min(deadline.saturating_duration_since(Instant::now())));
    }
}

/// Whether [`check_secrets_file_permissions`] inspects a file's access
/// here (since 0.13.0): on Windows it does not (the profile's default
/// per-user access control applies), so a caller must not report a pass.
pub const OWNER_ONLY_FILES_CHECKED: bool = false;

/// Check the engine secrets file's permissions on Windows (story 2-4 AC6, spine
/// AD-10/AD-4) — the OS-specific INSPECTION confined to `backends/`.
///
/// DECISION (Assumption 7, option B — documented portable skip): Unix mode bits do
/// not exist on Windows, and a faithful DACL inspection (option A) needs `windows`
/// ACL FFI that is over-scope for v1's tiny-secrets budget. So this does NOT
/// attempt a Unix-style refusal: it returns `Ok(())` and relies on the DEFAULT
/// per-user profile ACLs — the state dir lives under the user's profile
/// (`%APPDATA%`/`%LOCALAPPDATA%` via the `directories` crate), which is
/// per-user-protected by Windows by default. This is an HONEST boundary (documented
/// in `docs/architecture.md`, NFR-6): it avoids a FALSE PASS masquerading as a
/// Unix-grade check AND avoids a hard failure that would make secrets UNUSABLE on
/// Windows. A future ACL-checking resolver can strengthen this behind the same
/// port without a schema/API change. The `_path` is accepted for signature
/// symmetry with the Unix backend.
pub fn check_secrets_file_permissions(_path: &std::path::Path) -> Result<(), SecretError> {
    // Portable skip (option B): Windows relies on default per-user profile ACLs.
    // Never a false pass framed as a Unix-grade check; never a hard failure.
    Ok(())
}

/// "Copy" an existing target file's permissions onto the freshly written `temp`
/// before the atomic rename (story 11-2 review-1, patch 3). Windows carries no
/// Unix mode bits — the SAME documented portable posture as
/// [`check_secrets_file_permissions`] above: no Unix-style check, and the fresh
/// file takes the creating process's DEFAULT per-user-profile ACLs (the state
/// dir lives under the user's profile, which Windows protects per-user by
/// default). Always `Ok`; never a false pass framed as a Unix-grade copy. The
/// `_target` is accepted for signature symmetry with the Unix backend.
pub fn preserve_target_mode(
    _target: &std::path::Path,
    _temp: &std::path::Path,
) -> std::io::Result<()> {
    Ok(())
}

/// Spawn `command` DETACHED (story 21-4): no console, a new process group,
/// detached from the spawner's console — with the spawner's own stdio kept
/// out of the child's handle inheritance for the spawn window
/// ([`StdioInheritDisarm`], story 15-4), so a caller capturing the
/// spawner's output never waits on the detached child.
pub(crate) fn spawn_detached_command(command: &mut Command) -> std::io::Result<Child> {
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    let _disarm = StdioInheritDisarm::disarm_spawner_stdio();
    command.spawn()
}

/// Rename the temp over the atomic-write target (story 11-2 review-1, patch 4).
/// Windows' `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` FAILS with a sharing
/// violation while another process holds the target open WITHOUT
/// `FILE_SHARE_DELETE` (editors, AV scanners, indexers). One short backoff +
/// a single retry rides out the transient window; a PERSISTENT hold surfaces
/// the honest error — the atomic write fails with the target untouched,
/// where the old in-place `fs::write` would have silently overwritten (or
/// half-written) the bytes under the reader.
pub fn rename_over_target(temp: &std::path::Path, target: &std::path::Path) -> std::io::Result<()> {
    if let Ok(()) = std::fs::rename(temp, target) {
        return Ok(());
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    std::fs::rename(temp, target)
}

#[cfg(test)]
mod tests {
    //! AI-14 (story 11-5) — the fail-closed spawn arm's HOSTED tests. These run
    //! only where the Windows backend runs (the `windows-latest` matrix leg of
    //! the CI `test` job; on a Unix host this whole module is compile-checked
    //! only, via `cargo check --target x86_64-pc-windows-gnu`). `cfg(test)` plus
    //! OS cfg are allowed HERE: this file is inside the boundary gate's
    //! `crates/hekma-engine/src/backends/` allowlist home. Together the two
    //! tests close the 11-1 defer: the REAL-child arm proves the production
    //! spawn's creation-time read works and yields a verified non-zero token,
    //! and the failed-read path is pinned at the unit seam
    //! (`process_start_time`) where it is observable without an injected fault.

    use super::*;
    use std::collections::BTreeMap;
    use std::io::Read;

    /// A `SpawnSpec` for a real child, mirroring the Unix backend test
    /// module's helper (the capture trio `None` = the narrow don't-care
    /// fixture; no stdin pipe — this helper never writes to the child).
    fn spec(exec: &str, args: &[&str]) -> SpawnSpec {
        SpawnSpec {
            exec: exec.to_string(),
            args: args.iter().map(|s| s.to_string()).collect(),
            env: BTreeMap::new(),
            working_dir: std::env::temp_dir(),
            log_file: None,
            attributed_log_path: None,
            stderr_log_file: None,
            instance_name: "test".to_string(),
            pipe_stdin: false,
            pipe_stdout: false,
            detach: false,
            inherit_env: true,
            capture_mode: LogCaptureMode::default(),
        }
    }

    #[test]
    fn spawn_of_a_real_child_verifies_a_nonzero_creation_time_and_stops_clean() {
        // The POSITIVE half of the AI-14 fail-closed spawn arm. The production
        // `spawn` reads the child's creation time right after the job
        // assignment and FAILS the spawn when the read cannot be verified — so
        // a real child's spawn SUCCEEDING is itself the proof that the read
        // works, and the resulting fingerprint must carry a REAL (non-zero)
        // token, never the `start_time = 0` sentinel AI-14 forbids. Uses the
        // conformance `fake_agent` (an engine dev-dependency, off the shipping
        // graph), lingering long enough to be polled and stopped
        // deterministically.
        let backend = WindowsBackend::new();
        let agent = hekma_conformance::fake_agent_bin();
        let mut handle = backend
            .spawn(&spec(&agent.to_string_lossy(), &["--linger-ms", "600000"]))
            .expect("spawn of a real child must succeed (the creation-time read must work)");
        let fp = backend.fingerprint(&handle);
        assert_eq!(fp.pid, backend.pid(&handle));
        assert!(
            fp.start_time != 0,
            "a spawned handle must carry the VERIFIED creation-time token, never the 0 \
             sentinel (AI-14 fail-closed contract)"
        );
        // Alive now; the later stop terminates the whole job (kill-on-close).
        assert_eq!(backend.poll(&mut handle).unwrap(), ProcessStatus::Alive);
        let outcome = backend
            .stop(&mut handle, Duration::from_secs(5))
            .expect("stop the lingering agent");
        assert!(
            outcome.forced,
            "a lingering agent needs the forced escalation"
        );
        assert!(backend.poll(&mut handle).unwrap().is_exited());
    }

    #[test]
    fn start_time_read_fails_closed_for_an_absent_pid() {
        // The FAILED-READ path of the AI-14 arm, pinned at the unit seam
        // (`process_start_time`) where it is honestly observable: a pid that
        // cannot exist on Windows (pids are 4-aligned and live far below the
        // u32 ceiling) fails the OpenProcess query and returns None — exactly
        // the reading the spawn arm treats as "cannot verify" and FAILS THE
        // SPAWN on (after its bounded, spawn-race-absorbing retry), never
        // recording a `start_time = 0` fingerprint.
        assert_eq!(process_start_time(0xFFFF_FFFC), None);
    }

    #[test]
    fn a_detached_spawn_survives_drop_and_stops_in_process() {
        // Story 12-1 AMENDMENT (Windows half): a DETACHED spawn creates a Job
        // Object WITHOUT kill-on-close, so dropping the handle (closing the
        // job) does NOT kill the child — it survives to be re-adopted via the
        // unchanged fingerprint path. Stop still works in-process: the
        // escalation terminates the whole JOB (`TerminateJobObject`), reaching
        // descendants exactly like the Unix process-group kill — the parity
        // the no-job first draft lost.
        let backend = WindowsBackend::new();
        let agent = hekma_conformance::fake_agent_bin();
        let mut detached_spec = spec(&agent.to_string_lossy(), &["--linger-ms", "600000"]);
        detached_spec.detach = true;
        let handle = backend.spawn(&detached_spec).expect("detached spawn");
        let pid = backend.pid(&handle);
        let fp = backend.fingerprint(&handle);
        assert!(
            fp.start_time != 0,
            "a detached spawn still verifies the AD-5 creation-time token"
        );
        // The disarm: drop the handle → the child must still be alive.
        drop(handle);
        sleep(Duration::from_millis(100));
        assert!(
            process_start_time(pid).is_some(),
            "a detached handle's drop must NOT kill the child (story 12-1)"
        );
        // The recovery path: adoption re-holds the surviving child (the same
        // OpenProcess + creation-time path — the disarm is inherent to the
        // adopted shape, whose Drop only releases handles), and stop
        // terminates through the adopted handle.
        let adopter = WindowsBackend::new();
        let mut adopted = adopter
            .adopt(&fp, true)
            .expect("adopt call ok")
            .expect("the surviving detached child must be adoptable");
        assert_eq!(
            adopter.poll(&mut adopted).unwrap(),
            ProcessStatus::Alive,
            "the re-held detached child is alive"
        );
        let outcome = adopter
            .stop(&mut adopted, Duration::from_secs(5))
            .expect("stop the adopted detached child");
        assert!(
            outcome.forced,
            "a lingering agent needs the forced escalation"
        );
        assert!(adopter.poll(&mut adopted).unwrap().is_exited());
    }

    /// Story 15-4: the disarm's clear/restore ROUNDTRIP on the live stdout
    /// handle — whatever the original inheritability, the guard clears it
    /// for the window and Drop restores EXACTLY it (never more, never less).
    #[test]
    fn stdio_disarm_roundtrip_clears_and_restores_the_live_handle() {
        let stdout_handle = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        assert!(!stdout_handle.is_null(), "test stdout handle present");
        let before = StdioInheritDisarm::is_inheritable(stdout_handle);
        let guard = StdioInheritDisarm::disarm_spawner_stdio();
        assert_eq!(
            StdioInheritDisarm::is_inheritable(stdout_handle),
            Some(false),
            "mid-window the spawner's stdout must NOT be inheritable"
        );
        drop(guard);
        assert_eq!(
            StdioInheritDisarm::is_inheritable(stdout_handle),
            before,
            "Drop restores the ORIGINAL inheritability exactly"
        );
    }

    /// Story 15-4's regression proof, in the INVERTED forensic shape: a child
    /// process (this test binary, re-exec'd with piped stdout/stderr) performs
    /// a DETACHED spawn and exits; the parent asserts BOTH pipes reach EOF
    /// within a bounded window. Before the fix, the lingering detached agent
    /// inherited the child's pipe write-ends and the reads never EOF'd.
    #[test]
    fn a_captured_detached_spawn_does_not_hold_the_spawners_pipe_write_ends() {
        const ARM: &str = "HEKMA_TEST_DETACHED_STDIO_ARM";
        if std::env::var_os(ARM).is_some() {
            // The child arm: spawn a detached lingering agent, release the
            // handle (the command-exit shape), clean up via adopt+stop, and
            // exit — nothing in THIS process may keep the parent's pipes.
            let backend = WindowsBackend::new();
            let agent = hekma_conformance::fake_agent_bin();
            let mut detached_spec = spec(&agent.to_string_lossy(), &["--linger-ms", "600000"]);
            detached_spec.detach = true;
            let handle = backend.spawn(&detached_spec).expect("detached spawn (arm)");
            let fp = backend.fingerprint(&handle);
            drop(handle); // the releasing command's exit shape
            let adopter = WindowsBackend::new();
            let mut adopted = adopter
                .adopt(&fp, true)
                .expect("adopt ok")
                .expect("the surviving child must be adoptable (arm)");
            let _ = adopter
                .stop(&mut adopted, Duration::from_secs(10))
                .expect("stop the agent (arm — no lingering processes on the runner)");
            std::process::exit(0);
        }

        let exe = std::env::current_exe().expect("test exe");
        let mut child = std::process::Command::new(exe)
            .arg("--exact")
            .arg("a_captured_detached_spawn_does_not_hold_the_spawners_pipe_write_ends")
            .arg("--nocapture")
            .env(ARM, "1")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("spawn the captured child");
        // Drain BOTH pipes on bounded threads while the child runs: each
        // returns true iff the pipe reached REAL EOF (read == 0) inside the
        // bound. Before the fix, the lingering detached agent held the
        // write-ends and neither read ever EOF'd — the deadline arm fires.
        // A local generic fn, not a closure: `impl Trait` is not allowed in
        // closure parameters (E0562), and the stderr leg below previously
        // hand-inlined a duplicate of this body.
        fn drain(mut pipe: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<bool> {
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(60);
                let mut sink = [0u8; 512];
                loop {
                    match pipe.read(&mut sink) {
                        Ok(0) => return true,
                        Ok(_) if Instant::now() > deadline => return false,
                        Ok(_) => {}
                        Err(_) => return true, // broken pipe also implies no live writer
                    }
                }
            })
        }
        let stdout_eof = drain(child.stdout.take().expect("stdout pipe"));
        let stderr_drain = drain(child.stderr.take().expect("stderr pipe"));
        let status = child.wait().expect("child status");
        assert!(status.success(), "the child arm must succeed: {status:?}");
        assert!(
            stdout_eof.join().expect("stdout drain"),
            "stdout never reached EOF within the bound — the write-end leak is back"
        );
        assert!(
            stderr_drain.join().expect("stderr drain"),
            "stderr never reached EOF within the bound — the write-end leak is back"
        );
    }
}
