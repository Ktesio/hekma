//! Per-OS process backends (spine AD-4) — THE cfg boundary.
//!
//! This module and its `unix/` / `windows/` children are the SOLE location
//! where OS-conditional compilation (`#[cfg(unix)]` / `#[cfg(windows)]` /
//! `target_os`) is allowed — the OS-cfg CI gate allowlists exactly
//! `^crates/hekma-engine/src/backends/`. Everywhere else (the supervisor,
//! ports, domain, `kt`) names the [`ProcessBackend`](crate::ports::ProcessBackend)
//! trait and the cfg-selected [`Backend`] / [`Handle`] aliases below — never a
//! concrete backend, never an OS type, never a `#[cfg]`.
//!
//! ## The selection
//!
//! [`Backend`] resolves to the Unix backend on any Unix target and the Windows
//! backend on Windows. [`current`] constructs the one for the running target.
//! The supervisor stores running processes as `HashMap<_, `[`Handle`]`>` and
//! calls the port methods; the concrete OS resources (process groups, Job
//! Objects) are hidden inside the selected backend.

use crate::ports::ProcessBackend;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

// ---- The cfg-selected concrete backend + its handle (named via aliases) ----

/// The concrete [`ProcessBackend`] for the current target (Unix flavor).
#[cfg(unix)]
pub type Backend = unix::UnixBackend;

/// The concrete [`ProcessBackend`] for the current target (Windows flavor).
#[cfg(windows)]
pub type Backend = windows::WindowsBackend;

/// The running-process handle type for the current target's [`Backend`].
///
/// The supervisor stores these without ever naming an OS type — this alias IS
/// the seam.
pub type Handle = <Backend as ProcessBackend>::Handle;

/// Construct the process backend for the running operating system (AD-4).
///
/// The only per-OS selection point. Callers get a value typed as [`Backend`]
/// and drive it through the [`ProcessBackend`] trait.
pub fn current() -> Backend {
    Backend::new()
}

/// Check the engine secrets file's permissions for the running OS (story 2-4 AC6,
/// spine AD-10). The OS-specific permission INSPECTION — Unix refuses a
/// group/other-accessible (non-`0600`) file with a `chmod 600` remediation; Windows
/// is a documented portable skip relying on default per-user profile ACLs (see the
/// per-backend docs). This is the ONLY seam that reaches the per-OS check; the
/// OS-agnostic file resolver ([`crate::ports::FileSecretResolver`]) calls THIS, so
/// no `#[cfg]` leaks out of `backends/`. Re-exported cfg-selected exactly like
/// [`Backend`].
/// Story 24-1: listen for an engine on the Shim socket at `path` (its
/// directory is created owner-only). Unix only for now; the Windows named
/// pipe arrives with the Shim's wiring.
pub fn shim_listen(
    path: &std::path::Path,
) -> std::io::Result<Box<dyn crate::shim::server::ShimListener>> {
    #[cfg(unix)]
    {
        Ok(Box::new(unix::shim::listen(path)?))
    }
    #[cfg(windows)]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "the Shim's Windows transport is not built yet",
        ))
    }
}

/// Story 24-1: connect to the Shim socket at `path`.
pub fn shim_connect(
    path: &std::path::Path,
) -> std::io::Result<Box<dyn crate::shim::server::ShimStream>> {
    #[cfg(unix)]
    {
        unix::shim::connect(path)
    }
    #[cfg(windows)]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "the Shim's Windows transport is not built yet",
        ))
    }
}

/// Story 22-5: how many OTHER accounts could log in on this machine, read
/// from the OS's account list; `None` when this cannot be told (Windows,
/// or an account list that does not name the current user, as on macOS or
/// a directory-service host). Drives the metering proxy's port-squatting
/// warning.
pub fn interactive_users_hint() -> Option<usize> {
    #[cfg(unix)]
    {
        let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
        let me = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .ok()?;
        other_interactive_users(&passwd, &me)
    }
    #[cfg(windows)]
    {
        None
    }
}

