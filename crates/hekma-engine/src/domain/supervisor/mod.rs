//! The lifecycle supervisor (spine AD-1, AD-4, AD-12/AD-14/AD-15 seeds).
//!
//! The supervisor owns the running Agent Instances' process handles in memory
//! for the current engine lifetime and drives every lifecycle transition:
//!
//! 1. apply the transition table ([`next_state`](super::transition::next_state)),
//! 2. spawn / stop via the per-OS
//!    [`ProcessBackend`](crate::ports::ProcessBackend) (selected in
//!    `backends/mod.rs`; the supervisor names only the trait + cfg-selected
//!    aliases — it is cfg-free),
//! 3. persist the new state via the [`Registry`], and
//! 4. emit the [`TransitionEvent`] (append to the per-instance log + return it).
//!
//! ## Cross-lifetime supervision (AD-5, story 1-6: IMPLEMENTED)
//!
//! The running-handle map lives for THIS engine's lifetime, but the write-ahead
//! spawn records (AD-5) persist across lifetimes. Story 1-6 IMPLEMENTS orphan
//! adoption: [`Supervisor::adopt_orphans`] (called from [`Engine::open`]) reads
//! every persisted [`SpawnRecord`] and re-attaches to a still-live process whose
//! start-time fingerprint matches (`backend.adopt`), re-populating the handle map
//! so `stop`/`pause`/`poll` work on it again; a record whose process is gone (or
//! whose PID was reused) reconciles to `failed`. So a process started by a prior
//! engine that CRASHED is now re-adopted (or honestly failed) — the single-
//! lifetime boundary is lifted for the durable-record case.
//!
//! ## Crash detection + Restart Policy (AD-5/AD-15, story 1-6)
//!
//! [`Supervisor::poll_once`] is the reaper: it polls every held handle via the
//! EXISTING `backend.poll` and, on an unrequested `Exited` for an instance the
//! store still shows `running`/`paused`, applies the EVENT-driven `running →
//! failed` edge (a [`TransitionCause::Crashed`]) and consults the per-instance
//! [`RestartPolicy`] to decide whether to schedule a restart (returning a
//! [`RestartPlan`] the engine cadence times). The reaper + restart executor stay
//! SYNC + cfg-free; the engine owns the poll interval and the backoff timer.
//!
//! ## What "an event" is here (AD-14 seed)
//!
//! Each transition RECORDS a [`TransitionEvent`] to the per-instance log and
//! returns it (observable to tests / embedders). Since story 7-2 the supervisor
//! ALSO PUBLISHES each committed event onto the bounded event bus (the
//! `domain::bus` module, FR-33) — at the SAME commit points where the logs
//! append, so bus order == durable append order. The bus is additive to the
//! log/query surface, which stays the machine-authoritative record.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hekma_adapter_api::{
    Capability, ConfigMapping, ExitClass, ExitCodeClasses, LivenessCheck, OsId, SupportLevel,
};

use crate::adapter::{self, ConfigApplyError, LaunchResolveError};
use crate::backends;
use crate::ports::{
    assemble_usage_event, BackendError, LogCapture, LogCaptureMode, MemoryBackingKind, ParsedUsage,
    ProcessBackend, ProcessStatus, RunStore, SelfReportedUsageSource, SpawnRecord, SpawnSpec,
    UsageSource, KILL_CONFIRM_TIMEOUT, LOG_ROTATE_GENERATIONS,
};
use crate::time::now_rfc3339;

use super::budget::{BreachAction, BreachScope};
use super::bus::{EngineEvent, EventBus};
use super::config::{self, ConfigLayer};
use super::cost::{EstimateLabel, Micros};
use super::error::EngineError;
use super::event::{
    BreachDimension, BudgetBreachEvent, LogLine, LogStream, TransitionCause, TransitionEvent,
};
use super::governance;
use super::instance::AgentInstance;
use super::lifecycle::LifecycleState;
use super::name::InstanceName;
use super::outbox::OUTBOX_MAX_BYTES;
use super::registry::Registry;
use super::restart::{
    is_crash_loop, next_consecutive_failures, BackoffSchedule, RestartPolicy,
    MAX_CONSECUTIVE_FAILURES, STABLE_RUN_WINDOW,
};
use super::runs::ops::RunFate;
use super::transition::{next_state, LifecycleCommand};
use super::usage::{RunId, UsageUpdateEvent};

/// The default graceful-shutdown window before a stop escalates to a forced kill
/// (AC3). Per-instance configurable via [`Supervisor::stop`]'s `window` argument;
/// this is the conservative fallback when the caller passes `None`.
pub const DEFAULT_STOP_WINDOW: Duration = Duration::from_secs(30);

/// How long to watch a freshly spawned process for an immediate failure before
/// declaring it `running` (the startup SURVIVAL definition, `[ASSUMPTION]`).
///
/// Renamed from `READINESS_WINDOW` when real readiness probes arrived (Epic 18):
/// "adapter ready" is now the DECLARED probe passing (or, with none, this
/// legacy spawn-and-survive heuristic). The name keeps the two notions from
/// blurring — this window is only "the process spawned and did not die during
/// this short startup window". A process that exits (especially non-zero) within
/// it is treated as a launch failure (AC2 "immediate non-zero exit during
/// startup"). Kept small so `start` stays snappy; the fake test agent's
/// `--exit-fast` path exits well inside it.
const STARTUP_SURVIVAL_WINDOW: Duration = Duration::from_millis(300);

/// How often the readiness watch polls the freshly spawned process.
const READINESS_POLL: Duration = Duration::from_millis(10);

/// The bound a STANDALONE cooperative pause/resume command (`kt agent pause` /
/// `kt agent resume` on an adapter declaring the lifecycle pair) may run for
/// before the engine KILLS it and rejects the transition (story 18-4). A bare
/// verb should not hang a CLI for minutes; a drain's wait may legitimately
/// span in-flight work, so the DRAIN bound governs the command there instead
/// (the two-tier rule the spec fixes — two named constants, both documented).
/// Engine-owned, beside the other cadence constants; pinned by unit test.
pub(crate) const PAUSE_COMMAND_CAP: Duration = Duration::from_secs(30);

/// The DRAIN composite's DEFAULT bound (story 18-4): the middle tier of the
/// three-tier rule (CLI `--timeout-ms` > `[drain].timeout_ms` > this default),
/// applied when an adapter declares a `[lifecycle.pause]` command but NO
/// `[drain]` section — the verb must work, so the composite needs a bound.
/// Engine-owned, beside the other cadence constants; pinned by unit test.
pub(crate) const DRAIN_DEFAULT_BOUND: Duration = Duration::from_secs(30);

/// How RECENT an idle file's mtime must be for the drain composite to read it
/// as the idle signal (story 18-4): the small engine-owned freshness slack the
/// spec sanctions (freshness, not existence — a file touched once at startup
/// must not read idle forever, and an absent file reads NOT idle, 18-2's
/// absent ≡ stale precedent). The slack is what makes a one-shot touch the
/// agent performs WHEN ITS WORK DRAINS observable: the wait's poll sees the
/// fresh mtime within this window of the touch. Shared with
/// `probe_kinds::file_fresh`, the same evaluator readiness/liveness use.
///
/// Review round 1 (C5): the plain-ms constant is the one the wait loop
/// actually passes to `file_fresh` (whose parameter is `u64`), and the
/// `Duration` is BUILT from it — the old conversion
/// (`try_from(..).unwrap_or(.. as u64)`) was self-defeating (its fallback was
/// exactly the truncating cast `try_from` rejects), so the number now has ONE
/// spelling.
pub(crate) const DRAIN_IDLE_FRESH_SLACK_MS: u64 = 2_000;

/// How long the bounded lifecycle-command runner waits for a KILLED child's
/// reap before proceeding anyway (story 18-4 review round 1, A5): a plain
/// `wait()` after the kill can block forever on an unkillable (D-state)
/// child, wedging the verb — and the supervisor mutex with it — past its
/// bound. At this bound the runner emits ONE diagnostic naming the stuck
/// child and proceeds; never blocks past it. Engine-owned, beside the other
/// cadence constants; pinned by unit test.
pub(crate) const KILL_REAP_BOUND: Duration = Duration::from_secs(5);

/// How often the bounded pause-command runner polls the child (story 18-4):
/// both the standalone cap and the drain-composite deadline are DEADLINE-based
/// (an `Instant` bound, never a measured-duration comparison), so this interval
/// only bounds detection latency and kill overshoot.
pub(crate) const BOUNDED_COMMAND_POLL: Duration = Duration::from_millis(20);

/// How often the drain composite's bounded wait polls its conditions (story
/// 18-4): the pause command's completion and the idle file's freshness. Like
/// [`BOUNDED_COMMAND_POLL`] it only bounds latency — the composite's bound is
/// a single `Instant` deadline fixed at the drain's start.
pub(crate) const DRAIN_WAIT_POLL: Duration = Duration::from_millis(25);

/// AI-12: how many CONSECUTIVE `backend.poll` errors on one held handle the
/// crash reaper tolerates as "transient, treat as still-alive" before it stops
/// trusting that reading and treats the handle as a crash signal. At the engine
/// cadence (~250ms per reaper tick) this bounds a permanently un-pollable
/// handle at roughly 2.5s of silent non-detection — instead of FOREVER (the old
/// `Err(_) => None` swallowed every error, so a handle the backend could never
/// again poll was never crash-detected). A single-digit error burst (a
/// transient syscall hiccup) stays below it and keeps the historical
/// tolerate-and-retry behavior.
const MAX_CONSECUTIVE_POLL_ERRORS: u32 = 10;

/// AI-12 (loop 1): how many characters of the LAST poll error's text the
/// persistent-poll-failure crash cause carries. Bounded so a pathological
/// error string cannot bloat the event log; enough to name the actual why
/// (e.g. the injected fault text, an OS errno message, a procfs failure).
const POLL_ERROR_CAUSE_MAX_CHARS: usize = 200;

/// AI-12 (loop 2): how many CONSECUTIVE environmental ticks the corroboration
/// guard tolerates before it stops granting blanket immunity. Corroboration
/// needs readable peers; two persistently broken (or flaky) handles erroring
/// together every tick would otherwise defeat crash detection FOREVER — the
/// exact hole AI-12 closed. At ~250ms per reaper tick, 40 ticks ≈ 10s of
/// continuous multi-handle failure, after which the per-handle streak path
/// resumes (and trips `MAX_CONSECUTIVE_POLL_ERRORS` ticks later) with a
/// diagnostic naming the escalation.
const MAX_CONSECUTIVE_ENVIRONMENTAL_TICKS: u32 = 40;

/// AI-41 (loop 2): how many consecutive failed drain passes the MidRun cursor
/// may stay parked at the SAME byte offset before the block is skipped with a
/// diagnostic. Bounds both the park (a permanently poisoned row cannot wedge
/// the cursor forever) and the diagnostic noise (≤ one diagnostic per attempt
/// per offset, then the skip note).
const USAGE_PARK_MAX_ATTEMPTS: u32 = 3;

/// AI-13's cause vocabulary for a CODE-LESS exit (`code: None`), shared by the
/// reaper's crash path and the release pass's released-exit reconcile so the
/// two surfaces cannot drift (issue #387). An ADOPTED handle's code is
/// unrecoverable BY STRUCTURE — this engine is not the parent, so it reads
/// liveness via `kill(pid, 0)` + the start-time fingerprint and can never hold
/// an `ExitStatus` — while the engine's OWN child's code-less exit IS a signal
/// termination (`try_wait` held the authoritative status; on Unix
/// `ExitStatus::code() == None` ⟺ `WIFSIGNALED`). On WINDOWS the adopted
/// handle's poll reads the real code via `GetExitCodeProcess`
/// (backends/windows reap_if_exited), so a code-less exit there is
/// genuinely-unreadable, not signal-shaped — both fragments are worded for
/// that honesty.
const CODE_LESS_ADOPTED_FRAGMENT: &str =
    "exit code unavailable — adopted process is not this engine's child";

/// The own-child counterpart of [`CODE_LESS_ADOPTED_FRAGMENT`] (see its doc
/// for the platform shape and why one const guards both surfaces).
const CODE_LESS_SIGNAL_FRAGMENT: &str = "terminated by signal";

/// A scheduled restart of a crashed instance (story 1-6, AC4). Returned by
/// [`Supervisor::poll_once`] for each crashed `on-failure` instance that has not
/// hit the crash-loop threshold; the engine cadence sleeps [`RestartPlan::delay`]
/// then calls [`Supervisor::restart`] with the plan's `attempt`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestartPlan {
    /// The instance to restart.
    pub name: InstanceName,
    /// The consecutive restart attempt number (1-based) this plan represents.
    pub attempt: u32,
    /// The backoff to wait before performing the restart.
    pub delay: Duration,
}

/// The Restart Policy outcome for a just-crashed instance (internal to the
/// reaper). Carries the crash cause to record in the event log — enriched with
/// the policy conclusion on a terminal outcome so the failed cause survives after
/// the write-ahead record is cleared — and, when a restart is scheduled, the
/// [`RestartPlan`] the engine cadence should time.
struct RestartDecision {
    /// The crash cause detail to record on the `running → failed` event.
    crash_cause: String,
    /// The restart to schedule, or `None` on a terminal (`never`/crash-loop) outcome.
    plan: Option<RestartPlan>,
}

/// Truncate a diagnostic string for inclusion in a crash cause (AI-12, loop 1):
/// the operator gets the actual why (the last poll error's text), bounded so a
/// pathological message cannot bloat the event log. Pure — unit-tested.
fn truncate_for_cause(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max_chars).collect();
    cut.push('…');
    cut
}

/// One held handle's SAME-TICK poll result (AI-12, loop 1): every handle is
/// polled once per reaper pass BEFORE any crash handling, so the pass can
/// corroborate — a poll error shared by MULTIPLE handles in one tick is an
/// environmental condition, not a per-handle fault.
enum PollOutcome {
    /// `Ok(ProcessStatus::Alive)`.
    Alive,
    /// `Ok(ProcessStatus::Exited { code })`.
    Exited(Option<i32>),
    /// `Err(_)` — carries the error for the streak decision + the crash cause.
    Errored(BackendError),
}

/// The AI-12 verdict for ONE reaper poll of one held handle — what this pass's
/// `backend.poll` result means for crash detection.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PollVerdict {
    /// A clean `Alive` read: still alive — and the handle's consecutive
    /// poll-error streak RESETS.
    Alive,
    /// The process exited with the given (possibly unknown) code — crash input,
    /// exactly as before AI-12.
    Exited(Option<i32>),
    /// A poll error whose streak stays BELOW [`MAX_CONSECUTIVE_POLL_ERRORS`] —
    /// tolerated as transient (the historical behavior for a short error burst);
    /// the next pass re-checks. The streak increments.
    TransientError,
    /// A poll error that reached [`MAX_CONSECUTIVE_POLL_ERRORS`] — the handle can
    /// no longer be trusted as "still alive": CRASH INPUT (the instance is
    /// reconciled to `failed` with a cause naming the persistent poll failure),
    /// never a silent `None` forever.
    PersistentError,
}

/// Decide what one reaper poll means (AI-12). Pure — no I/O, no locks — so the
/// streak policy is unit-testable without a backend. `previous_streak` is the
/// handle's consecutive `backend.poll` error count BEFORE this pass; the returned
/// pair is the verdict and the streak to store for the next pass.
///
/// * `Ok(Alive)` → [`PollVerdict::Alive`], streak reset to 0;
/// * `Ok(Exited)` → [`PollVerdict::Exited`], streak reset to 0 (the handle is
///   leaving the map anyway);
/// * `Err(_)`, `previous_streak + 1 < MAX` → [`PollVerdict::TransientError`]
///   (streak `previous_streak + 1`);
/// * `Err(_)`, `previous_streak + 1 >= MAX` → [`PollVerdict::PersistentError`].
fn poll_verdict(
    previous_streak: u32,
    poll: Result<ProcessStatus, BackendError>,
) -> (PollVerdict, u32) {
    match poll {
        Ok(ProcessStatus::Alive) => (PollVerdict::Alive, 0),
        Ok(ProcessStatus::Exited { code }) => (PollVerdict::Exited(code), 0),
        Err(_) => {
            let streak = previous_streak.saturating_add(1);
            if streak >= MAX_CONSECUTIVE_POLL_ERRORS {
                (PollVerdict::PersistentError, streak)
            } else {
                (PollVerdict::TransientError, streak)
            }
        }
    }
}