/// The OS-agnostic rule over a `passwd`-format account list: an account
/// can log in when its uid is at least 1000 (not `nobody`, 65534) and its
/// shell is not a no-login stub. `None` when `me` is not among them (the
/// list cannot speak for this machine).
pub(crate) fn other_interactive_users(passwd: &str, me: &str) -> Option<usize> {
    let humans: Vec<&str> = passwd
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let (name, uid, shell) = (fields.first()?, fields.get(2)?, fields.get(6)?);
            let uid: u32 = uid.parse().ok()?;
            let shell = shell.trim();
            let no_login = shell.is_empty()
                || ["nologin", "false", "sync", "shutdown", "halt"]
                    .iter()
                    .any(|stub| shell.ends_with(stub));
            (uid >= 1000 && uid != 65534 && !no_login).then_some(*name)
        })
        .collect();
    humans
        .contains(&me)
        .then(|| humans.iter().filter(|name| **name != me).count())
}

#[cfg(test)]
mod interactive_users_tests {
    use super::other_interactive_users;

    #[test]
    fn other_login_capable_accounts_are_counted_and_an_unlisted_self_cannot_tell() {
        let passwd = "\
root:x:0:0:root:/root:/bin/bash
daemon:x:1:1::/usr/sbin:/usr/sbin/nologin
nobody:x:65534:65534::/nonexistent:/bin/sh
ana:x:1000:1000::/home/ana:/bin/bash
bo:x:1001:1001::/home/bo:/bin/zsh
svc:x:1002:1002::/srv:/usr/sbin/nologin
# a comment
";
        assert_eq!(other_interactive_users(passwd, "ana"), Some(1));
        assert_eq!(
            other_interactive_users("ana:x:1000:1000::/h:/bin/sh", "ana"),
            Some(0)
        );
        assert_eq!(other_interactive_users(passwd, "svc"), None);
        assert_eq!(other_interactive_users(passwd, "root"), None);
        assert_eq!(other_interactive_users("broken line", "ana"), None);
    }
}

#[cfg(unix)]
pub use unix::check_secrets_file_permissions;
#[cfg(unix)]
pub use unix::OWNER_ONLY_FILES_CHECKED;
#[cfg(windows)]
pub use windows::check_secrets_file_permissions;
#[cfg(windows)]
pub use windows::OWNER_ONLY_FILES_CHECKED;

// ---- Story 22-2: home isolation's per-OS variable list ----

/// The home-pointing environment variables an isolated Agent Home rewrites
/// (story 22-2, `provider.isolate_home = "on"`): Unix keeps `HOME` plus the
/// XDG base directories; Windows rewrites the profile variables (tools also
/// reach the known-folder APIs, which the docs name as the residual limit).
/// Overriding any of these in the spawn environment replaces the inherited
/// value — the OS floor re-applies `HOME`/`USERPROFILE` first, then the
/// mapped environment wins.
#[cfg(unix)]
pub use unix::isolated_home_env_vars;
#[cfg(windows)]
pub use windows::isolated_home_env_vars;

/// Story 22-2 (P10): the Service Host's memory hardening — non-dumpable
/// and `RLIMIT_CORE` 0 on Linux, nothing elsewhere.
#[cfg(unix)]
pub use unix::harden_host_memory;
#[cfg(windows)]
pub use windows::harden_host_memory;

/// Owner-only file permissions (`0600` on Unix; a fresh profile file
/// already is on Windows) — the secrets-file posture.
#[cfg(unix)]
pub use unix::restrict_to_owner;
#[cfg(windows)]
pub use windows::restrict_to_owner;

// ---- Story 11-2 review-1: atomic-write filesystem glue (the cfg home) ----
// The per-OS bits of `paths::write_atomically` (permission preservation and
// the rename with the Windows sharing-retry), cfg-selected exactly like the
// secrets permission check so `paths.rs` stays cfg-free.

/// Preserve an existing target's permissions onto the atomic-write temp before
/// the rename (Unix mode-bit copy; a portable no-op on Windows — see the
/// per-backend docs).
#[cfg(unix)]
pub use unix::preserve_target_mode;
#[cfg(windows)]
pub use windows::preserve_target_mode;

/// Rename the temp over the atomic-write target (immediate on Unix; one
/// backoff-and-retry for a transient Windows sharing violation).
#[cfg(unix)]
pub use unix::rename_over_target;
#[cfg(windows)]
pub use windows::rename_over_target;

// ---- Story 21-4: the detached service spawn (the CLI's host auto-start) ----

// The per-OS detached spawn of a prepared command (Unix: its own process
// group; Windows: `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP |
// CREATE_NO_WINDOW`, with the spawner's stdio kept out of the inheritance).
#[cfg(unix)]
use unix::spawn_detached_command;
#[cfg(windows)]
use windows::spawn_detached_command;

/// Spawn `exe args…` DETACHED from the calling process and its terminal,
/// stdin null, stdout and stderr appended to `log` (created if absent);
/// returns the child's pid. The child is never waited on — it outlives the
/// caller by design (story 21-4: `hekma` auto-starting its Service Host).
///
/// On Windows the spawner's own stdin/stdout/stderr are kept out of the
/// child's handle inheritance (the story 15-4 guard): without it a script
/// capturing the `hekma` command's output would wait on the pipe until the
/// detached child exits.
pub fn spawn_detached_process(
    exe: &std::path::Path,
    args: &[std::ffi::OsString],
    log: &std::path::Path,
) -> std::io::Result<u32> {
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = out.try_clone()?;
    let mut command = std::process::Command::new(exe);
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(err);
    let child = spawn_detached_command(&mut command)?;
    Ok(child.id())
}

/// Create (or check) the owner-only Shim socket directory (story 24-1):
/// the engine prepares it before starting a Shim, the same way the Shim
/// checks it before listening.
pub fn shim_prepare_dir(dir: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        unix::shim::prepare_dir(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// Story 22-4: the remote addresses of the established TCP connections held
/// by the process tree rooted at `root` — bypass detection's per-OS
/// enumerator. `Err` names why the tree could not be read (reported as
/// `unavailable`, never as clean).
pub fn tree_remote_addrs(root: u32) -> Result<Vec<std::net::SocketAddr>, String> {
    #[cfg(unix)]
    {
        unix::bypass::tree_remote_addrs(root)
    }
    #[cfg(not(unix))]
    {
        let _ = root;
        Err("bypass detection is not implemented on this operating system yet".to_string())
    }
}

/// Story 24-2: the handoff channel's transport (Unix: a socket with
/// `SCM_RIGHTS`; elsewhere every call reports `Unsupported`).
#[cfg(unix)]
pub use unix::handoff::{Conn as HandoffConn, Listener as HandoffListener};

/// Story 24-2: bind the handoff channel at `path`.
pub fn handoff_listen(path: &std::path::Path) -> std::io::Result<HandoffListener> {
    #[cfg(unix)]
    {
        unix::handoff::listen(path)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(handoff_unsupported())
    }
}

/// Story 24-2: connect to the handoff channel at `path`.
pub fn handoff_connect(path: &std::path::Path) -> std::io::Result<HandoffConn> {
    #[cfg(unix)]
    {
        unix::handoff::connect(path)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err(handoff_unsupported())
    }
}

#[cfg(not(unix))]
fn handoff_unsupported() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "an in-place upgrade is not available on this operating system yet",
    )
}

/// Story 24-2: the handoff listener where no transport exists (never built).
#[cfg(not(unix))]
pub struct HandoffListener;

/// Story 24-2: the handoff connection where no transport exists.
#[cfg(not(unix))]
#[derive(Debug)]
pub struct HandoffConn;

#[cfg(not(unix))]
impl HandoffListener {
    pub fn accept(&self, _bound: std::time::Duration) -> std::io::Result<HandoffConn> {
        Err(handoff_unsupported())
    }
}

#[cfg(not(unix))]
impl HandoffConn {
    pub fn send(&mut self, _line: &str) -> std::io::Result<()> {
        Err(handoff_unsupported())
    }
    pub fn send_with(
        &mut self,
        _line: &str,
        _listener: Option<&std::net::TcpListener>,
        _lock: &std::fs::File,
    ) -> std::io::Result<()> {
        Err(handoff_unsupported())
    }
    pub fn recv(&mut self, _bound: std::time::Duration) -> std::io::Result<String> {
        Err(handoff_unsupported())
    }
    pub fn recv_with(
        &mut self,
        _bound: std::time::Duration,
    ) -> std::io::Result<(String, Option<std::fs::File>, Option<std::net::TcpListener>)> {
        Err(handoff_unsupported())
    }
}

/// Whether this OS has a Shim transport (story 24-1: Unix sockets now;
/// the Windows named pipe follows).
pub fn shim_supported() -> bool {
    cfg!(unix)
}

struct ShimReaperState {
    children: Vec<std::process::Child>,
    started: bool,
    owner_dropped: bool,
}