/// The crash input the reaper acts on for one held handle — an observed exit
/// (with its code, `None` when the backend cannot report one) or, new under
/// AI-12, a handle that went permanently un-pollable.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CrashInput {
    /// `backend.poll` reported a real exit.
    Exited(Option<i32>),
    /// `MAX_CONSECUTIVE_POLL_ERRORS` consecutive poll errors — treated as a
    /// crash signal even though no exit was observed. `sole_handle` records
    /// that the failing handle was the ONLY held handle (AI-12, loop 2): its
    /// errors could never be corroborated against peers, so the cause must say
    /// a single-handle fleet cannot distinguish a per-handle fault from a
    /// platform-wide one.
    PersistentPollFailure { sole_handle: bool },
}

/// How [`Supervisor::drain_usage_for`] (and, story 12-4, the observed sibling
/// [`Supervisor::drain_observed_for`]) treats a drain — the difference is
/// whether a failure can be retried by a later pass: MidRun parks and retries
/// (bounded), Terminal announces the loss (no next pass). For the log-tail
/// drain it ALSO decides whether a final newline-less line is consumed now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrainMode {
    /// The process is (believed) still alive — the reaper cadence. Consume only up
    /// to the last newline; a partial final line may still be completed, so it waits
    /// for the next pass.
    MidRun,
    /// The process is DEAD (drain-on-stop / drain-on-reap) — no more bytes will ever
    /// append. Consume the WHOLE tail, INCLUDING a final newline-less line, so a last
    /// usage line flushed without a trailing `\n` is not stranded and lost when the
    /// next Run's cursor anchors past it.
    Terminal,
}

/// What a single [`Supervisor::drain_usage_for`] pass should do with the captured
/// log, decided purely from `(bytes, cursor, mode)` (story 3-1 — the H1 terminal-
/// tail rule + the M2 shrink guard, unit-testable without a process handle).
#[derive(Clone, Debug, PartialEq, Eq)]
enum DrainPlan {
    /// The log shrank below the cursor (a truncate/rotation — M2). Snap the cursor
    /// to `new_cursor` (the new length) and ingest NOTHING — never re-read from 0
    /// under the same live `run_id` (that would double-count → an inflated bill).
    Shrunk { new_cursor: u64 },
    /// No complete unit to consume this pass (an empty tail, or a MidRun tail with no
    /// newline yet). Leave the cursor where it is.
    Nothing,
    /// Consume `bytes[range]` and set the cursor to `new_cursor`.
    Consume {
        range: std::ops::Range<usize>,
        new_cursor: u64,
    },
}

/// Decide what one drain pass reads (spine AD-7; story 3-1 H1/M2). Pure — no I/O.
///
/// * Shrink (M2): `cursor > len` ⇒ [`DrainPlan::Shrunk`] (snap to `len`, ingest
///   nothing) — the anti-double-count fallback for a truncated/rotated log.
/// * Otherwise consume the tail `bytes[cursor..]`:
///   - [`DrainMode::Terminal`] consumes the WHOLE tail (the process is dead; a
///     final newline-less usage line must land now or be lost — H1).
///   - [`DrainMode::MidRun`] consumes only up to the last `\n` (a live process may
///     still complete a partial final line on a later pass); no newline ⇒ nothing.
fn plan_drain(bytes: &[u8], cursor: u64, mode: DrainMode) -> DrainPlan {
    let len = bytes.len() as u64;
    if cursor > len {
        return DrainPlan::Shrunk { new_cursor: len };
    }
    let start = cursor as usize;
    let tail = &bytes[start..];
    let consumable = match mode {
        DrainMode::Terminal => tail.len(),
        DrainMode::MidRun => match tail.iter().rposition(|b| *b == b'\n') {
            Some(pos) => pos + 1, // include the newline
            None => 0,            // no complete line yet — nothing to consume
        },
    };
    if consumable == 0 {
        return DrainPlan::Nothing;
    }
    DrainPlan::Consume {
        range: start..start + consumable,
        new_cursor: cursor + consumable as u64,
    }
}

/// The outcome of ONE incremental read of an instance's agent-output log for a
/// usage drain (AI-63) — the input `drain_usage_for` feeds to the UNCHANGED
/// [`plan_drain`].
///
/// **Why this exists (the billing-critical stall it fixes):** the metered
/// `agent.log` is NEVER rotated (Epic 4 shipped rotation only for the off-lock
/// attributed `output.log`, not this file). The previous `drain_usage_for` did
/// `std::fs::read(&path)` — reading the ENTIRE file into memory — on EVERY
/// crash-reaper tick (~250ms, per running instance), while BOTH global locks
/// (Registry + Supervisor) were held. For a long-running agent the file grows
/// without bound, so that whole-file read grows without bound and every fleet
/// operation stalls longer the longer the engine runs. [`read_usage_tail`] reads
/// ONLY `[cursor, len)` — the bytes appended since the last drain — which is all
/// [`plan_drain`] ever looked at anyway (it inspects only `bytes[cursor..]` and
/// `bytes.len()`); the already-consumed `[0, cursor)` prefix was pure waste.
#[derive(Debug, PartialEq, Eq)]
enum UsageTail {
    /// The log could not be opened / stat'd / read this pass — a best-effort
    /// skip, BYTE-FOR-BYTE the old `let Ok(bytes) = std::fs::read(..) else
    /// { return }`: the cursor is left untouched and the next pass retries (the
    /// DB is the source of truth). Ingest nothing.
    Unavailable,
    /// The file is SHORTER than the cursor (a truncate/rotation — the M2 guard).
    /// The SAME decision as [`DrainPlan::Shrunk`]: snap the cursor to `new_cursor`
    /// (the new length) and ingest nothing this pass — NEVER re-read from 0 under
    /// the same live `run_id` (that re-ingests already-counted lines → a
    /// double-count → an INFLATED bill). Detected HERE rather than in
    /// [`plan_drain`] because a shrink is exactly the case where `len - cursor`
    /// would underflow, so it must be caught before computing how many tail bytes
    /// to read.
    Shrunk {
        /// The file's new (shorter) length — the value the cursor snaps to.
        new_cursor: u64,
    },
    /// `bytes` is exactly the on-disk region `[cursor, len)` — BYTE-FOR-BYTE what
    /// the old code's `bytes[cursor..]` whole-file slice held, obtained WITHOUT
    /// reading (or allocating) the already-consumed `[0, cursor)` prefix. Fed
    /// straight to [`plan_drain`] with a 0 base (see [`Supervisor::drain_usage_for`]).
    Tail {
        /// The tail bytes `[cursor, len)`; empty when nothing new was appended.
        bytes: Vec<u8>,
    },
}

/// Read ONLY the new tail (`[cursor, len)`) of the agent-output log at `path`
/// for a usage drain (AI-63) — the incremental replacement for the previous
/// whole-file `std::fs::read`. This is PURE I/O; the CONSUMPTION decision stays
/// in the unchanged, adversarially-reviewed [`plan_drain`] (Epic 3, spine AD-7).
///
/// Mirrors [`crate::ports`]'s off-lock `tail_new_lines` (the proven
/// attributed-log tailer) — open, stat the length, seek to the cursor, read only
/// `len - cursor` bytes, guard the shrink case:
/// * open fails (a missing/unreadable file) ⇒ [`UsageTail::Unavailable`] — the
///   same best-effort skip the old `std::fs::read` `Err(_)` arm made;
/// * `len < cursor` ⇒ [`UsageTail::Shrunk`] — the M2 guard, snap forward + ingest
///   nothing, matching [`DrainPlan::Shrunk`] exactly;
/// * `len == cursor` ⇒ an EMPTY [`UsageTail::Tail`] (the reaper's common case:
///   nothing appended since the last tick) — [`plan_drain`] then returns
///   [`DrainPlan::Nothing`], exactly as the old whole-file path did at end-of-log,
///   and no `seek`/`read` syscall is issued;
/// * otherwise seek to `cursor` and read EXACTLY `len - cursor` bytes — the tail.
///
/// **Why the tail is byte-identical to the old whole-file slice:** it is
/// literally the same on-disk region `[cursor, len)` of the same file.
/// [`plan_drain`] only ever inspected `bytes[cursor..]` and `bytes.len()`; the
/// `[0, cursor)` prefix it never touched is precisely what this skips reading.
/// So the block later handed to `usage_source.drain` and the resulting
/// `usage_cursor` are UNCHANGED for every input — see [`Supervisor::drain_usage_for`]
/// for the (tail-relative range + absolute cursor) coordinate translation.
///
/// **Snapshot semantics:** the read is capped to the length stat'd at entry
/// (`read_exact` of exactly `len - cursor` bytes), so any bytes the live agent
/// appends AFTER the stat are simply left for the next pass — a stable per-pass
/// snapshot, exactly like the old `std::fs::read` captured whatever existed at
/// its call. The rare shrink BETWEEN the stat and the read makes `read_exact`
/// fall short ⇒ [`UsageTail::Unavailable`] (skip, retry next pass; the cursor is
/// untouched, so no miscount).
///
/// **No per-pass byte/line cap (deliberate — unlike `tail_new_lines`):** see
/// [`Supervisor::drain_usage_for`]'s docs for why capping this read would risk a
/// billing regression (the Terminal drain is single-shot, so a capped remainder
/// would be permanently stranded → an under-count, reintroducing H1).
fn read_usage_tail(path: &Path, cursor: u64) -> UsageTail {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else {
        return UsageTail::Unavailable;
    };
    let Ok(len) = file.metadata().map(|m| m.len()) else {
        return UsageTail::Unavailable;
    };
    if len < cursor {
        // M2 shrink guard — matches plan_drain's `cursor > len` branch.
        return UsageTail::Shrunk { new_cursor: len };
    }
    let want = len - cursor; // no underflow: `len >= cursor` guaranteed above.
    if want == 0 {
        // Nothing appended since the last drain — the reaper's common case.
        // Skip the seek/read entirely; plan_drain on an empty tail is `Nothing`.
        return UsageTail::Tail { bytes: Vec::new() };
    }
    if file.seek(SeekFrom::Start(cursor)).is_err() {
        return UsageTail::Unavailable;
    }
    let mut buf = vec![0u8; want as usize];
    if file.read_exact(&mut buf).is_err() {
        // A transient read hiccup (or a shrink racing the stat above) — skip this
        // pass, cursor untouched, retry next pass. No bytes ingested ⇒ no miscount.
        return UsageTail::Unavailable;
    }
    UsageTail::Tail { bytes: buf }
}

/// What one `Supervisor::read_agent_log_since` poll should do, decided purely
/// from `(bytes, cursor)` (story 4-2, Task 5, AC-D/AC-H/AC-G). MIRRORS (does
/// NOT literally reuse) [`plan_drain`]'s shrink-guard + "consume only up to
/// the last complete newline" shape — deliberately kept as an INDEPENDENT
/// pure function rather than a shared generalization: this is Epic 4's READ
/// path, `plan_drain` is Epic 3's adversarially-reviewed BILLING ingestion
/// path (story 3-1/AD-7), and coupling them would put a change to one at risk
/// of silently affecting the other's already-hardened behavior (a
/// genericization was evaluated and deliberately NOT taken — Task 1's Dev
/// Notes).
#[derive(Clone, Debug, PartialEq, Eq)]
enum FollowPlan {
    /// The file is SHORTER than the cursor — a rotation happened since the
    /// last poll. Snap the cursor to `new_cursor` (the file's new length) and
    /// deliver nothing new THIS pass; the caller detects the snap-back
    /// (`new_cursor < cursor`) and prints the one-line rotation notice
    /// (Task 6) — never a claim of completeness across the boundary.
    Shrunk { new_cursor: u64 },
    /// Consume `bytes[range]` (a whole number of COMPLETE lines only — a
    /// trailing partial line, if any, waits for the next poll, exactly like
    /// `plan_drain`'s MidRun tail rule) and advance the cursor to
    /// `new_cursor`.
    Consume {
        range: std::ops::Range<usize>,
        new_cursor: u64,
    },
}

/// Decide what one `read_agent_log_since` poll reads. Pure — no I/O.
fn plan_follow(bytes: &[u8], cursor: u64) -> FollowPlan {
    let len = bytes.len() as u64;
    if cursor > len {
        return FollowPlan::Shrunk { new_cursor: len };
    }
    let start = cursor as usize;
    let tail = &bytes[start..];
    let consumable = match tail.iter().rposition(|b| *b == b'\n') {
        Some(pos) => pos + 1,
        None => 0,
    };
    FollowPlan::Consume {
        range: start..start + consumable,
        new_cursor: cursor + consumable as u64,
    }
}

/// The in-memory supervision state for ONE running Agent Instance (story 3-1).
///
/// Beyond the process [`Handle`](backends::Handle) the supervisor has always held,
/// this carries the metering context ingestion needs during the instance's Run:
/// the current [`RunId`] (minted at `starting`, spine AD-7), the declared metering
/// source (its wire string, stamped on every ingested [`UsageEvent`]), and a byte
/// CURSOR into the per-instance agent-output log so each reaper pass ingests only
/// the NEWLY-captured tail (never re-reading — and never re-attributing a prior
/// Run's lines under a fresh Run id after a stop→start). It lives for THIS engine
/// lifetime alongside the handle, exactly like the handle map it replaced.
struct Supervised {
    /// The backend-owned process handle (group/job control).
    handle: proc::ProcHandle,
    /// The current Run this instance is in (spine AD-7) — minted at `starting`.
    run_id: RunId,
    /// The declared Metering Source wire string (`self-reported` / `engine-observed`),
    /// stamped on every [`UsageEvent`] ingested during this Run.
    metering_source: String,
    /// Byte offset already consumed from the agent-output log — the ingestion read
    /// cursor. Advanced past each block the drain reads, so lines are ingested at
    /// most once from the capture (the DB dedup is the second, authoritative guard).
    usage_cursor: u64,
    /// AI-41 (loop 2): the MIDRUN park bound — `Some((parked_cursor, attempts))`
    /// while a store error keeps the cursor parked at `parked_cursor`; `attempts`
    /// counts consecutive failed drain passes AT THAT OFFSET (any different
    /// offset resets it). Past [`USAGE_PARK_MAX_ATTEMPTS`] the block is skipped
    /// with a loud diagnostic, so a permanently poisoned row cannot wedge the
    /// cursor (and silently strand every later usage event for the Run) forever.
    usage_park_attempts: Option<(u64, u32)>,
    /// The STDERR sentinel channel's byte cursor (story 14-3, T3) — the
    /// acp-kind twin of [`Supervised::usage_cursor`], anchored the same way
    /// (at the captured stderr log's pre-spawn length) and advanced by the
    /// SAME AI-41 discipline. An acp instance's stdout is the ACP protocol
    /// stream, so its self-reported sentinel lines arrive on STDERR, which
    /// the backend captures into `agent-stderr.log`; this cursor keeps the
    /// two channels' drains disjoint. Zero for a non-acp instance (never
    /// drained).
    stderr_usage_cursor: u64,
    /// The stderr sentinel channel's AI-41 park (the exact twin of
    /// [`Supervised::usage_park_attempts`], per channel — a store error on
    /// one channel must not wedge the other's retry identity).
    stderr_usage_park_attempts: Option<(u64, u32)>,
    /// Story 14-3 (T3): whether ANY well-formed `KTESIO_USAGE` sentinel line
    /// has been parsed from either self-reported channel this Run. The honest
    /// gap notice reports "lines seen" vs "no lines seen" from THIS flag (a
    /// parse-time fact about the agent's behavior), never inferred from the
    /// ledger. Resets with the Run (a fresh `Supervised` starts false).
    sentinel_lines_seen: bool,
    /// Story 14-3 (T2): whether this Run's instance is the builtin `acp`
    /// kind. Gates the stderr sentinel drain (acp-only: every other kind's
    /// sentinel channel is stdout) — a plain fact carried beside the handle
    /// so the drain cadence never re-reads the registry per tick.
    is_acp: bool,
    /// Phase 2B: whether this Run's instance is the native `claude` kind.
    is_claude: bool,
    /// Monotonic sequence counter for Claude `stream-json` self-reported usage.
    claude_usage_seq: u64,
    /// Last persisted Claude `stream-json` session UUID (to avoid redundant DB writes).
    claude_session_id: Option<String>,
    /// Story 17-4 (review finding 11): the capture posture THIS ENGINE used
    /// when it spawned this process — the per-Run truth the metadata-mode
    /// unlink and the capture-read refusal consult, never the engine's
    /// CURRENT mode (an instance adopted from another engine was spawned
    /// under the ORIGINATING engine's posture, which this engine does not
    /// know: `None` here. A `None` Run's raw logs are never unlinked — the
    /// host's mode must not destroy another engine's files — and refusal
    /// messages qualify the unknown provenance honestly).
    capture_mode: Option<LogCaptureMode>,
    /// The launch generation this handle meters under (story 21-1): bumped
    /// in state.db at every spawn, Restart Policy relaunch and adoption, and
    /// stamped on every usage row, so an engine-minted sequence that restarts
    /// (the observed listener after an adoption) or an agent's sequence after
    /// a relaunch never collides with an earlier attach's rows. (The per-Run
    /// breach latch that lived here moved into state.db's `run_latches`.)
    launch_generation: u64,
    /// Story 23-1: whether this Run's model calls meter through the shared
    /// Metering Proxy (an `engine-observed` instance, whose agent received
    /// the proxy's Run route as its base URL). `false` for `self-reported`.
    observed_route: bool,
    /// Set when a PRIOR [`Supervisor::stop`] call on this handle's `stop_inner`
    /// pass got [`BackendError::StopUnconfirmed`] back from the backend (fix
    /// pass, review of #80 follow-up — the CRITICAL finding): SIGKILL was sent
    /// but death could not be confirmed within [`KILL_CONFIRM_TIMEOUT`], most
    /// likely because the process is stuck in an OS-level uninterruptible I/O
    /// wait. Defaults `false` for a freshly started OR adopted instance (an
    /// ordinary stop attempt never sets it). Lets BOTH a RETRY `stop()` call
    /// (see `stop_inner`'s docs) and the crash reaper (`poll_once`) recognize
    /// "this handle's death is pending reconciliation" — via a cheap,
    /// NON-BLOCKING liveness poll, never a repeat of the whole bounded
    /// SIGTERM/SIGKILL/confirm sequence — distinctly from an ORDINARY
    /// in-flight stop or an externally-forced `stopping` row (neither of
    /// which ever sets this flag), so this fix pass changes behavior ONLY
    /// for the specific scenario it targets.
    stop_unconfirmed: bool,
    /// Whether this handle was ADOPTED (re-acquired by
    /// [`Supervisor::adopt_orphans`] from a prior engine session) rather than
    /// spawned by THIS engine (AI-13). An adopted handle is not the engine's
    /// child, so its exit code is unrecoverable — `Exited { code: None }` for an
    /// adopted process means "code UNAVAILABLE", and the crash cause must say so
    /// instead of asserting a signal termination it cannot prove. `false` for a
    /// freshly spawned process (whose `code: None` genuinely means "terminated by
    /// a signal" — `try_wait` had the authoritative `ExitStatus`).
    adopted: bool,
    /// The instance's ACP connection (story 14-1, spine AD-19) — `Some` only
    /// for a freshly started `acp` instance whose handshake + `session/new`
    /// completed this engine lifetime. Holds the reader thread's shared
    /// state, the bounded writer, the session id, the in-flight-turn flag,
    /// and the surfaced-notice queue (drained by the reaper cadence through
    /// `emit_diagnostic`). `None` for every other kind and for an ADOPTED
    /// `acp` instance (its pipe halves died with the spawning engine; the
    /// honest adoption note says so; `session/load` resume is story 14-2).
    /// Dropping the `Supervised` drops the connection, which closes the
    /// child's stdin — the connection teardown on stop/drop/terminal-settle.
    acp: Option<crate::acp::AcpConnection>,
    /// The declared `[liveness]` check (story 18-2), RESOLVED at spawn —
    /// `None` for a manifest without the section (process liveness only,
    /// byte-identical) or an adopted instance whose adapter manifest could
    /// not be resolved (ONE honest degradation diagnostic at adoption, then
    /// this stays `None` — the reaper skips it silently thereafter, exactly
    /// like a manifest that declares no check). The reaper evaluates it ONE
    /// attempt per tick while the persisted state is EXACTLY `running`.
    liveness_check: Option<LivenessCheck>,
    /// The OPEN liveness failure window (story 18-2): `Some(elapsed)` while
    /// the declared signal has been failing CONTINUOUSLY (stamped at the
    /// first failing attempt, `None` otherwise). The unifying semantic —
    /// failing continuously for `max_age_ms` fails the instance — reads this
    /// against `liveness_check`'s window; a Fresh attempt clears it (one
    /// recovery diagnostic when it was open). Lives on `Supervised`, so it
    /// RESETS with the Run (restart = fresh window) and PAUSES with the
    /// instance — and a RESUME also CLEARS it (review round 1, P1): the
    /// elapsed time measured BEFORE the pause is not evidence about a
    /// different process instance (resume may land a fresh or resumed
    /// process), so the clock restarts at resume — the failure cannot land
    /// before a full fresh window has elapsed after the instance is running
    /// again.
    liveness_failing_since: Option<std::time::Instant>,
    /// How many times this Run's liveness window has REOPENED after a
    /// recovery (review round 1, P6): `0` for a fresh spawn, reset per Run,
    /// fresh (0) after adoption. Bounds the first-failure/recovery diagnostic
    /// PAIR spam for a flapping signal: the first 3 reopen cycles emit their
    /// pairs; from the 4th window-open onward the reaper stays silent except
    /// for ONE suppression note at reopen #3 (the signal is flapping — the
    /// operator was told three times; persistence, not chatter, is the
    /// contract). The window itself NEVER stops expiring: a suppressed
    /// diagnosis still fails the instance when the window crosses.
    liveness_reopens: u32,
    /// The declared `[exit_codes]` classes (story 18-3), RESOLVED at
    /// spawn/adoption — `None` for a manifest without the section (no
    /// classification: every unrequested exit is a crash, byte-identical)
    /// or an adopted instance whose adapter manifest could not be resolved
    /// (ONE honest degradation diagnostic at adoption, then this stays
    /// `None` — the reaper classifies nothing, exactly like a manifest that
    /// declares no classes). The crash classifier consults it ONLY for a
    /// `CrashInput::Exited(Some(code))` out of `running` (launch-phase
    /// exits and signal exits never classify).
    exit_codes: Option<ExitCodeClasses>,
    /// Story 18-3: when THIS engine last saw the instance ENTER `running` —
    /// the stability anchor. Stamped at EVERY transition INTO `running`
    /// (the `starting → running` commit, every `paused → running` resume —
    /// a pause-interval never counts toward stability; the resumed run
    /// re-proves it) and at ADOPTION (an adopted instance's pre-adoption
    /// history is unknown, so the anchor is FRESH: a reset requires a full
    /// window of running under THIS engine's watch first — a long-watched
    /// adopted run resets exactly like a spawned one). A crash classification
    /// reads
    /// it THROUGH THE STATE GATE: only a crash out of EXACTLY `running`
    /// measures `running_since.elapsed()`; a crash out of any other state
    /// (e.g. `paused`) passes `None` — never a reset. Lives on
    /// `Supervised`, so a restart re-anchors it fresh with the new Run.
    running_since: std::time::Instant,
    /// Story 18-4: whether THIS Run is currently cooperatively paused — the
    /// pause was (or is to be) delivered by RUNNING the manifest's declared
    /// `[lifecycle.pause]` COMMAND, not by an OS signal. The stop ladder
    /// consults it (a cooperatively paused instance must not receive the OS
    /// resume signal — there is no signal suspension to undo; the command
    /// owns the suspension), the enforcement release pass consults it (its
    /// Cooperative arm emits an honest note instead of a signal), and
    /// `note_committed_resume_edge` clears it on EVERY committed
    /// paused → running edge so the flag can never outlive its pause.
    /// Initialized `false` at spawn, from `classify_pause_kind` at adoption
    /// and stop-only re-acquire (a handle re-acquired while paused under a
    /// command-declaring manifest resumes its cooperative posture honestly),
    /// set `true` in the cooperative pause arm after its transition commits,
    /// and never persisted (an engine restart re-derives it the same way the
    /// adoption path does — cross-lifetime honesty per the 18-4 spec).
    cooperatively_paused: bool,
}

/// A host-provided diagnostic sink (story 10-2): the writer every engine
/// diagnostic routes to when one is installed, instead of the default stderr.
///
/// The engine names the WIDE, thread-safe shape — `Arc<Mutex<Box<dyn Write +
/// Send>>>` — so a host can clone the `Arc` and share ONE sink across several
/// engines (or engine + non-engine components) in one process. The engine's
/// two AD-12 diagnostics (the DC-10 memory-delivery notice and the
/// enforcement breadcrumb) emit through it when one is installed; with no
/// sink the diagnostics go to stderr exactly as they always have (the default
/// path is byte-identical to the pre-sink behavior).
///
/// Each diagnostic arrives as ONE full line — the message text as it appears
/// on stderr today, `[hekma] ` prefixed, `\n` terminated — so a sink
/// receiving a diagnostic receives the exact bytes the default stderr path
/// would have emitted. Write failures are swallowed (the diagnostics are
/// best-effort by contract, AD-12 — a broken or closed host writer must never
/// fail or crash supervision), and a write PANIC in the host's `Write` impl
/// is caught and swallowed the same way — a host bug must never unwind
/// through the engine's supervisor critical section (that would poison the
/// supervisor mutex on its way out); the same sink keeps receiving later
/// diagnostics. The writer is invoked while the SUPERVISOR lock is held
/// (both emission sites are supervisor paths), so a sink's `Write` impl must
/// not re-enter the engine — a call that took the supervisor lock would
/// deadlock; routing the line onward inside the writer's own lock is fine.
///
/// Installing is ONE-WAY: `install_diagnostics` (reached via
/// [`Engine::with_diagnostics`] / [`Blocking::with_diagnostics`]) REPLACES
/// the current sink — it never removes one, so there is no uninstall back to
/// the stderr default. A host that wants the default back re-opens the
/// engine ([`Engine::open`](crate::Engine::open)), or installs its own writer
/// that emits to the process's stderr.
///
/// Install via [`Engine::open_with_diagnostics`](crate::Engine::open_with_diagnostics)
/// (airtight — the sink is in place before orphan adoption and before the
/// crash-detection reaper starts) or post-open via
/// [`Engine::with_diagnostics`](crate::Engine::with_diagnostics) /
/// [`Blocking::with_diagnostics`](crate::Blocking::with_diagnostics)
/// (install or rotate at any later point; rotation flushes the outgoing
/// writer before the swap so buffered bytes are not silently lost).
pub type DiagnosticSink = Arc<Mutex<Box<dyn Write + Send>>>;

/// Why [`Supervisor::set_serve_options`] refused (review finding 16): the
/// serve options are OPEN-TIME ONLY, and the guard turns misuse into a typed
/// refusal instead of a silent re-pin (a port change mid-flight would strand
/// already-started listeners; an allowlist flip would make sibling children
/// inconsistent).
#[derive(Debug, thiserror::Error)]
pub(crate) enum ServeOptionsRefused {
    /// A process is already supervised (a start or an adoption ran) — the
    /// lifecycle has begun, so the options can no longer be applied.
    #[error("serve options are open-time only: {held} process(es) are already supervised")]
    LifecycleBegun {
        /// How many processes are currently supervised.
        held: usize,
    },
    /// Applied twice on the same supervisor — even pre-lifecycle, the
    /// second application would silently overwrite the first's decision.
    #[error("serve options were already applied on this supervisor")]
    AlreadyApplied,
}

/// AD-18 Step 4: the supervisor's shared, `&self`-shaped state — the
/// process backend, the restart schedule, the event bus, the usage source,
/// the proxy's evaluation inbox and the fixed windows. None of it is
/// per-instance, so a later step can hand it out without the supervisor
/// lock.
pub(crate) struct SupervisorShared {
    pub(crate) backend: proc::ProcBackend,
    pub(crate) usage_source: SelfReportedUsageSource,
    pub(crate) backoff: BackoffSchedule,
    /// The event bus (story 7-2, FR-33): publishes at the three commit points
    /// (transition append, breach append, usage-ingestion commit) so a
    /// subscriber observes exactly the committed truth in commit order. The
    /// engine holds its own clone ([`Supervisor::event_bus`]) so
    /// `subscribe()` never takes the supervisor lock.
    pub(crate) events: EventBus,
    /// Phase 4A (PR 4.3): rich telemetry metric observations (ordinary-usage
    /// cost, proxy operation duration, reconciled cost, call dispositions, and
    /// rolling window breaches) streamed to OTLP exporters without changing the
    /// frozen `EngineEvent` enum.
    pub(crate) metrics: tokio::sync::broadcast::Sender<crate::domain::MetricObservation>,
    /// Story 23-1 — the proxy's evaluation inbox: committed proxied closes
    /// wait here for the reaper tick to publish them and act.
    pub(crate) inbox: Arc<crate::domain::pipeline::EvaluationInbox>,
    /// Story 18-3 — the stable-run window the counter reset reads: a run
    /// that held `running` continuously for ≥ this resets the
    /// consecutive-failure counter BEFORE the crash charges. PRODUCTION is
    /// exactly [`STABLE_RUN_WINDOW`] (30 s, restart.rs — production-pinned
    /// by unit test); tests scale it through this field the way
    /// [`BackoffSchedule`] scales its base (the constant itself is never
    /// weakened). Set at construction and via
    /// [`Supervisor::override_stable_run_window`] — the open-time seam
    /// `EngineOptions` threads for the integration tests; NOT an operator
    /// config surface (that is deferred with a trigger, per the spec).
    pub(crate) stable_run_window: Duration,
    /// Story 18-4 — the STANDALONE pause-command cap: the wall-clock bound a
    /// `[lifecycle.pause]` command gets when it runs OUTSIDE a drain (the
    /// plain `pause` verb). PRODUCTION is exactly [`PAUSE_COMMAND_CAP`]
    /// (30 s, pinned by unit test); tests scale it through this field the
    /// way `stable_run_window` scales the window (the constant itself is
    /// never weakened). INSIDE a drain the command shares the drain's own
    /// bound instead (the three-tier bound, `drain.rs`), so this cap never
    /// applies there. Set at construction and via
    /// [`Supervisor::override_pause_command_cap`] — the open-time seam
    /// `EngineOptions` threads for the integration tests; NOT an operator
    /// config surface.
    pub(crate) pause_command_cap: Duration,
}

/// AD-18 Step 4b: the supervisor's per-instance state — the held
/// processes and the per-instance streaks and error memories the poll keeps.
/// Grouped so a later step can hand one instance's slice out on its own.
#[derive(Default)]
struct InstanceState {
    running: HashMap<InstanceName, Supervised>,
    /// AI-12: the per-instance CONSECUTIVE `backend.poll` error count, kept
    /// across reaper passes so a PERSISTENT poll failure can trip
    /// [`MAX_CONSECUTIVE_POLL_ERRORS`] and be treated as a crash signal instead
    /// of being swallowed forever as "still-alive". A clean poll (or the
    /// handle's removal) clears the entry; a singleton error streak restarts
    /// from zero.
    poll_error_streaks: HashMap<InstanceName, u32>,
    /// Story 18-3 — the per-instance RESTART-REQUESTED streak: how many
    /// restart-requested relaunches THIS supervisor has scheduled for the
    /// instance since its last fresh start / adoption / clean exit. It
    /// grows the restart-requested plan's backoff DELAY (delay index =
    /// the UNCHARGED counter + this streak + 1) so a restart-requested loop
    /// still backs off to its cap while the persisted counter stays
    /// byte-unchanged (the charging write must never see a bigger number).
    /// IN-MEMORY ONLY — an engine restart forgets it, honestly: the next
    /// relaunch waits the base again (the crash counter, which PERSISTS,
    /// is the operator's durable signal). Cleared at the fresh-start
    /// insert, the adoption insert, a clean exit, an operator stop, a
    /// dropped/terminal record, and EVERY charged crash (`plan_restart`
    /// drops it for all its outcomes — a stable-window reset forgives the
    /// pacing history along with the chain, 18-3 review); mirrors
    /// `poll_error_streaks`' per-instance shape.
    requested_restart_streaks: HashMap<InstanceName, u32>,
    /// Phase 3B (PR 3.5): sliding-window timestamps for `ExitClass::RestartRequested`
    /// recycles so a fast-looping adapter trips the recycle-rate breaker.
    requested_recycle_timestamps:
        HashMap<InstanceName, std::collections::VecDeque<std::time::Instant>>,
    /// AI-12 (loop 1): the LAST poll error's text per handle (truncated at
    /// [`POLL_ERROR_CAUSE_MAX_CHARS`]), so the persistent-poll-failure crash
    /// cause can carry the actual why — not just the bare count. Updated on
    /// every poll error (handle-specific OR environmental), read when a streak
    /// trips, cleared wherever the streak clears.
    poll_last_errors: HashMap<InstanceName, String>,
    /// Liveness (story 18-2, review round 1 P2) — PER-EPISODE bookkeeping for
    /// the phase-4 registry lookup: an instance whose `lookup` ERRORS once
    /// gets its ONE diagnostic ("checks paused until reads recover"); every
    /// further Err for the SAME name stays silent (no per-tick spam while the
    /// store is down); a lookup that returns Ok clears the name (a RECOVERED
    /// read resumes checks — and their diagnostics — silently). "Episode" =
    /// this in-memory supervisor's lifetime (the same lifetime as the
    /// in-memory handle map; a new engine re-arms the diagnostic, which is
    /// correct — a new operator session deserves to hear about a degraded
    /// read again).
    liveness_lookup_err_names: std::collections::HashSet<InstanceName>,
    /// Phase 3A (AD-18 off-lock stop): instances whose `backend.stop` is
    /// currently executing off-lock. Holds the instance's `run_id` (so
    /// concurrent `fleet()` reads do not transiently dip to 0) and a
    /// completion notifier so `Engine::shutdown` can wait for in-flight
    /// operator stops before returning.
    stopping_in_flight: HashMap<InstanceName, StoppingInFlight>,
}