struct SharedShimReaperInner {
    state: std::sync::Mutex<ShimReaperState>,
    wake: std::sync::Condvar,
}

/// Owner-side drop guard: wakes the sleeping reaper immediately on drop while
/// allowing the worker thread to finish reaping any still-live Shim children
/// before exiting (no `<defunct>` zombies left behind if an engine drops
/// while Shims are still alive in Handoff mode).
struct SharedShimReaperGuard {
    inner: std::sync::Arc<SharedShimReaperInner>,
}

impl Drop for SharedShimReaperGuard {
    fn drop(&mut self) {
        let mut state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.owner_dropped = true;
        self.inner.wake.notify_all();
    }
}

/// Engine-owned O(1) background reaper for spawned Shim processes (Phase 3A /
/// PR 3.2). Zero global/static state (`embed_clean` compliant): starts its
/// single reaper thread lazily on the first Shim spawn and exits cleanly on
/// drop once all tracked Shim children have been reaped.
#[derive(Clone)]
pub(crate) struct SharedShimReaper {
    guard: std::sync::Arc<SharedShimReaperGuard>,
}

impl SharedShimReaper {
    pub(crate) fn new() -> Self {
        Self {
            guard: std::sync::Arc::new(SharedShimReaperGuard {
                inner: std::sync::Arc::new(SharedShimReaperInner {
                    state: std::sync::Mutex::new(ShimReaperState {
                        children: Vec::new(),
                        started: false,
                        owner_dropped: false,
                    }),
                    wake: std::sync::Condvar::new(),
                }),
            }),
        }
    }

    pub(crate) fn track(&self, child: std::process::Child) {
        let inner = &self.guard.inner;
        let mut state = inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.children.push(child);
        if !state.started {
            let worker_inner = std::sync::Arc::clone(inner);
            if std::thread::Builder::new()
                .name("hekma-shim-reaper".to_string())
                .spawn(move || run_shared_shim_reaper(worker_inner))
                .is_ok()
            {
                state.started = true;
            }
        }
        inner.wake.notify_one();
    }

    #[cfg(test)]
    fn pending_count(&self) -> usize {
        self.guard
            .inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .children
            .len()
    }
}

fn run_shared_shim_reaper(inner: std::sync::Arc<SharedShimReaperInner>) {
    loop {
        let mut state = inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while state.children.is_empty() && !state.owner_dropped {
            state = inner
                .wake
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        state
            .children
            .retain_mut(|child| matches!(child.try_wait(), Ok(None)));
        if state.children.is_empty() && state.owner_dropped {
            break;
        }
        if !state.children.is_empty() {
            let _ = inner
                .wake
                .wait_timeout(state, std::time::Duration::from_millis(250))
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// Spawn the Shim program DETACHED, like [`spawn_detached_process`], with a
/// cleared environment (only `PATH`, `HOME`, `TMPDIR`, `SystemRoot`), and
/// register it with the engine-owned O(1) [`SharedShimReaper`].
pub(crate) fn spawn_shim_process_reaped(
    exe: &std::path::Path,
    args: &[std::ffi::OsString],
    log: &std::path::Path,
    reaper: &SharedShimReaper,
) -> std::io::Result<u32> {
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = out.try_clone()?;
    let mut command = std::process::Command::new(exe);
    command
        .args(args)
        .env_clear()
        .stdin(std::process::Stdio::null())
        .stdout(out)
        .stderr(err);
    for key in ["PATH", "HOME", "TMPDIR", "SystemRoot"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let child = spawn_detached_command(&mut command)?;
    let pid = child.id();
    reaper.track(child);
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_backend_constructs() {
        // On any host CI runs, `current()` must build the target's backend.
        // (Behavioral spawn/stop coverage lives in the supervisor + conformance
        // integration tests; this only proves the selection compiles + builds.)
        let _backend = current();
    }

    #[test]
    fn shared_shim_reaper_tracks_and_reaps_exited_child() {
        let reaper = SharedShimReaper::new();
        let mut cmd = std::process::Command::new(hekma_conformance::fake_agent_bin());
        cmd.args(["--exit-fast", "0"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let child = cmd.spawn().expect("spawn short-lived fake agent");
        reaper.track(child);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            if reaper.pending_count() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert_eq!(reaper.pending_count(), 0);
    }
}