pub(crate) struct StoppingInFlight {
    pub(crate) run_id: Option<RunId>,
    pub(crate) done: std::sync::Arc<tokio::sync::Notify>,
}

/// The lifecycle supervisor: owns running process handles + drives transitions.
///
/// Constructed empty by [`Engine::open`](crate::Engine::open). Holds ONE
/// [`ProcessBackend`](crate::ports::ProcessBackend) (the current OS's), a map of
/// the instances it currently supervises (each with its process handle + metering
/// context, story 3-1), the self-reported [`UsageSource`](crate::ports::UsageSource)
/// ingestion adapter, and the [`BackoffSchedule`] the restart executor uses
/// (production 1s×2 cap 60s; tests inject a scaled one).
///
/// Field drop order matters: `instances` is declared BEFORE `shared` so all
/// live process handles drop and call `LogCapture::signal_stop()` before the
/// backend's `SharedLogTailer` drops and shuts down its worker thread.
pub struct Supervisor {
    /// AD-18 Step 4b: the per-instance state (dropped BEFORE `shared`).
    instances: InstanceState,
    /// AD-18 Step 4: the shared, `&self`-shaped state.
    shared: SupervisorShared,
    /// Story 22-4: the provider-host list (set when Shim launches are on).
    bypass_feed: Option<std::sync::Arc<crate::domain::bypass::BypassFeed>>,
    /// Story 24-3: the instances the latest adoption pass took over.
    adopted_names: Vec<InstanceName>,
    /// Story 24-3: the detached starts the latest adoption pass took over.
    adopted_detached: Vec<InstanceName>,
    /// The instances the latest adoption pass left to another LIVE engine
    /// (it supervises or leases them; this engine holds no handle).
    skipped_live: Vec<InstanceName>,
    /// Story 24-3: the instances whose recorded Shim was gone when the
    /// latest adoption pass looked for it.
    shims_lost: Vec<InstanceName>,
    /// Story 24-3: the stop in progress cleans up after a crashed host.
    crash_cleanup: bool,
    /// The host-provided diagnostic sink (story 10-2), when one is installed.
    /// `None` (every constructor's default) keeps the historical behavior: the
    /// two AD-12 diagnostics go to stderr. Both emission sites run while the
    /// supervisor lock is held (the start / enforcement paths), so the sink's
    /// own `Mutex` is contended only by the rare diagnostics — never a hot
    /// path — and installs/rotations serialize with emissions correctly.
    diagnostics: Option<DiagnosticSink>,
    /// Story 23-1 — the shared Metering Proxy's URL (`http://127.0.0.1:<port>`),
    /// when this engine runs one. An `engine-observed` start injects
    /// `<proxy url>/_hekma/runs/<run id>` as its base URL; with no proxy the
    /// start is refused naming the remediation.
    proxy_url: Option<String>,
    /// Story 17-2 — the Host's `child_env_allowlist` (default `false`): when
    /// `true`, every spawn clears the inherited environment first and applies
    /// ONLY the manifest-declared mappings (via [`SpawnSpec::inherit_env`] —
    /// the supervisor owns the decision, the backends stay dumb executors).
    child_env_allowlist: bool,
    /// Story 22-2 — the engine's custody cache (installed open-time by the
    /// engine, before any start): custodied provider values live only in
    /// memory, here, beside the published snapshot. `None` (a supervisor
    /// built outside the engine) leaves the start path seeding nothing —
    /// the cache's refresher still holds what it re-resolves.
    custody_cache: Option<Arc<crate::domain::custody::CustodyCache>>,
    /// Phase 2B: engine runtime handle (used for interactive ACP permission
    /// timeout tasks).
    runtime_handle: Option<tokio::runtime::Handle>,
    /// Phase 2B: live pending ACP permission approval registry.
    approvals: Arc<crate::acp::ApprovalRegistry>,
    /// Story 17-4 — the engine's log-capture posture (the AD-12 amendment),
    /// set open-time via [`Supervisor::set_serve_options`] from
    /// `EngineOptions::log_capture`. Resolved into each spawn's
    /// [`SpawnSpec::capture_mode`] and the fleet gap-notice sentinel.
    log_capture_mode: LogCaptureMode,
    /// Story 17-4 (TEST seam): overrides the 10MB `agent.log` truncate cap
    /// so the coordinated-truncate path is drivable at toy sizes. Never compiled outside test builds.
    #[cfg(test)]
    agent_log_cap_override: Option<u64>,
    /// Story 17-4 (review finding 14): the per-channel truncate-deferral
    /// latch — a FAILED `set_len(0)` announces ONCE (true) and re-arms only
    /// when a truncate succeeds, so a persistently failing truncate cannot
    /// re-emit the deferral diagnostic on every drain tick (the repo's other
    /// surfaced states latch the same way).
    agent_log_truncate_deferred: bool,
    /// The stderr channel's twin of [`Self::agent_log_truncate_deferred`].
    agent_stderr_truncate_deferred: bool,
    /// Story 21-3 (review round 2): the degraded-policy-cache notice latch
    /// — a tick-time reload failure announces ONCE and re-arms when the
    /// cache reads healthy again (enforcement continues under the last
    /// good set with the action held at pause in the meantime).
    policies_degraded_noted: bool,
    /// Review finding 16: whether [`Supervisor::set_serve_options`] has run
    /// on this supervisor — the OPEN-TIME-ONLY latch. The engine's open path
    /// applies once, on a fresh supervisor, before any lifecycle; any second
    /// application (or one after a start/adoption populated `running`) is a
    /// typed [`ServeOptionsRefused`] refusal, never a silent re-pin.
    serve_options_applied: bool,
    /// AI-12 (loop 2): how many CONSECUTIVE ticks the corroboration guard has
    /// classified as environmental. Every non-environmental tick resets it.
    /// Past [`MAX_CONSECUTIVE_ENVIRONMENTAL_TICKS`] the guard stops granting
    /// blanket immunity (per-handle streak credit resumes), so a persistently
    /// erroring pair cannot keep crash detection defeated forever.
    consecutive_environmental_ticks: u32,
    /// AI-12 (loop 1) — cfg(test) FAULT-INJECTION SEAM at the backend poll
    /// boundary: a pid listed here fails every `backend.poll` with an injected
    /// [`BackendError::Control`], driving `poll_once` down its persistent-
    /// poll-failure path in the lib wiring tests without staging a real
    /// procfs/sysctl outage. Placement NOTE: the seam fronts the BACKEND's
    /// poll (the supervisor only ever sees the port), but its state lives on
    /// the supervisor — the embed-clean audit forbids global cells in the
    /// engine, and per-supervisor state is test-isolated by construction
    /// (each test's faults die with its own supervisor). Never compiled
    /// outside the lib's own test builds.
    #[cfg(test)]
    poll_fault_pids: std::collections::HashSet<u32>,
    /// AI-9 (loop 2) — cfg(test) FAULT-INJECTION SEAM at the backend signal
    /// boundary: an instance name listed here fails every `signal_backend` for
    /// it with an injected [`BackendError::Control`], driving the post-commit
    /// signal-failure branch of `suspend_or_resume` (the transition has already
    /// committed, so the ledger and the live process diverge) in the lib wiring
    /// tests without staging a real kill/pgid outage. Placement NOTE: the seam
    /// fronts the BACKEND's pause/resume (the supervisor only ever sees the
    /// port), but its state lives on the supervisor — same rationale as
    /// `poll_fault_pids` above (the embed-clean audit forbids global cells, and
    /// per-supervisor state is test-isolated by construction). Never compiled
    /// outside the lib's own test builds.
    #[cfg(test)]
    signal_fault_names: std::collections::HashSet<InstanceName>,
    /// Story 19-1 review round 1 — cfg(test) FAULT-INJECTION SEAM at the
    /// enforcement totals reads: an instance name listed here makes EVERY
    /// totals/cost read in [`Supervisor::enforce_budget`] fail with an
    /// injected error, driving the degraded-read diagnostic (surfaced, not
    /// silent) deterministically without staging a real store outage. Same
    /// placement rationale as `compensation_fault_names` above. Never compiled
    /// outside the lib's own test builds.
    #[cfg(test)]
    totals_read_fault_names: std::collections::HashSet<InstanceName>,
    /// cfg(test) FAULT-INJECTION SEAM (review round 1 P2's test driver): an
    /// instance name listed here makes the phase-4 liveness lookup behave
    /// EXACTLY like a store-read failure (the ONE diagnostic + the silent
    /// skip), deterministically, without staging a real store outage. Same
    /// placement rationale as `totals_read_fault_names`. Never compiled
    /// outside the lib's own test builds.
    #[cfg(test)]
    liveness_lookup_fault_names: std::collections::HashSet<InstanceName>,
    /// cfg(test) FAULT-INJECTION SEAM (review round 1 P3's test driver): an
    /// instance name listed here makes [`Self::transition_if_prior`] refuse
    /// with the typed `StateConflict` — the concurrent-transition race — so
    /// the reaper's skip arm (ONE diagnostic, no restart plan) runs
    /// deterministically in-process. Same placement rationale. Never compiled
    /// outside the lib's own test builds.
    #[cfg(test)]
    liveness_commit_fault_names: std::collections::HashSet<InstanceName>,
    /// Story 21-1 — cfg(test) FAULT-INJECTION SEAM at the transition commit:
    /// an instance name listed here makes every transition's writer job fail
    /// with an injected store error before anything commits (the seam the
    /// pre-21-1 tests got by obstructing `instance.log`, which is a
    /// best-effort mirror now). Same placement rationale as
    /// `liveness_commit_fault_names`.
    #[cfg(test)]
    transition_fault_names: std::collections::HashSet<InstanceName>,
    /// Story 21-1 follow-up — cfg(test) FAULT-INJECTION SEAM at the budget
    /// EVALUATION writer job: an instance name listed here fails the
    /// `pipeline::evaluate` commit itself (before any breach is built), so
    /// the surfaced-not-silent Err arm — no breach recorded, the next usage
    /// event evaluates again — runs deterministically without staging a real
    /// store outage. Same placement rationale as `transition_fault_names`.
    /// Never compiled outside the lib's own test builds.
    #[cfg(test)]
    usage_eval_fault_names: std::collections::HashSet<InstanceName>,
    /// The record-side twin of `usage_eval_fault_names`: an armed name fails
    /// the breach-record writer job (`pipeline::record_breach`), driving the
    /// "mandated breach record was NOT written" diagnostic. The seam's only
    /// consumer (`persist_breach_event`) is itself test-only, so this can
    /// never fire in a production build. Never compiled outside the lib's own
    /// test builds.
    #[cfg(test)]
    breach_record_fault_names: std::collections::HashSet<InstanceName>,
    /// Coverage second pass (epic 20-1) — cfg(test) FAULT-INJECTION SEAM at
    /// the backend STOP boundary: a pid entry here makes the LIVENESS-EXPIRY
    /// teardown's force-kill (reaper.rs) and the READINESS-TIMEOUT teardown's
    /// final-leg stop (spawn.rs) behave as the named fault — a failed stop,
    /// or a "successful" stop that did NOT force — driving those surfaced
    /// (AI-18) diagnostic arms deterministically instead of staging a real
    /// unstoppable process. Same placement rationale as `poll_fault_pids`
    /// (the seam fronts the backend; the state lives on the supervisor; never
    /// compiled outside the lib's own test builds).
    #[cfg(test)]
    stop_fault_pids: std::collections::HashMap<u32, StopFault>,
    /// cfg(test) seam (Phase 3A): deterministic delay injected inside
    /// `execute_stop_off_lock` so concurrent off-lock stop/remove/cancel/
    /// parallel-shutdown tests run reliably on Linux, macOS, and Windows.
    #[cfg(test)]
    pub(crate) stop_delay_ms: std::sync::atomic::AtomicU64,
    /// Coverage second pass (epic 20-1) — cfg(test) FAULT-INJECTION SEAM at
    /// the adoption-lease CAS ([`Registry::try_acquire_adoption_lease`]): an
    /// instance named here makes the CAS behave as the fault names — `Lost`
    /// is the expected-race `Ok(false)`, `Persist` is a failed lease
    /// write-back — driving the adopt_orphans skip arms (each a surfaced
    /// AI-18 diagnostic) deterministically; a real concurrent adoption or a
    /// real store outage cannot be staged in-process. Same placement
    /// rationale as `liveness_commit_fault_names`.
    #[cfg(test)]
    adoption_lease_faults: std::collections::HashMap<InstanceName, AdoptionLeaseFault>,
    /// Coverage second pass (epic 20-1) — cfg(test) FAULT-INJECTION SEAM at
    /// the spawn path's PRE-TIMEOUT death re-check (spawn.rs): an instance
    /// named here makes that ONE re-check poll fail with an injected error,
    /// driving the surfaced degraded-recheck arm deterministically. Name-keyed
    /// (unlike `poll_fault_pids`) because the re-check runs DURING `start` —
    /// before any pid exists for the test to arm. Same placement rationale.
    #[cfg(test)]
    spawn_recheck_fault_names: std::collections::HashSet<InstanceName>,
    /// Readiness probes (Epic 18) — restart plans QUEUED by the start path when
    /// the declared probe observes the process EXIT mid-wait. The start path
    /// has already driven the `starting → failed` crash transition, but it
    /// cannot time a backoff (it must return to its caller); so the plan rides
    /// here and the VERY NEXT [`Supervisor::poll_once`] drains it (top of the
    /// pass, before crash polling), letting the engine cadence execute the
    /// restart with its normal backoff timing. Empty on every constructor.
    /// A `Mutex` (not a plain `Vec`) because the queueing happens on the
    /// start path's `&self` — the same interior-mutability reason as
    /// `outbox_next_seq`'s atomic; a poisoned lock is RECOVERED (the guarded
    /// Vec is always valid — queued plans must survive a panicking peer).
    pending_restarts: std::sync::Mutex<Vec<RestartPlan>>,
}

/// The fault a cfg(test) adoption-lease seam entry injects (see the
/// `adoption_lease_faults` field docs). Lib-test builds only.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdoptionLeaseFault {
    /// The CAS reports the lease LOST (`Ok(false)`) — a concurrent adopter
    /// won the record.
    Lost,
    /// The lease write-back FAILS — the store refused the persist.
    Persist,
}

/// The fault a cfg(test) stop seam entry injects (see the `stop_fault_pids`
/// field docs). Lib-test builds only.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopFault {
    /// The stop FAILS with an injected backend error (the force-kill could
    /// not run — the wedge survives).
    Fail,
    /// The stop "succeeds" WITHOUT forcing (a graceful outcome for a process
    /// that just polled alive — the silent-skip signature).
    GracefulNotForced,
}

impl Supervisor {
    /// Story 24-1: launch supervised processes through a Shim from now on
    /// (`None`: directly). Open-time, like the serve options.
    pub(crate) fn set_shim_launcher(&mut self, launcher: Option<proc::ShimLauncher>) {
        self.shared.backend.set_shim(launcher);
    }

    /// Story 22-4: the provider-host list Shim launches start with, and the
    /// list a report is checked against.
    pub(crate) fn set_bypass_feed(
        &mut self,
        feed: Option<std::sync::Arc<crate::domain::bypass::BypassFeed>>,
    ) {
        self.bypass_feed = feed.clone();
        self.shared.backend.set_bypass_feed(feed);
    }

    /// Story 24-3: what the recorded data-path owner was, as seen now —
    /// none recorded, still alive (another engine, or this one), or gone
    /// (crashed, or exited) with its Handoff Mode.
    pub(crate) fn previous_host(&self, registry: &Registry) -> crate::PreviousHost {
        let row = match registry.host_posture() {
            Ok(Some(row)) => row,
            Ok(None) | Err(_) => return crate::PreviousHost::Unknown,
        };
        let owner = crate::ports::ProcessFingerprint::new(row.pid, row.start_time);
        let is_self = self
            .shared
            .backend
            .self_fingerprint()
            .is_some_and(|me| me.matches(&owner));
        if !is_self && self.shared.backend.probe_alive(&owner) == Some(true) {
            return crate::PreviousHost::Live;
        }
        match row.handoff {
            Some(handoff) => crate::PreviousHost::Gone { handoff },
            // It ran the default without choosing: its wish is unknown.
            None => crate::PreviousHost::Unknown,
        }
    }

    /// Story 24-3: record this engine as the data-path owner with `handoff`
    /// (`None`: the default, not chosen).
    pub(crate) fn record_host_posture(&self, registry: &Registry, handoff: Option<bool>) {
        let Some(me) = self.shared.backend.self_fingerprint() else {
            self.emit_diagnostic(
                "this engine's own process could not be identified, so its Handoff Mode is not \
                 recorded; after a crash the next host adopts its agents",
            );
            return;
        };
        let row = crate::store::host_sqlite::HostPostureRow {
            pid: me.pid,
            start_time: me.start_time,
            handoff,
            started_at: crate::time::now_rfc3339(),
        };
        if let Err(err) = registry.record_host_posture(row) {
            self.emit_diagnostic(&format!(
                "this host's Handoff Mode could not be recorded ({err}); after a crash the next \
                 host adopts its agents"
            ));
        }
    }

    /// Story 24-3: the instances the latest adoption pass took over, once.
    pub(crate) fn take_adopted_names(&mut self) -> Vec<InstanceName> {
        std::mem::take(&mut self.adopted_names)
    }

    /// The detached starts the latest adoption pass took over, once. A
    /// detached start survives a crash or kill of its host, so a crash
    /// cleanup never stops it.
    pub(crate) fn take_adopted_detached(&mut self) -> Vec<InstanceName> {
        std::mem::take(&mut self.adopted_detached)
    }

    /// The instances the latest adoption pass left to another live engine
    /// (no handle held here), once.
    pub(crate) fn take_skipped_live(&mut self) -> Vec<InstanceName> {
        std::mem::take(&mut self.skipped_live)
    }

    /// Story 24-3: the instances whose Shim the latest adoption pass found
    /// gone, once.
    pub(crate) fn take_shims_lost(&mut self) -> Vec<InstanceName> {
        std::mem::take(&mut self.shims_lost)
    }

    /// Story 24-3: stop an agent a crashed host left running (its mode was
    /// off): the ordinary stop ladder, with `engine-crash` as its cause.
    pub(crate) fn stop_after_crash(
        &mut self,
        registry: &Registry,
        name: &str,
        window: Option<Duration>,
    ) -> Result<AgentInstance, EngineError> {
        self.crash_cleanup = true;
        let stopped = self.stop_inner(
            registry,
            name,
            window,
            Some(TransitionCause::EngineCrash),
            None,
        );
        self.crash_cleanup = false;
        stopped
    }

    /// Story 24-2 (Handoff Mode): let go of every process held through a
    /// Shim WITHOUT stopping it — the handle is dropped (its connection
    /// closes) and the Shim keeps the process for the next engine, which
    /// reconnects through adoption. Returns the released instances, sorted.
    /// Directly held processes are untouched.
    pub(crate) fn release_shim_held(&mut self, registry: &Registry) -> Vec<InstanceName> {
        let mut names: Vec<InstanceName> = self
            .instances
            .running
            .iter()
            .filter(|(_, supervised)| self.shared.backend.is_shim(&supervised.handle))
            .map(|(name, _)| name.clone())
            .collect();
        names.sort();
        let me = self.shared.backend.self_fingerprint();
        for name in &names {
            self.instances.running.remove(name);
            // The record no longer names this engine as its supervisor, so
            // the next engine adopts at once — even while this one is still
            // alive (an in-place upgrade's successor opens before it exits).
            if let Err(err) = registry.release_spawn_owner(name, me) {
                self.emit_diagnostic(&format!(
                    "{}: released, but its record still names this engine ({err}); an engine \
                     that opens while this one runs (an in-place upgrade's successor) skips \
                     it, and the first engine to open after this one exits adopts it",
                    name.as_str()
                ));
            }
        }
        names
    }

    /// Story 22-4: hand a refreshed provider-host list to every live Shim.
    pub(crate) fn push_bypass_hosts(&mut self, config: &crate::shim::proto::BypassConfig) {
        for supervised in self.instances.running.values_mut() {
            let _ = self
                .shared
                .backend
                .push_bypass_hosts(&mut supervised.handle, config);
        }
    }

    /// Story 22-4: record every Shim's new bypass report on its Run (one
    /// writer job per changed report; nothing to do while none changed).
    pub(crate) fn record_bypass_reports(&mut self, registry: &Registry) {
        let Some(feed) = self.bypass_feed.clone() else {
            return;
        };
        let mut reports = Vec::new();
        for supervised in self.instances.running.values_mut() {
            if let Some(report) = self
                .shared
                .backend
                .take_bypass_report(&mut supervised.handle)
            {
                reports.push((supervised.run_id.clone(), report));
            }
        }
        if reports.is_empty() {
            return;
        }
        let listed = feed.listed();
        for (run_id, report) in reports {
            let listed = listed.clone();
            let id = run_id.clone();
            let result = registry.run_job(move |store| {
                use crate::ports::RunRecords as _;
                let mut changes = crate::domain::runs::ops::RunChanges::default();
                if let Some(record) = store.run_record(&id)? {
                    crate::domain::runs::ops::record_bypass(
                        store,
                        &mut changes,
                        record,
                        &report,
                        &listed,
                        &crate::time::now_rfc3339(),
                    )?;
                }
                Ok(((), changes))
            });
            match result {
                Ok(((), events)) => self.publish_run_events(events),
                Err(err) => self.emit_diagnostic(&format!(
                    "the bypass detection report for Run `{run_id}` could not be recorded \
                     ({err}); the next change is recorded"
                )),
            }
        }
    }

    /// Construct an empty supervisor with the current OS's process backend and
    /// the PRODUCTION backoff schedule (1s base, ×2, 60s cap — spine AD-15).
    /// The engine's production constructor is [`Supervisor::with_runtime`];
    /// this handle-less form remains for the sync unit tests that only
    /// exercise self-reported / lifecycle paths.
    pub fn new() -> Self {
        Self {
            instances: InstanceState::default(),
            shared: SupervisorShared {
                backend: proc::ProcBackend::new(),
                usage_source: SelfReportedUsageSource::new(),
                backoff: BackoffSchedule::production(),
                events: EventBus::new(),
                metrics: tokio::sync::broadcast::channel(crate::domain::EVENT_BUS_CAPACITY).0,
                inbox: Arc::default(),
                stable_run_window: STABLE_RUN_WINDOW,
                pause_command_cap: PAUSE_COMMAND_CAP,
            },
            bypass_feed: None,
            adopted_names: Vec::new(),
            skipped_live: Vec::new(),
            adopted_detached: Vec::new(),
            shims_lost: Vec::new(),
            crash_cleanup: false,
            diagnostics: None,
            proxy_url: None,
            child_env_allowlist: false,
            custody_cache: None,
            runtime_handle: None,
            approvals: Arc::new(crate::acp::ApprovalRegistry::new()),
            serve_options_applied: false,
            log_capture_mode: LogCaptureMode::default(),
            #[cfg(test)]
            agent_log_cap_override: None,
            agent_log_truncate_deferred: false,
            policies_degraded_noted: false,
            agent_stderr_truncate_deferred: false,
            consecutive_environmental_ticks: 0,
            #[cfg(test)]
            poll_fault_pids: std::collections::HashSet::new(),
            #[cfg(test)]
            signal_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            #[cfg(test)]
            totals_read_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            liveness_lookup_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            liveness_commit_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            transition_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            usage_eval_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            breach_record_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            stop_fault_pids: std::collections::HashMap::new(),
            #[cfg(test)]
            stop_delay_ms: std::sync::atomic::AtomicU64::new(0),
            #[cfg(test)]
            adoption_lease_faults: std::collections::HashMap::new(),
            #[cfg(test)]
            spawn_recheck_fault_names: std::collections::HashSet::new(),
            pending_restarts: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Construct an empty supervisor with the PRODUCTION backoff schedule (the
    /// production constructor the engine uses). Since story 23-1 the shared
    /// Metering Proxy — not the supervisor — owns the runtime spawning, so the
    /// historical runtime-handle parameter is accepted and ignored; the
    /// signature stays so embedders and the engine's open path compile
    /// unchanged.
    pub fn with_runtime(runtime: tokio::runtime::Handle) -> Self {
        Self {
            instances: InstanceState::default(),
            shared: SupervisorShared {
                backend: proc::ProcBackend::new(),
                usage_source: SelfReportedUsageSource::new(),
                backoff: BackoffSchedule::production(),
                events: EventBus::new(),
                metrics: tokio::sync::broadcast::channel(crate::domain::EVENT_BUS_CAPACITY).0,
                inbox: Arc::default(),
                stable_run_window: STABLE_RUN_WINDOW,
                pause_command_cap: PAUSE_COMMAND_CAP,
            },
            bypass_feed: None,
            adopted_names: Vec::new(),
            skipped_live: Vec::new(),
            adopted_detached: Vec::new(),
            shims_lost: Vec::new(),
            crash_cleanup: false,
            diagnostics: None,
            proxy_url: None,
            child_env_allowlist: false,
            custody_cache: None,
            runtime_handle: Some(runtime),
            approvals: Arc::new(crate::acp::ApprovalRegistry::new()),
            serve_options_applied: false,
            log_capture_mode: LogCaptureMode::default(),
            #[cfg(test)]
            agent_log_cap_override: None,
            agent_log_truncate_deferred: false,
            policies_degraded_noted: false,
            agent_stderr_truncate_deferred: false,
            consecutive_environmental_ticks: 0,
            #[cfg(test)]
            poll_fault_pids: std::collections::HashSet::new(),
            #[cfg(test)]
            signal_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            #[cfg(test)]
            totals_read_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            liveness_lookup_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            liveness_commit_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            transition_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            usage_eval_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            breach_record_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            stop_fault_pids: std::collections::HashMap::new(),
            #[cfg(test)]
            stop_delay_ms: std::sync::atomic::AtomicU64::new(0),
            #[cfg(test)]
            adoption_lease_faults: std::collections::HashMap::new(),
            #[cfg(test)]
            spawn_recheck_fault_names: std::collections::HashSet::new(),
            pending_restarts: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Construct an empty supervisor with a custom backoff schedule (TEST
    /// injection, so the crash-loop / backoff legs run in milliseconds without
    /// weakening the production constants). Production always uses
    /// [`Supervisor::with_runtime`].
    #[cfg(test)]
    pub(crate) fn with_backoff(backoff: BackoffSchedule) -> Self {
        Self {
            instances: InstanceState::default(),
            shared: SupervisorShared {
                backend: proc::ProcBackend::new(),
                usage_source: SelfReportedUsageSource::new(),
                backoff,
                events: EventBus::new(),
                metrics: tokio::sync::broadcast::channel(crate::domain::EVENT_BUS_CAPACITY).0,
                inbox: Arc::default(),
                stable_run_window: STABLE_RUN_WINDOW,
                pause_command_cap: PAUSE_COMMAND_CAP,
            },
            bypass_feed: None,
            adopted_names: Vec::new(),
            skipped_live: Vec::new(),
            adopted_detached: Vec::new(),
            shims_lost: Vec::new(),
            crash_cleanup: false,
            diagnostics: None,
            proxy_url: None,
            child_env_allowlist: false,
            custody_cache: None,
            runtime_handle: None,
            approvals: Arc::new(crate::acp::ApprovalRegistry::new()),
            serve_options_applied: false,
            log_capture_mode: LogCaptureMode::default(),
            #[cfg(test)]
            agent_log_cap_override: None,
            agent_log_truncate_deferred: false,
            policies_degraded_noted: false,
            agent_stderr_truncate_deferred: false,
            consecutive_environmental_ticks: 0,
            #[cfg(test)]
            poll_fault_pids: std::collections::HashSet::new(),
            #[cfg(test)]
            signal_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            #[cfg(test)]
            totals_read_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            liveness_lookup_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            liveness_commit_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            transition_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            usage_eval_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            breach_record_fault_names: std::collections::HashSet::new(),
            #[cfg(test)]
            stop_fault_pids: std::collections::HashMap::new(),
            #[cfg(test)]
            stop_delay_ms: std::sync::atomic::AtomicU64::new(0),
            #[cfg(test)]
            adoption_lease_faults: std::collections::HashMap::new(),
            #[cfg(test)]
            spawn_recheck_fault_names: std::collections::HashSet::new(),
            pending_restarts: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Access the live interactive ACP permission approval registry (Phase 2B).
    pub(crate) fn approvals(&self) -> Arc<crate::acp::ApprovalRegistry> {
        Arc::clone(&self.approvals)
    }

    /// A clone of this supervisor's event bus (story 7-2) — the engine holds it
    /// so [`Engine::subscribe`](crate::Engine::subscribe) hands out receivers
    /// WITHOUT taking the supervisor lock. `broadcast::Sender::clone` shares
    /// the same channel, so publishes through either clone reach every
    /// receiver.
    pub(crate) fn event_bus(&self) -> EventBus {
        self.shared.events.clone()
    }

    /// A clone of the rich telemetry observation broadcast channel (Phase 4A / PR 4.3).
    pub(crate) fn metrics_bus(
        &self,
    ) -> tokio::sync::broadcast::Sender<crate::domain::MetricObservation> {
        self.shared.metrics.clone()
    }

    /// Publish one rich telemetry observation (best-effort; ignored if no subscribers).
    pub(crate) fn publish_metric(&self, obs: crate::domain::MetricObservation) {
        let _ = self.shared.metrics.send(obs);
    }

    /// Publish one committed event — with its outbox `seq` — onto the bus
    /// (story 7-2; the seq rides since story 21-5).
    ///
    /// Called EXCLUSIVELY from the commit points, immediately AFTER the
    /// durable append/commit succeeded, with the seq that append minted
    /// (the SSE path frames it as the event's `id:`). Every caller runs
    /// while the supervisor lock is held — a CALLER-ENFORCED obligation
    /// (the bus itself does not serialize; see the `domain::bus` module's
    /// ordering invariant) — so publishes are serialized in durable-append
    /// order: the per-instance FIFO guarantee. Publishing cannot fail
    /// supervision: a send with no receivers (or any send error) is
    /// swallowed by the bus.
    pub(crate) fn publish(&self, seq: u64, event: EngineEvent) {
        self.shared.events.publish(seq, event);
    }

    /// Install the engine's custody cache (story 22-2, open-time only,
    /// before any start): a custodied start seeds its resolved value here —
    /// the one in-memory home for provider cleartext outside the spawn
    /// environment's Run Key delivery.
    /// The installed custody cache (cfg(test): the cache-miss tests).
    #[cfg(test)]
    pub(crate) fn custody_cache(&self) -> Option<Arc<crate::domain::custody::CustodyCache>> {
        self.custody_cache.clone()
    }

    pub(crate) fn install_custody_cache(
        &mut self,
        cache: std::sync::Arc<crate::domain::custody::CustodyCache>,
    ) {
        self.custody_cache = Some(cache);
    }

    /// Install (or replace) the host-provided diagnostic sink (story 10-2).
    /// Crate-internal: hosts reach it through
    /// [`Engine::open_with_diagnostics`](crate::Engine::open_with_diagnostics)
    /// / [`Engine::with_diagnostics`](crate::Engine::with_diagnostics) /
    /// [`Blocking::with_diagnostics`](crate::Blocking::with_diagnostics).
    /// Installing replaces any earlier sink (a host rotating a log file
    /// installs the new writer over the old one); the change takes effect for
    /// every later diagnostic. Serialized with emissions by the supervisor
    /// mutex. Installing is ONE-WAY — this replaces, never removes; there is
    /// no uninstall back to the stderr default (see the
    /// [`DiagnosticSink`] docs).
    ///
    /// Rotation flushes the OUTGOING writer before the swap: a buffering
    /// host writer must not silently lose its already-emitted diagnostics
    /// because its bytes never made it out of the host's buffer. The flush
    /// is best-effort (an error or a panic in the outgoing writer's flush is
    /// swallowed, exactly like an emission write — never fails or crashes
    /// the rotation).
    pub(crate) fn install_diagnostics(&mut self, sink: DiagnosticSink) {
        if let Some(previous) = self.diagnostics.take() {
            let mut writer = previous
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = writer.flush();
            }));
        }
        self.diagnostics = Some(sink);
    }

    /// Apply the story-17-2 Host serve options BEFORE any start/adoption run:
    /// `port` (0 = ephemeral) pins every `engine-observed` loopback listener,
    /// `child_env_allowlist` (`true`) makes every spawn clear-then-apply the
    /// manifest-declared environment, and `log_capture_mode` (story 17-4)
    /// pins the engine's capture posture for every later spawn.
    /// `pub(crate)` — the engine threads these from
    /// [`EngineOptions`](crate::EngineOptions) inside `open_with_options`;
    /// there is no post-open mutation seam (a port change mid-flight would
    /// strand already-started listeners, so serve options are open-time only).
    /// The proxy's evaluation inbox (story 23-1).
    pub(crate) fn proxy_inbox(&self) -> Arc<crate::domain::pipeline::EvaluationInbox> {
        Arc::clone(&self.shared.inbox)
    }

    /// A thread-safe diagnostic emitter for the proxy (story 23-1): the
    /// installed sink, else stderr — the same surface as
    /// [`Self::emit_diagnostic`], callable without the supervisor lock.
    pub(crate) fn diagnostic_fn(&self) -> Arc<dyn Fn(String) + Send + Sync> {
        let sink = self.diagnostics.clone();
        Arc::new(move |line: String| write_diagnostic(sink.as_ref(), &line))
    }

    pub(crate) fn set_serve_options(
        &mut self,
        proxy_url: Option<String>,
        child_env_allowlist: bool,
        log_capture_mode: LogCaptureMode,
    ) -> Result<(), ServeOptionsRefused> {
        // Review finding 16: the serve options are OPEN-TIME ONLY, enforced
        // here — a supervisor whose lifecycle has begun (a process already
        // held: a start or an adoption ran) must never have them (re-)
        // applied. A port change mid-flight would strand already-started
        // listeners; an allowlist flip would make sibling children
        // inconsistent; a capture-mode flip would leave mixed-posture raw
        // files on disk. The `running` map is non-empty from the first
        // supervised process onward.
        if !self.instances.running.is_empty() {
            return Err(ServeOptionsRefused::LifecycleBegun {
                held: self.instances.running.len(),
            });
        }
        if self.serve_options_applied {
            return Err(ServeOptionsRefused::AlreadyApplied);
        }
        self.serve_options_applied = true;
        self.proxy_url = proxy_url;
        self.child_env_allowlist = child_env_allowlist;
        self.log_capture_mode = log_capture_mode;
        Ok(())
    }

    /// Override the stable-run window (story 18-3's TEST SCALING SEAM) — the
    /// `pub(crate)` twin of [`BackoffSchedule::with_base_and_cap`]'s
    /// injection: the PRODUCTION window is exactly [`STABLE_RUN_WINDOW`]
    /// (30 s, pinned by unit test) and no production caller ever calls this;
    /// the engine's open path threads [`EngineOptions`]' doc-hidden
    /// override through so the integration tests can drive the reset
    /// semantics in milliseconds. NOT an operator config surface (that is
    /// deferred with a trigger, per the 18-3 spec). Like the serve options,
    /// open-time only: refused once supervision has begun. A ZERO window is
    /// IGNORED (18-3 review): every run is trivially "stable" against it —
    /// the reset would fire on every crash and the counter could never
    /// climb — so a zero lands as today's production window instead of
    /// silently breaking the arithmetic.
    pub(crate) fn override_stable_run_window(&mut self, window: Duration) {
        debug_assert!(
            self.instances.running.is_empty(),
            "the stable-run window is open-time only"
        );
        if window.is_zero() {
            // Surfaced, not silent (AI-18): keep the production window and
            // say why on the diagnostic channel.
            self.emit_diagnostic(
                "ignoring a zero stable-run window override — every run would count as \
                 stable and the consecutive-failure counter could never charge; keeping \
                 the production window",
            );
            return;
        }
        self.shared.stable_run_window = window;
    }

    /// Override the STANDALONE pause-command cap (story 18-4's TEST SCALING
    /// SEAM) — the `pub(crate)` twin of
    /// [`Supervisor::override_stable_run_window`]: the PRODUCTION cap is
    /// exactly [`PAUSE_COMMAND_CAP`] (30 s, pinned by unit test) and no
    /// production caller ever calls this; the engine's open path threads
    /// [`EngineOptions`]' doc-hidden override through so the integration
    /// tests can drive the standalone-cap overrun refusal in milliseconds.
    /// NOT an operator config surface. Like the stable-run window, open-time
    /// only: refused once supervision has begun. A ZERO cap is IGNORED
    /// (surfaced, not silent, AI-18): a zero-duration bound would kill every
    /// pause command before it could start (the bounded runner would time it
    /// out at its first poll), refusing every pause a manifest declares —
    /// so a zero lands as the production cap, with a diagnostic saying why.
    pub(crate) fn override_pause_command_cap(&mut self, cap: Duration) {
        debug_assert!(
            self.instances.running.is_empty(),
            "the pause-command cap is open-time only"
        );
        if cap.is_zero() {
            self.emit_diagnostic(
                "ignoring a zero pause-command cap override — a zero bound would refuse \
                 every declared pause command before it could start; keeping the \
                 production cap",
            );
            return;
        }
        self.shared.pause_command_cap = cap;
    }

    /// The engine's log-capture posture (story 17-4). `Copy` — a snapshot,
    /// read under the supervisor lock like every other field.
    pub(crate) fn log_capture_mode(&self) -> LogCaptureMode {
        self.log_capture_mode
    }

    /// The (test-overridable) `agent.log` truncate cap —
    /// [`crate::ports::LOG_ROTATE_MAX_BYTES`] in production (story 17-4 keeps
    /// the raw redirect bounded at the same 10MB the attributed capture
    /// rotates at); a toy size under `#[cfg(test)]`.
    #[cfg(test)]
    pub(crate) fn agent_log_cap(&self) -> u64 {
        self.agent_log_cap_override
            .unwrap_or(crate::ports::LOG_ROTATE_MAX_BYTES)
    }

    #[cfg(not(test))]
    pub(crate) fn agent_log_cap(&self) -> u64 {
        crate::ports::LOG_ROTATE_MAX_BYTES
    }

    /// Surface what an outbox append evicted (story 17-4's cap, kept by the
    /// state.db outbox since story 21-1): an UN-ACKED eviction means a Host
    /// that has not acked lost replayable events, so it is a diagnostic,
    /// never silent (AI-18). An acked eviction is free and silent.
    pub(crate) fn note_outbox_append(&self, append: &crate::ports::OutboxAppend) {
        if append.dropped_unacked > 0 {
            self.emit_diagnostic(&format!(
                "outbox compaction dropped {} un-acked event(s) to stay under the {}MB cap — \
                 a Host that has not acked the export cursor lost replayable events",
                append.dropped_unacked,
                OUTBOX_MAX_BYTES / (1024 * 1024)
            ));
        }
    }

    /// Surface one note from the engine open (story 21-1: the v12 import's
    /// skipped legacy lines) on the diagnostic surface.
    pub(crate) fn emit_open_note(&self, note: &str) {
        self.emit_diagnostic(note);
    }

    /// Emit ONE engine diagnostic (story 10-2) — the engine's ONLY diagnostic
    /// emission choke point. With a sink installed the line goes to the sink;
    /// with none it goes to STDERR, byte-identical to the pre-sink behavior
    /// (same `[hekma] `-prefixed wording, one line, AD-12's "diagnostics ride
    /// the engine log / stderr, NEVER `kt` stdout").
    ///
    /// The `[hekma] ` marker prefix and the terminating `\n` are added HERE,
    /// in one place, so the sink receives the exact bytes the stderr default
    /// would have emitted — same message text as today, one line per
    /// diagnostic.
    ///
    /// Best-effort by contract: a sink/stderr write failure is swallowed — a
    /// broken or closed host writer must never fail, block, or crash
    /// supervision (no diagnostic is the durable record of anything; the
    /// records live in the logs/ledger). A host writer's write/flush PANIC
    /// is caught with `catch_unwind` and swallowed the same way: an uncaught
    /// panic here would unwind through this supervisor-lock critical section
    /// and POISON the supervisor mutex, turning every later engine call into
    /// a panic. Because the panic never escapes this scope, the sink's own
    /// mutex never poisons either, and the same sink receives the next
    /// diagnostic. (The panic message itself still prints via the process's
    /// panic hook — the host's own bug surfacing on its own stderr is honest;
    /// silencing it would require installing a process-global hook, which
    /// the embed-clean audit forbids.)
    ///
    /// MUST be called while the SUPERVISOR lock is held — and that is
    /// load-bearing beyond the no-re-entry rule below: the `self.diagnostics`
    /// field read here is an ORDINARY, non-atomic read, and
    /// [`Supervisor::install_diagnostics`] swaps that field under the SAME
    /// supervisor mutex. Holding the lock across the read+write is what
    /// makes an install/rotation serialize with an emission (a diagnostic is
    /// never torn across two sinks, never races a rotation mid-write); a
    /// caller that read the field without the supervisor lock would race a
    /// concurrent `with_diagnostics`. Both emission sites are supervisor
    /// paths, so the precondition holds by construction — keep it that way.
    ///
    /// The sink's `Write` impl must not re-enter the engine — a call that
    /// took the supervisor lock would deadlock.
    fn emit_diagnostic(&self, message: &str) {
        write_diagnostic(self.diagnostics.as_ref(), message);
    }

    // ---- ACP transport support (story 14-1, spine AD-19) ----

    /// Drain ONE instance's ACP connection's surfaced notices through
    /// `emit_diagnostic` (the choke point). The reader thread queues
    /// malformed-line, permission-denial, usage-update, unhandled-message,
    /// and stream-end facts WITHOUT ever taking the supervisor lock; the
    /// supervisor's OWN cadence (the crash-reaper tick — this method's
    /// callers) drains them HERE, under the supervisor lock the choke point
    /// requires. Best-effort: an instance with no connection (or a dropped
    /// one) is a no-op.
    pub(super) fn drain_acp_notices_for(&mut self, name: &InstanceName) {
        let Some(notices) = self
            .instances
            .running
            .get(name)
            .and_then(|supervised| supervised.acp.as_ref())
            .map(|connection| connection.drain_notices())
        else {
            return;
        };
        // The reader queues are bounded (overflow is announced INSIDE the
        // drain), so this loop is bounded — the AD-17/AD-18 rule holds.
        for notice in notices {
            let line = format!("{}: {notice}", name.as_str());
            self.emit_diagnostic(&line);
        }
    }

    /// Drain EVERY running instance's ACP notices (the reaper-tick shape,
    /// mirroring `drain_usage_all`/`drain_observed_all`). Called at the top
    /// of [`Supervisor::poll_once`].
    pub(super) fn drain_acp_notices_all(&mut self) {
        let names: Vec<InstanceName> = self.instances.running.keys().cloned().collect();
        for name in names {
            self.drain_acp_notices_for(&name);
        }
    }

    /// The LATEST context-usage figure an instance's live ACP connection has
    /// reported (story 14-3, T1), or `None` when the instance is not running,
    /// is not the `acp` kind, or its agent has not sent a `usage_update` yet
    /// this Run. The Fleet read (`fleet_entry_for`) surfaces it as the
    /// `acp_context_usage` view — CONTEXT-grain by name, never a billing
    /// figure. A short bounded read under the supervisor lock (the caller
    /// already holds it), mirroring `current_run_id`'s shape.
    pub(crate) fn acp_context_usage(
        &self,
        name: &InstanceName,
    ) -> Option<crate::acp::AcpContextUsage> {
        self.instances
            .running
            .get(name)
            .and_then(|supervised| supervised.acp.as_ref())
            .and_then(|connection| connection.context_usage())
    }

    /// Whether ANY sentinel line has been seen for the instance this Run
    /// (story 14-3, T3 — the gap notice's sentinel tier state). `false` when
    /// the instance has no live supervision state (never started this
    /// lifetime, or already torn down): the Fleet read then falls back to the
    /// ledger-derived truth (no committed usage ⇒ none seen).
    pub(crate) fn sentinel_lines_seen(&self, name: &InstanceName) -> bool {
        self.instances
            .running
            .get(name)
            .is_some_and(|supervised| supervised.sentinel_lines_seen)
    }

    /// Write `session/cancel` for an instance's in-flight ACP turn (the
    /// stop path calls this BEFORE the termination ladder — spine AD-19:
    /// cancel, then the normal stop proceeds). Best-effort + surfaced: a
    /// cancellation that could not be WRITTEN (the bounded write timed out
    /// or the pipe broke) emits ONE diagnostic naming why, and the stop
    /// ladder still runs unchanged. When no turn is in flight, this is a
    /// silent no-op (there is nothing to cancel — no diagnostic, no write).
    pub(super) fn cancel_in_flight_acp_turn(&mut self, name: &InstanceName) {
        let Some(connection) = self
            .instances
            .running
            .get(name)
            .and_then(|supervised| supervised.acp.as_ref())
        else {
            return;
        };
        if !connection.turn_in_flight() {
            return;
        }
        match connection.cancel_turn() {
            Ok(()) => {
                // The cancel WAS written — record that fact on a channel the
                // stop ladder cannot preempt. The agent's own receipt (a
                // stderr line, say) lives in the CHILD's process: the SIGTERM
                // the ladder sends moments later can kill it before its
                // reader thread is ever scheduled to write, so child-side
                // evidence of a delivered cancel is inherently racy under
                // load. This engine-attributed line is appended
                // SYNCHRONOUSLY here (send_engine_line's on-return durability
                // contract), BEFORE the ladder starts, so it is the durable
                // record of the delivery.
                if let Some(capture) = self.log_capture_for(name) {
                    capture.send_engine_line(LogLine::new(
                        name.as_str(),
                        LogStream::Engine,
                        "acp: session/cancel delivered for the in-flight turn",
                        now_rfc3339(),
                    ));
                }
            }
            Err(detail) => {
                let note = format!(
                    "{}: the session/cancel for the in-flight ACP turn could not be delivered \
                     ({detail}); the stop ladder proceeds regardless",
                    name.as_str(),
                );
                self.emit_diagnostic(&note);
            }
        }
    }
}

impl Supervisor {
    /// Apply one transition: persist the new state, then append the event to the
    /// per-instance log. Persist-before-log so the durable state leads; a log
    /// append failure surfaces (the escalation record is load-bearing for AC3).
    ///
    /// Story 4-2, Task 4: ALSO best-effort-projects the transition into the
    /// unified attributed-output stream as an `engine`-attributed [`LogLine`]
    /// — a human-readable mirror of the SAME fact `instance.log` (above,
    /// unchanged, machine-authoritative) just recorded. The output-capture
    /// handle is looked up via [`Supervisor::log_capture_for`] (the
    /// instance's CURRENT `self.instances.running` entry, when one exists); fix pass
    /// (review of #80): [`LogCapture::send_engine_line`] catches up any
    /// pending agent-out/agent-err content FIRST, so the engine line lands
    /// after whatever agent output already existed at this moment rather
    /// than racing the background tailer thread's own poll schedule.
    fn transition(
        &self,
        registry: &Registry,
        name: &InstanceName,
        prior: LifecycleState,
        new: LifecycleState,
        cause: TransitionCause,
    ) -> Result<TransitionEvent, EngineError> {
        let log_capture = self.log_capture_for(name);
        self.transition_with_log_capture(
            registry,
            name,
            prior,
            new,
            cause,
            log_capture,
            RunFate::Terminal,
        )
    }

    /// Like [`Supervisor::transition`], but the `engine`-attributed
    /// [`LogCapture`] is supplied EXPLICITLY rather than looked up via
    /// `self.instances.running` — needed at the three call sites (`start_inner`'s
    /// `starting → running`, `stop_inner`'s `stopping → stopped`, and
    /// `poll_once`'s crash `→ failed`) where the just-spawned/about-to-be-
    /// torn-down handle is not (or no longer) present in `self.instances.running` at
    /// the exact moment of the call, even though a live capture pipeline
    /// still exists (captured by the caller a few lines earlier, before the
    /// map mutation that would otherwise hide it).
    ///
    /// `fate` says how a `→ failed` edge leaves the instance's Run (story
    /// 21-2): [`RunFate::Relaunching`] when the caller already planned a
    /// Restart Policy relaunch, else the Run ends. Other edges ignore it.
    #[allow(clippy::too_many_arguments)]
    fn transition_with_log_capture(
        &self,
        registry: &Registry,
        name: &InstanceName,
        prior: LifecycleState,
        new: LifecycleState,
        cause: TransitionCause,
        log_capture: Option<LogCapture>,
        fate: RunFate,
    ) -> Result<TransitionEvent, EngineError> {
        self.transition_fault(name)?;
        let event = TransitionEvent::new(name.as_str(), prior, new, cause, now_rfc3339());
        let committed =
            commit::commit_transition(registry, name, commit::StateWrite::Plain, &event, fate)
                .map_err(registry_to_engine)?;
        self.after_transition_commit(registry, name, &event, &committed.append, log_capture);
        self.after_run_projection(name, committed.run_events, committed.projection_failed);
        self.note_lift_failed(name, committed.lift_failed);
        Ok(event)
    }

    /// Say that a resume could not lift the agent's budget `pause`.
    fn note_lift_failed(&self, name: &InstanceName, failed: Option<String>) {
        if let Some(err) = failed {
            self.emit_diagnostic(&format!(
                "{}: the resume is recorded, but its budget `pause` could not be lifted \
                 ({err}): its calls through the metering proxy stay parked until the ceiling is \
                 raised or cleared, or it is paused and resumed again",
                name.as_str(),
            ));
        }
    }

    /// Publish a transition's Run projection, or surface why it failed (the
    /// transition itself committed — Run bookkeeping never blocks it).
    fn after_run_projection(
        &self,
        name: &InstanceName,
        run_events: Vec<crate::domain::runs::ops::CommittedRunEvent>,
        failed: Option<String>,
    ) {
        if let Some(err) = failed {
            self.emit_diagnostic(&format!(
                "{}: the transition is recorded, but its Run's status could not be updated \
                 ({err}); the Run catches up at the next transition, start or adoption",
                name.as_str(),
            ));
        }
        self.publish_run_events(run_events);
    }

    /// Publish committed Run events on the bus, in commit order (after the
    /// job's own events), noting any outbox eviction they caused.
    pub(crate) fn publish_run_events(
        &self,
        events: Vec<crate::domain::runs::ops::CommittedRunEvent>,
    ) {
        for (event, append) in events {
            self.note_outbox_append(&append);
            self.publish(append.seq, event);
        }
    }

    /// Story 15-6: the `→ starting` transition's TRANSACTIONAL shape — the
    /// state persist and the AUTHORITATIVE memory-backing read happen in ONE
    /// store transaction, conditional on `expected_prior` (the state the start
    /// path read) and `expected_backing` (the backing the start path's
    /// pre-check read). A second CLI Engine on the same state root can no
    /// longer attach/detach the backing — or transition the instance — inside
    /// the window between the start path's reads and the persisted
    /// transition: the transaction refuses typed and ROLLS BACK (no
    /// `starting` row lands, nothing launches against a stale view). Since
    /// story 21-1 the transition's event row and outbox row commit in that
    /// same writer job.
    ///
    /// On success returns the backing snapshot read inside the same
    /// transaction — the authoritative view the launch then reflects (and the
    /// input the delivery notice derives from, so the DC-10 notice survives
    /// the reorder byte-identically).
    fn transition_with_backing_snapshot(
        &self,
        registry: &Registry,
        name: &InstanceName,
        prior: LifecycleState,
        new: LifecycleState,
        cause: TransitionCause,
        expected_backing: Option<crate::ports::MemoryBacking>,
    ) -> Result<Option<crate::ports::MemoryBacking>, EngineError> {
        self.transition_fault(name)?;
        let event = TransitionEvent::new(name.as_str(), prior, new, cause, now_rfc3339());
        let committed = commit::commit_transition(
            registry,
            name,
            commit::StateWrite::SnapshotBacking {
                expected_prior: prior,
                expected_backing,
            },
            &event,
            RunFate::Terminal,
        )
        .map_err(transition_snapshot_to_engine)?;
        // The capture lookup mirrors `transition`'s (the instance has no
        // `self.instances.running` entry yet — the spawn comes after this transition).
        let log_capture = self.log_capture_for(name);
        self.after_transition_commit(registry, name, &event, &committed.append, log_capture);
        self.after_run_projection(name, committed.run_events, committed.projection_failed);
        self.note_lift_failed(name, committed.lift_failed);
        Ok(committed.snapshot)
    }

    /// The CONDITIONAL transition (story 18-2 review round 1, P3): the
    /// state persist is guarded — it commits only when the persisted state
    /// still equals `prior` — and ONLY a committed write records the event
    /// (since story 21-1 the guard, the state write and the event row are one
    /// writer job, so the durable record can never lead a state that did not
    /// happen). The `engine`-attributed [`LogCapture`] is supplied EXPLICITLY
    /// (the same reason as [`Self::transition_with_log_capture`]: the liveness
    /// expiry removes the handle from `self.instances.running` BEFORE committing, so the
    /// lookup form would find nothing).
    ///
    /// The liveness expiry uses this instead of [`Self::transition`] to close
    /// the race the review found: between the phase-4 lookup (which read
    /// `running`) and the failure commit, ANOTHER command (an explicit stop,
    /// a pause, a concurrent engine) may have legitimately moved the state.
    /// A refusal surfaces typed (`Err`) and the CALLER (the reaper) emits its
    /// ONE skip-diagnostic and declines the failure + the restart plan — the
    /// state moved, so someone else is driving this instance's lifecycle.
    #[allow(clippy::too_many_arguments)]
    fn transition_if_prior(
        &self,
        registry: &Registry,
        name: &InstanceName,
        prior: LifecycleState,
        new: LifecycleState,
        cause: TransitionCause,
        log_capture: Option<LogCapture>,
        fate: RunFate,
    ) -> Result<TransitionEvent, EngineError> {
        // cfg(test) fault seam (P3's test driver): the typed refusal the
        // concurrent-transition race produces, injected deterministically.
        #[cfg(test)]
        if self.liveness_commit_fault_names.contains(name) {
            return Err(EngineError::Store(
                crate::ports::StoreError::StateConflict {
                    name: name.as_str().to_string(),
                    expected: prior.as_str().to_string(),
                    found: LifecycleState::Paused.as_str().to_string(),
                },
            ));
        }
        self.transition_fault(name)?;
        let event = TransitionEvent::new(name.as_str(), prior, new, cause, now_rfc3339());
        let committed = commit::commit_transition(
            registry,
            name,
            commit::StateWrite::IfPrior(prior),
            &event,
            fate,
        )
        .map_err(registry_to_engine)?;
        self.after_transition_commit(registry, name, &event, &committed.append, log_capture);
        self.after_run_projection(name, committed.run_events, committed.projection_failed);
        self.note_lift_failed(name, committed.lift_failed);
        Ok(event)
    }

    /// The cfg(test) transition-commit fault (see `transition_fault_names`);
    /// a no-op in every non-test build.
    #[cfg(test)]
    fn transition_fault(&self, name: &InstanceName) -> Result<(), EngineError> {
        if self.transition_fault_names.contains(name) {
            return Err(EngineError::Store(crate::ports::StoreError::Backend(
                "injected transition-commit fault (test seam)".to_string(),
            )));
        }
        Ok(())
    }

    #[cfg(not(test))]
    fn transition_fault(&self, _name: &InstanceName) -> Result<(), EngineError> {
        Ok(())
    }

    /// Everything a transition does AFTER its writer job committed (story
    /// 21-1): the best-effort `instance.log` mirror, the outbox eviction
    /// diagnostic, the bus publish, and the attributed-capture engine line.
    /// The commit already made the event durable and exportable
    /// (`transition_events` + the outbox row), so nothing here can fail the
    /// transition: a failed mirror append is a diagnostic. Bus order is
    /// commit order — every caller holds the supervisor lock (see the
    /// `domain::bus` caller-enforced invariant).
    fn after_transition_commit(
        &self,
        registry: &Registry,
        name: &InstanceName,
        event: &TransitionEvent,
        append: &crate::ports::OutboxAppend,
        log_capture: Option<LogCapture>,
    ) {
        if let Err(detail) = append_event(&registry.instance_log_path(name), event) {
            self.emit_diagnostic(&format!(
                "{}: the transition {} → {} is recorded in state.db, but its instance.log \
                 mirror could not be appended ({detail}); `hekma agent events` and the \
                 export read state.db and are complete",
                name.as_str(),
                event.prior_state.as_str(),
                event.new_state.as_str(),
            ));
        }
        self.note_outbox_append(append);
        self.publish(append.seq, EngineEvent::Transition(event.clone()));
        let text = engine_transition_line_text(event);
        let line = LogLine::new(name.as_str(), LogStream::Engine, text, event.at.clone());
        if let Some(capture) = log_capture {
            capture.send_engine_line(line);
        } else if self.log_capture_mode() != LogCaptureMode::Off {
            // Shim-launched agents run their output tailer inside the Shim
            // process (so the engine's ProcHandle has no in-process LogCapture),
            // yet the attributed log on disk still needs the engine's own
            // lifecycle lines (`starting -> running`, `clean-exit`, etc.).
            let path = registry.attributed_output_log_path(name);
            if path.exists() {
                crate::ports::append_engine_log_line(&path, self.log_capture_mode(), line);
            }
        }
    }

    /// `name`, if any (story 4-2, Task 4) — `None` when the instance has no
    /// `self.instances.running` entry (not started this session, already torn down, or
    /// adopted with no recoverable capture pipeline).
    fn log_capture_for(&self, name: &InstanceName) -> Option<LogCapture> {
        self.instances
            .running
            .get(name)
            .and_then(|s| self.shared.backend.log_capture(&s.handle))
    }

    /// Land a spawn failure in `failed` with the backend diagnostic preserved
    /// (AC2), returning the [`EngineError::LaunchFailed`] to surface.
    fn fail_launch(
        &self,
        registry: &Registry,
        name: &InstanceName,
        err: &BackendError,
    ) -> EngineError {
        self.fail_launch_detail(registry, name, err.to_string())
    }

    /// Land a launch failure in `failed` with `detail` preserved (AC2).
    ///
    /// Records the `starting → failed` transition (cause = launch-error, detail
    /// verbatim) and returns [`EngineError::LaunchFailed`]. If persisting the
    /// failed state itself errors, that store error is surfaced instead (it is
    /// the more fundamental problem).
    fn fail_launch_detail(
        &self,
        registry: &Registry,
        name: &InstanceName,
        detail: String,
    ) -> EngineError {
        self.fail_launch_with_cause(
            registry,
            name,
            TransitionCause::launch_error(detail.clone()),
            detail,
        )
    }

    /// Land a launch failure in `failed` with an EXPLICIT cause + detail.
    ///
    /// The generalization of [`Self::fail_launch_detail`]: the readiness-probe
    /// timeout (Epic 18) fails a launch whose process is ALIVE — the cause is
    /// NOT `launch-error` but [`TransitionCause::ReadinessTimeout`], so the
    /// lifecycle record distinguishes "the launch itself failed" from "the
    /// launch succeeded and the adapter never became ready". Same shape as the
    /// sibling: transition `starting → failed`, return
    /// [`EngineError::LaunchFailed`]; a store error on the transition is
    /// surfaced instead (it is the more fundamental problem).
    fn fail_launch_with_cause(
        &self,
        registry: &Registry,
        name: &InstanceName,
        cause: TransitionCause,
        detail: String,
    ) -> EngineError {
        if let Err(e) = self.transition(
            registry,
            name,
            LifecycleState::Starting,
            LifecycleState::Failed,
            cause,
        ) {
            return e;
        }
        EngineError::LaunchFailed {
            name: name.as_str().to_string(),
            detail,
        }
    }

    /// Queue a restart plan the NEXT reaper pass should execute (Epic 18).
    ///
    /// The start path discovers an exit during its readiness-probe wait but
    /// cannot time the backoff itself (it must return to its caller); it lands
    /// the crash transition inline, queues the plan here, and the next
    /// [`Supervisor::poll_once`] drains it at the TOP of the pass so the engine
    /// cadence times the backoff exactly as it does for reaper-detected
    /// crashes. FIFO (a start enqueues at most one).
    ///
    /// Poison recovery, at its HONEST scope (review round 1): the mutex guard
    /// protects only the push/take itself, so recovery is sound exactly there
    /// — a peer panicking BETWEEN taking the lock and finishing its Vec
    /// mutation leaves the Vec valid (Vec mutation is all-or-nothing at the
    /// panic boundary for push/`mem::take`), and a queued restart survives a
    /// panicking peer rather than vanishing. What recovery does NOT cover: a
    /// plan DRAINED but never executed is gone — if the engine runtime shuts
    /// down after `drain_pending_restarts` and before the pass executes the
    /// plans, they are lost (the start path's own queued-restart diagnostic
    /// names this engine-cadence caveat to the operator). The defensive arms
    /// remain because the guarantee they buy is real; they are not a promise
    /// that queued restarts survive runtime death.
    pub(crate) fn queue_pending_restart(&self, plan: RestartPlan) {
        match self.pending_restarts.lock() {
            Ok(mut queue) => queue.push(plan),
            Err(poisoned) => poisoned.into_inner().push(plan),
        }
    }

    /// Take every queued restart plan (the reaper pass's first act). Same
    /// poison recovery as [`Self::queue_pending_restart`].
    pub(crate) fn drain_pending_restarts(&self) -> Vec<RestartPlan> {
        match self.pending_restarts.lock() {
            Ok(mut queue) => std::mem::take(&mut *queue),
            Err(poisoned) => std::mem::take(&mut poisoned.into_inner()),
        }
    }
}

impl Default for Supervisor {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the INVOCATION-OVERRIDE config layer injecting the engine-computed
/// START-TIME values the adapter's EXISTING config-mapping (2-2) delivers into
/// the agent's native mechanism:
///
/// * `base_url` — the engine-observed loopback listener address
///   `http://127.0.0.1:<port>` at the reserved [`METERING_BASE_URL_KEY`]
///   (`metering.base_url`, story 3-4, AC6);
/// * `memory_dir` — the managed Memory Backing directory path at the reserved
///   [`MEMORY_DIR_KEY`] (`memory.dir`, story 5-1, AD-11 Delivery clause).
///
/// Both keys are documented in [`config`] with the same contract: ENGINE-computed,
/// engine-INJECTED as an invocation override (the strongest layer — AD-9 — so a
/// hand-set lower-layer value can never win), KNOWN so a mapping can target them,
/// OPERATOR-does-NOT-set, and explicitly NOT touching the Adapter Contract surface
/// (no `CONTRACT_VERSION` bump). Because the mapping reads them as ordinary string
/// leaves, NO new contract surface is introduced.
///
/// Returns `None` when neither value applies (the overwhelmingly common start) so
/// the caller keeps using the plain operator config. Pure — builds a TOML table.
///
/// [`METERING_BASE_URL_KEY`]: crate::domain::METERING_BASE_URL_KEY
/// [`MEMORY_DIR_KEY`]: crate::domain::MEMORY_DIR_KEY
#[cfg(test)]
fn invocation_overrides(base_url: Option<&str>, memory_dir: Option<&Path>) -> Option<ConfigLayer> {
    invocation_overrides_with_keys(base_url, memory_dir, &[])
}

/// [`invocation_overrides`] plus the reserved credential leaves (story
/// 22-1): each `(dotted key, marker)` lands as a nested leaf whose VALUE is
/// only the marker (`run-key:<token id>`) — the cleartext travels in the
/// per-launch secrets map, never in a config layer.
fn invocation_overrides_with_keys(
    base_url: Option<&str>,
    memory_dir: Option<&Path>,
    run_keys: &[(&str, String)],
) -> Option<ConfigLayer> {
    if base_url.is_none() && memory_dir.is_none() && run_keys.is_empty() {
        return None;
    }
    let mut table = toml::value::Table::new();
    for (key, marker) in run_keys {
        if let Some((section, leaf)) = key.split_once('.') {
            let entry = table
                .entry(section.to_string())
                .or_insert_with(|| toml::Value::Table(toml::value::Table::new()));
            if let toml::Value::Table(inner) = entry {
                inner.insert(leaf.to_string(), toml::Value::String(marker.clone()));
            }
        }
    }
    if let Some(url) = base_url {
        // A DOTTED key (`metering.base_url`) is a nested table in TOML; build the
        // nested shape so `resolve` flattens it to the dotted leaf the mapping targets.
        let mut metering = toml::value::Table::new();
        metering.insert("base_url".to_string(), toml::Value::String(url.to_string()));
        table.insert("metering".to_string(), toml::Value::Table(metering));
    }
    if let Some(dir) = memory_dir {
        // Same dotted-key construction for `memory.dir`.
        let mut memory = toml::value::Table::new();
        memory.insert(
            "dir".to_string(),
            toml::Value::String(dir.to_string_lossy().into_owned()),
        );
        table.insert("memory".to_string(), toml::Value::Table(memory));
    }
    Some(ConfigLayer::from_table(table))
}

/// The DC-10 delivery-honesty decision (story 5-1): given the attached
/// filesystem backing's managed dir (present only when one is attached) and the
/// resolved config mapping, return the ONE stderr notice to emit when the
/// adapter declares no target for the reserved key. `None` means nothing to say
/// — either no filesystem backing is attached, or the mapping DOES target the
/// key and delivery is genuinely declared. Pure + deterministic (unit-tested);
/// the caller routes it through `emit_diagnostic` (story 10-2: stderr by
/// default, the host's sink when installed).
fn memory_delivery_notice(
    memory_dir: Option<&Path>,
    mapping: &ConfigMapping,
    name: &InstanceName,
) -> Option<String> {
    let dir = memory_dir?;
    if mapping.target(super::config::MEMORY_DIR_KEY).is_some() {
        return None;
    }
    Some(format!(
        "{}: a 'filesystem' Memory Backing is attached (managed directory: {}), but this \
         adapter declares no config mapping for the reserved key 'memory.dir', so the \
         agent will NOT receive the path. Add [config.\"memory.dir\"] env = \"...\" to its \
         manifest to deliver it.",
        name.as_str(),
        dir.display(),
    ))
}

/// The AI-27 shadow diff (story 11-2): the env keys the mapping application
/// OVERWROTE — present in the pre-apply launch env (`before`, snapshotted from
/// `launch.env` ahead of the application, i.e. whatever the persisted
/// registration snapshot carried) whose value in the post-apply env (`after`)
/// has CHANGED. The application only inserts, never removes, so
/// presence-in-both alone proves nothing (every base var survives the apply);
/// a changed VALUE is exactly "the config mapping replaced the pre-apply
/// value". A mapping that re-writes the identical value is not reported — the
/// start is observably unchanged, and the quiet path must stay quiet. Pure +
/// deterministic (sorted by the BTreeMap key iteration — the diagnostic is
/// stable); unit-tested next to the other start-seam decision fns. The caller
/// formats the ONE diagnostic and routes it through `emit_diagnostic`.
/// Precedence is deliberately UNCHANGED (the config value wins — the
/// last-write-wins insert); this helper exists only so the overwrite is named
/// on stderr instead of passing silently.
fn shadowed_env_keys(
    before: &std::collections::BTreeMap<String, String>,
    after: &std::collections::BTreeMap<String, String>,
) -> Vec<String> {
    before
        .iter()
        .filter_map(|(key, base_value)| {
            let new_value = after.get(key)?;
            (new_value != base_value).then(|| key.clone())
        })
        .collect()
}

impl TransitionEvent {
    /// The text of the `engine`-attributed capture line this transition
    /// writes (`engine: running -> paused (breach: cumulative dollars)`), so
    /// a reader of the capture can tell which line a recorded transition
    /// wrote by comparing it with the line's own text and timestamp (the
    /// line's `at` is the transition's `at`), never by parsing the text.
    pub fn engine_line_text(&self) -> String {
        engine_transition_line_text(self)
    }
}

/// A best-effort, HUMAN-READABLE one-line rendering of a [`TransitionEvent`]
/// for the `engine`-attributed capture line (story 4-2, Task 4) — the
/// RECOMMENDED default: mirror every `TransitionEvent` (start/stop/pause/
/// resume/crash/restart/breach-driven), the SAME set `instance.log` already
/// records, so this is a projection of IDENTICAL facts, not a second,
/// divergent notion of "notable". `instance.log` stays the structured,
/// machine-authoritative record; this text is NEVER parsed back — a wording
/// change here is not a wire-format change.
fn engine_transition_line_text(event: &TransitionEvent) -> String {
    format!(
        "engine: {} -> {}{}",
        event.prior_state,
        event.new_state,
        cause_suffix(&event.cause)
    )
}

/// The parenthetical detail suffix for [`engine_transition_line_text`], keyed
/// on the transition's [`TransitionCause`].
fn cause_suffix(cause: &TransitionCause) -> String {
    match cause {
        TransitionCause::Command { command } => format!(" ({command})"),
        TransitionCause::AdapterReady => String::new(),
        TransitionCause::LaunchError { detail } => format!(" (launch error: {detail})"),
        TransitionCause::StopGraceful => String::new(),
        TransitionCause::EngineCrash => " (cleanup after the previous host crashed)".to_string(),
        TransitionCause::AdoptedUnconfirmed { detail } => {
            format!(" (adopted without the readiness answer: {detail})")
        }
        TransitionCause::StopForced { detail } => format!(" (forced: {detail})"),
        TransitionCause::PauseBestEffort { detail } => format!(" (best-effort: {detail})"),
        TransitionCause::ResumeBestEffort { detail } => format!(" (best-effort: {detail})"),
        // Story 15-2 review round 1: the suffix spells the WIRE TAG
        // (`detached-resumed`) verbatim — unlike the free-text neighbors
        // (`launch error`), this edge is new enough to keep greppable against
        // the `cause.kind` a `--json` consumer sees in the same line's JSON.
        TransitionCause::DetachedResumed { detail } => format!(" (detached-resumed: {detail})"),
        TransitionCause::Crashed { detail } => format!(" (crashed: {detail})"),
        TransitionCause::Restarted { count, waited_ms } => {
            format!(" (restart #{count}, waited {waited_ms}ms)")
        }
        TransitionCause::BudgetExceeded {
            scope, dimension, ..
        } => format!(" (breach: {scope} {dimension})"),
        // Readiness timeout (Epic 18): spell the WIRE TAG + the honest wait, same
        // greppability rule as `detached-resumed` above — the probe description
        // itself is in the cause payload / `show` detail; the suffix keeps the line
        // one line.
        TransitionCause::ReadinessTimeout { waited_ms, .. } => {
            format!(" (readiness-timeout: waited {waited_ms}ms)")
        }
        // Unresponsive (Epic 18): spell the WIRE TAG + the check and its
        // failing streak — the transition's whole WHY in one greppable line
        // (same rule as `readiness-timeout` above). The check description is
        // also in the cause payload / `show` detail; the suffix names both
        // numbers so an operator scanning `instance.log` sees the window that
        // was crossed without opening anything. When the cause carries the
        // optional expiry-verdict `detail` (18-2 review round 1 — e.g. the
        // heartbeat file's pre-existing staleness at first observation), it
        // appends after the streak so the verdict rides the same line.
        TransitionCause::Unresponsive {
            check,
            failing_for_ms,
            detail,
        } => match detail {
            Some(detail) => {
                format!(" (unresponsive: {check}, failing for {failing_for_ms}ms — {detail})")
            }
            None => format!(" (unresponsive: {check}, failing for {failing_for_ms}ms)"),
        },
        // Restart-requested (story 18-3): spell the WIRE TAG + the code — same
        // greppability rule as `detached-resumed`/`unresponsive` above. The
        // reaper ALWAYS records the declared-class detail (plus the
        // requested-recycle depth, or the `never`-policy verdict — 18-3
        // review), so it always appends; the bare-code arm renders only for
        // detail-less hand-built events.
        TransitionCause::RestartRequested { code, detail } => match detail {
            Some(detail) => format!(" (restart-requested: exit code {code} — {detail})"),
            None => format!(" (restart-requested: exit code {code})"),
        },
        // Clean exit (story 18-3): the requested-stop shape with the declared
        // code named — the lifecycle log records WHY the instance went
        // `stopped` without claiming an operator stop.
        TransitionCause::CleanExit { code } => format!(" (clean-exit: exit code {code})"),
        // Cooperative pause/resume (story 18-4): spell the WIRE TAG + the
        // rendered command — same greppability rule as `detached-resumed`
        // above. The command is what the engine actually executed, so the
        // lifecycle line names it (the cooperative cause IS the honesty that
        // this was a command-driven posture change, never an OS suspension).
        TransitionCause::PauseCooperative { command } => {
            format!(" (pause-cooperative: {command})")
        }
        TransitionCause::ResumeCooperative { command } => {
            format!(" (resume-cooperative: {command})")
        }
        // Drain stopped (story 18-4): the wire tag + the durable OUTCOME —
        // completed (and how long the wait took) or timed out (and that the
        // stop still happened). One greppable line, same rule as the
        // neighbors above.
        TransitionCause::DrainStopped {
            completed,
            waited_ms,
        } => {
            if *completed {
                format!(" (drain-stopped: completed in {waited_ms}ms)")
            } else {
                format!(" (drain-stopped: timed out after {waited_ms}ms; stopped anyway)")
            }
        }
    }
}

/// Append one transition event as a single JSON line to the instance log.
///
/// One event per line (JSON Lines) so [`read_events_from`] can parse them back
/// and a human can `tail` the file. Append-only (AD-12 seed; rotation/attach are
/// Epic 4).
fn append_event(path: &Path, event: &TransitionEvent) -> Result<(), String> {
    use std::io::Write;
    let line = serde_json::to_string(event).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

/// Parse JSON-Lines [`LogLine`] records from `text`, APPENDING them to `out`
/// in encounter order (story 4-2, AC-G — append order is the sole ordering
/// authority; callers must never re-sort the result). Blank lines are
/// skipped; a malformed line is an error naming it (a corrupt capture is
/// worth surfacing, mirroring [`read_events_from`]'s convention).
fn parse_log_lines(text: &str, out: &mut Vec<LogLine>) -> Result<(), String> {
    for (idx, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let parsed: LogLine = serde_json::from_str(line)
            .map_err(|e| format!("corrupt output-log line {}: {e}", idx + 1))?;
        out.push(parsed);
    }
    Ok(())
}

/// Read back one attributed-output-log FILE (one generation) and append its
/// parsed [`LogLine`]s to `out` — a missing generation (not every generation
/// exists yet) is a silent no-op, mirroring [`read_events_from`]'s "missing
/// file → empty" precedent, so [`Supervisor::read_agent_log`]'s
/// oldest-to-newest loop can unconditionally probe every generation.
fn read_log_lines_from(path: &Path, out: &mut Vec<LogLine>) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    parse_log_lines(&text, out)
}

/// Append one [`BudgetBreachEvent`] as a single JSON line to the per-instance
/// breach log (story 3-2, AD-14). JSON Lines, append-only — the same shape as
/// [`append_event`] so a human can `tail` it and [`read_breach_events_from`] can
/// parse it back. The ALWAYS-recorded breach record (FR-21).
fn append_breach_event(path: &Path, event: &BudgetBreachEvent) -> Result<(), String> {
    use std::io::Write;
    let line = serde_json::to_string(event).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

/// Map a registry lookup/persist error into the lifecycle [`EngineError`].
///
/// Registration and lifecycle share the same NotFound/InvalidName shapes; keep
/// them as the lifecycle variants so `kt` maps them consistently. Exposed
/// `pub(crate)` so the engine facade's status read (story 1-6, AC9) maps registry
/// errors the same way the supervisor does.
pub(crate) fn registry_to_engine(err: super::error::RegistryError) -> EngineError {
    use super::error::RegistryError as R;
    match err {
        R::NotFound { name } => EngineError::NotFound { name },
        R::InvalidName { name, reason } => EngineError::InvalidName { name, reason },
        R::Io { name, path, source } => EngineError::Log {
            name,
            path,
            detail: source.to_string(),
        },
        R::Store(inner) => EngineError::Store(inner),
        // Any other registry error surfaces as an adapter-unresolved detail
        // (e.g. a missing/corrupt snapshot the supervisor needs to launch).
        other => EngineError::AdapterUnresolved {
            name: "<unknown>".to_string(),
            detail: other.to_string(),
        },
    }
}

/// Map the TRANSACTIONAL `→ starting` transition's errors (story 15-6) into
/// the lifecycle [`EngineError`]. The typed mid-start backing mismatch gets
/// its OWN retryable variant (naming both sides, the instance state provably
/// unchanged — the store rolled the transaction back); every other registry
/// error falls back to the shared mapper.
fn transition_snapshot_to_engine(err: super::error::RegistryError) -> EngineError {
    match err {
        super::error::RegistryError::Store(
            crate::ports::StoreError::MemoryBackingChangedUnderStart {
                name,
                precheck,
                snapshot,
            },
        ) => EngineError::MemoryBackingChangedUnderStart {
            name,
            precheck,
            snapshot,
        },
        other => registry_to_engine(other),
    }
}

/// Map a launch-spec resolution failure into the lifecycle [`EngineError`].
fn launch_to_engine(name: &InstanceName, err: LaunchResolveError) -> EngineError {
    EngineError::AdapterUnresolved {
        name: name.as_str().to_string(),
        detail: err.to_string(),
    }
}

/// Map a config-resolution failure (story 2-2) encountered while mapping the
/// resolved unified config into the launch into the lifecycle [`EngineError`]. A
/// malformed config layer / missing instance surfaces as an unresolved-adapter
/// launch failure (the config could not be mapped into the launch), naming the
/// instance + detail; the start rejects BEFORE any state change (mirrors a bad
/// manifest).
fn config_to_engine(name: &InstanceName, err: crate::domain::ConfigError) -> EngineError {
    EngineError::AdapterUnresolved {
        name: name.as_str().to_string(),
        detail: err.to_string(),
    }
}

/// Map a config-mapping APPLICATION failure (story 2-2) — a FILE target that
/// could not be rendered into the Agent Home — into the lifecycle [`EngineError`].
/// Surfaces as an unresolved-adapter launch failure naming the instance + detail;
/// the start rejects before any state change (the file write happens before the
/// `starting` transition), so a bad file target never leaves a spurious state.
fn config_apply_to_engine(name: &InstanceName, err: ConfigApplyError) -> EngineError {
    EngineError::AdapterUnresolved {
        name: name.as_str().to_string(),
        detail: err.to_string(),
    }
}

/// Map an effective-config SNAPSHOT-write failure (story 2-3) into the lifecycle
/// [`EngineError`]. The snapshot write lands BEFORE the `starting` transition, so
/// a failure here rejects the start with no state change. A
/// [`RegistryError::SnapshotWrite`] already carries the instance + snapshot path +
/// detail; map it to the dedicated [`EngineError::Snapshot`] naming the same, so
/// `kt` renders a precise "could not write the effective-config snapshot"
/// diagnostic with a permissions/disk remediation (NFR-1). Any other registry
/// error (not expected from this call) falls back to the shared registry mapper.
fn snapshot_to_engine(err: super::error::RegistryError) -> EngineError {
    match err {
        super::error::RegistryError::SnapshotWrite { name, path, detail } => {
            EngineError::Snapshot { name, path, detail }
        }
        other => registry_to_engine(other),
    }
}

/// Map a SECRET-resolution failure (story 2-4) into the lifecycle [`EngineError`].
/// The resolution runs BEFORE the config mapping + the `starting` transition, so a
/// failure here rejects the start with no state change (mirroring
/// [`snapshot_to_engine`]). The [`SecretError`] message names the `NAME` + the
/// resolvers tried (or the `chmod 600` remediation) but NEVER a resolved value, so
/// mapping it into [`EngineError::Secret`]'s `detail` cannot leak a secret (AC-B).
/// Map a credential mint failure (story 22-1: the OS random source failed)
/// into the typed start refusal.
fn credential_to_engine(
    name: &InstanceName,
    err: crate::domain::credential::CredentialError,
) -> EngineError {
    match err {
        crate::domain::credential::CredentialError::RandomSourceFailed { detail } => {
            EngineError::CredentialUnavailable {
                name: name.as_str().to_string(),
                detail,
            }
        }
    }
}

fn secret_to_engine(name: &InstanceName, err: crate::ports::SecretError) -> EngineError {
    EngineError::Secret {
        name: name.as_str().to_string(),
        detail: err.to_string(),
    }
}

#[cfg(test)]
mod tests;

// Family modules — story 13-3 (ratified Option B): pure impl-block moves.
/// The DRAIN composite (story 18-4): `Supervisor::drain` — pause-command →
/// idle-wait → bounded stop — with its bounded-command runner, idle-freshness
/// probe, and the pure deadline decision.
mod commit;
mod drain;
mod interaction;
mod lifecycle;
pub(crate) use lifecycle::{execute_stop_off_lock, StopPrep, StopWork};
pub(crate) use reaper::PrefetchedLiveness;
pub(crate) mod proc;

pub use drain::DrainOutcome;
mod reaper;
mod runs;
mod spawn;
mod usage;

/// Write one diagnostic line to the installed sink, else stderr: the body of
/// [`Supervisor::emit_diagnostic`], shared with the proxy's lock-free
/// [`Supervisor::diagnostic_fn`] so the engine still reaches stdio in exactly
/// one place. The `[hekma] ` prefix and the terminating newline live here.
fn write_diagnostic(sink: Option<&DiagnosticSink>, message: &str) {
    let mut line = String::with_capacity(message.len() + 10);
    line.push_str("[hekma] ");
    line.push_str(message);
    line.push('\n');
    match sink {
        Some(sink) => {
            let mut writer = sink
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let bytes = line.as_bytes();
            // Swallow BOTH failure modes (io error, panic) and FLUSH:
            // a buffering host writer must not silently lose the line
            // inside its own buffer after a successful `write_all`.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = writer.write_all(bytes);
                let _ = writer.flush();
            }));
        }
        None => {
            let _ = std::io::stderr().write_all(line.as_bytes());
        }
    }
}
