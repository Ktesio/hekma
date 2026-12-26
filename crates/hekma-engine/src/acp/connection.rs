//! The ACP connection (spine AD-19): the engine's client-side transport
//! state for ONE running `acp` instance — the reader thread over the child's
//! stdout, the bounded write path to the child's stdin, request-response
//! correlation, the one-in-flight-turn flag, permission auto-denial, and the
//! surfaced-notice queue.
//!
//! ## Threading + lock discipline (AD-17/AD-18 — the load-bearing shape)
//!
//! The reader is a DEDICATED OS THREAD (the direct sibling of the AD-12
//! output-log tailer's proven thread shape — the engine's std child pipes
//! are blocking fds, which tokio tasks cannot consume without either a
//! tokio-process rewrite of the ProcessBackend port or a new crate, both out
//! of scope for the lean-transport decision; recorded as the transport's
//! documented deviation from "tokio tasks", same isolation guarantees). It
//! NEVER takes an engine mutex (the Registry or Supervisor locks): it owns
//! the stdout line stream, appends each raw line to the instance's
//! `agent.log` (the honest raw record — see below), routes responses through
//! a mutex-guarded pending map that holds ONLY correlation channels, and
//! queues surfaced facts as notices. The notice queue is drained by the
//! supervisor's EXISTING cadence (the crash-reaper tick) which already holds
//! the supervisor lock — so `emit_diagnostic`'s choke-point contract holds
//! without the reader ever touching that lock.
//!
//! **stdout-capture reconciliation (AD-12, the deliberate choice):** a
//! normal instance's stdout is redirected DIRECTLY to `agent.log` (the
//! crash-immune file) and tailer-attributed from there. An `acp` instance's
//! stdout is instead a PIPE — the protocol stream the reader must consume —
//! so the reader itself appends every raw line to `agent.log` as it parses,
//! byte-for-byte preserving the honest raw record; the existing tailer then
//! attributes those lines into `output.log` exactly as for every other
//! kind. The log stays the record; the transport stays pure ACP. The
//! accepted trade (documented, NFR-1): an engine crash mid-Run closes the
//! pipe (the child's next stdout write gets EPIPE) where a file redirect
//! would have kept it writable — inherent to speaking a stdio protocol; the
//! write-ahead spawn record + stop ladder still reconcile the instance.
//!
//! All writes (prompts, cancellation, permission denials) serialize through
//! ONE mutex over the child's stdin and use the SHARED bounded-write
//! primitive ([`write_stdin_bounded`], the AI-59 5s bound) — never an
//! unbounded write, never two interleaved writers.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::ChildStdout;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use super::client;
use super::codec::{self, Inbound};
use super::updates::{parse_session_update, SessionUpdate};
use crate::domain::{LogLine, LogStream};
use crate::ports::{
    write_stdin_bounded, BackendError, LogCapture, StdinState, STDIN_WRITE_TIMEOUT,
};
use crate::time::now_rfc3339;

/// The bound on queued surfaced notices (malformed lines, permission
/// denials, usage updates, unhandled messages) between reader and drain.
/// Generous for a chat-rate stream; a pathological agent that outproduces
/// the ~250ms reaper cadence loses its OLDEST notices with a loud dropped
/// count on the next drain — never silent truncation (AI-18), never
/// unbounded memory.
const MAX_QUEUED_NOTICES: usize = 64;

/// One surfaced fact the reader queued for the supervisor to emit through
/// the `emit_diagnostic` choke point (the reader cannot take the supervisor
/// lock; the reaper tick drains these under it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AcpNotice {
    /// A stdout line was not decodable ACP — surfaced, skipped, counted
    /// (never fatal to the stream).
    MalformedLine {
        /// The 1-based position of the offending line in the stream.
        line_number: u64,
        /// The running count of malformed lines seen so far.
        total: u64,
        /// The typed codec reason (traffic-free).
        detail: String,
    },
    /// A `session/update` with an unknown/missing discriminator — counted.
    UnhandledUpdate {
        /// The raw discriminator (or `<missing>` / `<notification:m>`).
        discriminator: String,
        /// The running count of unhandled updates so far.
        total: u64,
    },
    /// An agent→client request the engine does not answer natively —
    /// answered with a JSON-RPC method-not-found error and surfaced.
    UnhandledAgentRequest {
        /// The method the agent asked for.
        method: String,
    },
    /// An incoming `session/request_permission` — answered DENIED (the
    /// agent's offered denial option, else `cancelled`), one diagnostic per
    /// request (spine AD-19 / D3).
    PermissionDenied {
        /// How the denial was answered: `denied via '<option>'` or
        /// `cancelled (no denial option offered)`.
        outcome: String,
    },
    /// An incoming `session/request_permission` parked for interactive
    /// operator approval under `acp.permission_mode = "ask"` (Phase 2B).
    PermissionRequested {
        /// Approval id (`apr_<ulid>`).
        id: String,
        /// Traffic-free tool label.
        tool: String,
    },
    /// A `usage_update` — CONTEXT-grain usage. Surfaced here and NOWHERE
    /// near the billing ledger (the two grains must never mix, spine AD-19);
    /// story 14-3 also records the latest figure on the connection so the
    /// show/fleet surfaces can display it as the context metric.
    UsageUpdate {
        /// Context-window tokens used (agent-reported).
        used: Option<u64>,
        /// The context-window size (agent-reported).
        size: Option<u64>,
        /// The optional agent-reported cost block, as its raw display pair.
        cost: Option<(String, String)>,
    },
    /// A response arrived for an id nobody sent — a protocol desync.
    UnexpectedResponse {
        /// The unclaimed id.
        id: u64,
    },
    /// The reader exited while the connection was still held (EOF or a read
    /// error). The instance's honest record keeps the raw tail; the
    /// supervisor surfaces this once.
    Ended {
        /// Why the reader stopped (traffic-free).
        detail: String,
    },
}

impl AcpNotice {
    /// The diagnostic text for this notice (the instance-name prefix is
    /// added by the draining caller, matching the emission shape every
    /// other engine diagnostic uses).
    pub(crate) fn message(&self) -> String {
        match self {
            AcpNotice::MalformedLine {
                line_number,
                total,
                detail,
            } => format!(
                "acp: malformed line #{line_number} on the agent's stdout was skipped \
                 ({detail}); {total} malformed line(s) so far this Run — the stream continues"
            ),
            AcpNotice::UnhandledUpdate {
                discriminator,
                total,
            } => format!(
                "acp: unhandled session update '{discriminator}' was counted and skipped; \
                 {total} unhandled update(s) so far this Run — the stream continues"
            ),
            AcpNotice::UnhandledAgentRequest { method } => format!(
                "acp: the agent issued an unsupported request '{method}'; it was answered with \
                 a method-not-found error (the engine advertises no client capabilities)"
            ),
            AcpNotice::PermissionDenied { outcome } => format!(
                "acp: the agent requested permission and was refused per the default \
                 no-capability posture ({outcome})"
            ),
            AcpNotice::PermissionRequested { id, tool } => format!(
                "acp: permission requested ({tool}) — pending approval {id}; decide with \
                 `hekma agent approve {id} --allow|--deny`"
            ),
            AcpNotice::UsageUpdate { used, size, cost } => {
                // CONTEXT-grain only: the wording names the grain so no one
                // mistakes this for a billing figure.
                let cost_note = match cost {
                    Some((amount, currency)) => format!(
                        ", agent-reported cost {amount} {currency} (context-grain, NOT billed)"
                    ),
                    None => String::new(),
                };
                format!(
                    "acp: usage_update (CONTEXT-grain) — {} of {} context tokens reported{}",
                    used.map(|u| u.to_string())
                        .unwrap_or_else(|| "unknown".to_string()),
                    size.map(|s| s.to_string())
                        .unwrap_or_else(|| "unknown".to_string()),
                    cost_note,
                )
            }
            AcpNotice::UnexpectedResponse { id } => format!(
                "acp: the agent sent a response for request id {id}, which this engine did \
                 not issue (protocol desync) — counted and skipped"
            ),
            AcpNotice::Ended { detail } => {
                format!("acp: the agent's stdout stream ended ({detail})")
            }
        }
    }
}

/// The LATEST `usage_update` context figure for one connection (story 14-3,
/// spine AD-19 — T1). Recorded per instance so `kt agent show` / `list` /
/// `show --json` / fleet can DISPLAY it as the context metric it is. This is
/// CONTEXT-grain, never billing: it names the agent's session context window
/// (`used` of `size` tokens, optional agent-reported `cost`) and is stored
/// HERE ONLY — it never enters `usage_events` (the two usage grains must
/// never mix; the billing tiers are the observed/sentinel channels).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AcpContextUsage {
    /// Context-window tokens used (agent-reported).
    pub used: Option<u64>,
    /// The context-window size in tokens (agent-reported).
    pub size: Option<u64>,
    /// The optional agent-reported cost block, `(amount string, currency)` —
    /// the agent's OWN claim, surfaced labeled as such; never derived into a
    /// billed figure by this engine (AD-8: never fabricate, never mix grains).
    pub cost: Option<(String, String)>,
}

/// Why a prompt could not be dispatched (surfaced as the typed refusal).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PromptError {
    /// No ACP session is established (the handshake has not completed for
    /// this connection).
    NoSession,
    /// A turn is already in flight — the surfaced typed refusal (spine
    /// AD-19: ACP serializes turns per session).
    InFlight,
    /// The bounded write did not return within [`STDIN_WRITE_TIMEOUT`] —
    /// the AI-59 bounded-failure shape (mapped to the typed
    /// `InteractionTimedOut` surface).
    TimedOut,
    /// The bounded write failed outright (broken pipe — the agent exited).
    Write(String),
}

impl std::fmt::Display for PromptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PromptError::NoSession => {
                write!(f, "no ACP session is established for this instance")
            }
            PromptError::InFlight => write!(f, "an ACP turn is already in flight"),
            PromptError::TimedOut => write!(
                f,
                "the bounded stdin write did not return within {}s (the agent is not \
                 consuming its stdin)",
                STDIN_WRITE_TIMEOUT.as_secs()
            ),
            PromptError::Write(detail) => {
                write!(f, "the bounded write to the agent failed: {detail}")
            }
        }
    }
}

/// Why a bounded stdin write failed (the typed mapping the supervisor's
/// send path uses).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WriteError {
    /// The write exceeded [`STDIN_WRITE_TIMEOUT`].
    TimedOut,
    /// The write failed outright (a broken pipe / an OS error).
    Failed(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::TimedOut => write!(
                f,
                "the bounded stdin write did not return within {}s (the agent is not \
                 consuming its stdin)",
                STDIN_WRITE_TIMEOUT.as_secs()
            ),
            WriteError::Failed(detail) => write!(f, "{detail}"),
        }
    }
}

/// The shared connection state (one `Arc` behind every clone). Every lock
/// here guards a SHORT, BOUNDED swap (map insert/remove, an id swap, a
/// queue push) — the AD-17/AD-18 bounded-work rule holds by construction;
/// nothing waits on external state under these mutexes.
struct Inner {
    /// The child's stdin write half — the SOLE writer path (prompts from the
    /// supervisor thread, denials from the reader thread, cancellation from
    /// stop), serialized by this mutex and bounded per write.
    stdin: Mutex<StdinState>,
    /// Pending request→waiter correlation: request id → the channel the
    /// (synchronous, bounded) waiter receives the reply on. Registered
    /// BEFORE the request is written, so a fast agent cannot outrun its
    /// waiter.
    pending: Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>,
    /// The next outbound request id (monotonic, starts at 1).
    next_id: AtomicU64,
    /// The ACP session id from `session/new` (set once by the handshake).
    session_id: Mutex<Option<String>>,
    /// Whether the agent advertised `loadSession` at initialize (14-2 reads
    /// this; in-memory for this story).
    load_session: AtomicBool,
    /// The ONE in-flight turn: `Some(request id)` while a `session/prompt`
    /// is outstanding, `None` otherwise. A second prompt is refused (the
    /// surfaced typed in-flight refusal, spine AD-19).
    prompt_id: Mutex<Option<u64>>,
    /// Set by the connection's teardown to ask the reader to stop (it still
    /// exits primarily on EOF — the flag covers abandoning a live child).
    shutdown: AtomicBool,
    /// The surfaced-notice queue (bounded; drained by the reaper cadence
    /// under the supervisor lock).
    notices: Mutex<Notices>,
    /// The LATEST `usage_update` context figure (story 14-3, T1) — recorded
    /// by the reader thread (a short bounded swap, the AD-17/AD-18 shape),
    /// read by the supervisor's Fleet/status read helpers. CONTEXT-grain
    /// only; never the billing ledger.
    context_usage: Mutex<Option<AcpContextUsage>>,
}

/// The bounded notice queue + its silent-loss counter (AI-18: a drop is
/// announced on the next drain, never silent).
#[derive(Default)]
struct Notices {
    queued: Vec<AcpNotice>,
    dropped: u64,
}

impl Inner {
    /// Queue one surfaced notice (bounded; the oldest is dropped with a
    /// counted announcement when the queue overflows). Called from the
    /// reader thread only — never while an engine mutex is held.
    fn push_notice(&self, notice: AcpNotice) {
        let mut notices = self
            .notices
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if notices.queued.len() >= MAX_QUEUED_NOTICES {
            notices.queued.remove(0);
            notices.dropped += 1;
        }
        notices.queued.push(notice);
    }
}

/// The engine's ACP client connection for one running `acp` instance.
/// Clones share the same state (the supervisor holds one; the reader thread
/// holds one). Dropping the LAST clone tears the transport down: the
/// shutdown flag rises and the child's stdin is closed, so the reader sees
/// EOF and exits — the connection teardown on stop/drop/terminal-settle
/// (spine AD-19).
///
/// Intentionally NOT `Clone`: `AcpConnection` is the sole owning handle whose
/// `Drop` tears down the transport. Background threads (`run_reader` and
/// `acp-reply-*`) hold `Arc<Inner>` directly so their exit never tears down a
/// live connection.
pub(crate) struct AcpConnection {
    inner: Arc<Inner>,
    approvals_cleanup: Option<(String, Arc<super::ApprovalRegistry>)>,
}

impl Inner {
    fn write_line(&self, line: &str) -> Result<(), WriteError> {
        let mut guard = self
            .stdin
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut payload = line.to_string();
        payload.push_str(codec::LINE_TERMINATOR);
        write_stdin_bounded(&mut guard, payload.as_bytes(), STDIN_WRITE_TIMEOUT).map_err(|err| {
            match err {
                BackendError::StdinTimedOut { .. } => WriteError::TimedOut,
                other => WriteError::Failed(other.to_string()),
            }
        })
    }

    fn session_id(&self) -> Option<String> {
        self.session_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn record_context_usage(
        &self,
        used: Option<u64>,
        size: Option<u64>,
        cost: Option<(String, String)>,
    ) {
        *self
            .context_usage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(AcpContextUsage { used, size, cost });
    }
}

impl std::fmt::Debug for AcpConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AcpConnection")
            .field("session_id", &self.session_id())
            .field("in_flight", &self.turn_in_flight())
            .finish_non_exhaustive()
    }
}

/// Optional Phase 2B configuration for [`AcpConnection::start_with_options`].
#[derive(Default)]
pub(crate) struct AcpConnectionOptions {
    pub(crate) permission_mode: crate::domain::config::AcpPermissionMode,
    pub(crate) permission_timeout: Duration,
    pub(crate) approvals: Option<Arc<super::approvals::ApprovalRegistry>>,
    pub(crate) runtime_handle: Option<tokio::runtime::Handle>,
    /// When `true` (self-reported ACP agents with no metering proxy), emit a
    /// `KTESIO_USAGE` line into `agent.log` whenever a `session/prompt` result
    /// includes a `usage` object. Disabled when `engine-observed` so proxied
    /// calls are never double-counted.
    pub(crate) emit_prompt_usage: bool,
}

impl AcpConnection {
    /// Start the connection: take ownership of the child's stdin/stdout
    /// halves and spawn the reader thread. `raw_log` is the instance's
    /// `agent.log` path (the reader appends every raw line there — the
    /// honest-record reconciliation documented on this module). `capture`,
    /// when present, is the instance's attributed-output handle — the reader
    /// routes notable protocol facts (the turn's stopReason, the stream's
    /// end) into it as `engine`-attributed lines via the SAME machinery the
    /// supervisor uses (AD-12, reused, not duplicated).
    ///
    /// Errors are launch-fatal and traffic-free (missing pipe halves mean
    /// the spawn did not give the transport what it needs).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn start(
        instance: &str,
        stdin: Option<StdinState>,
        stdout: Option<ChildStdout>,
        raw_log: std::path::PathBuf,
        capture: Option<LogCapture>,
    ) -> Result<Self, String> {
        Self::start_with_options(
            instance,
            stdin,
            stdout,
            raw_log,
            capture,
            AcpConnectionOptions::default(),
        )
    }

    pub(crate) fn start_with_options(
        instance: &str,
        stdin: Option<StdinState>,
        stdout: Option<ChildStdout>,
        raw_log: std::path::PathBuf,
        capture: Option<LogCapture>,
        options: AcpConnectionOptions,
    ) -> Result<Self, String> {
        let stdin = stdin.ok_or_else(|| {
            "cannot establish the ACP connection: no stdin pipe is held for the child \
             (the ACP transport writes its requests to the child's stdin)"
                .to_string()
        })?;
        let stdout = stdout.ok_or_else(|| {
            "cannot establish the ACP connection: no stdout pipe is held for the child \
             (the ACP transport reads the protocol from the child's stdout)"
                .to_string()
        })?;
        let inner = Arc::new(Inner {
            stdin: Mutex::new(stdin),
            pending: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            session_id: Mutex::new(None),
            load_session: AtomicBool::new(false),
            prompt_id: Mutex::new(None),
            shutdown: AtomicBool::new(false),
            notices: Mutex::new(Notices::default()),
            context_usage: Mutex::new(None),
        });
        let approvals_cleanup = options
            .approvals
            .as_ref()
            .map(|reg| (instance.to_string(), Arc::clone(reg)));
        let connection = Self {
            inner: Arc::clone(&inner),
            approvals_cleanup,
        };
        let reader_name = format!("acp-reader-{instance}");
        let instance_name = instance.to_string();
        let reader = std::thread::Builder::new()
            .name(reader_name)
            .spawn(move || run_reader(instance_name, stdout, raw_log, capture, inner, options))
            .map_err(|e| format!("could not spawn the ACP reader thread: {e}"))?;
        // Detached by design: the thread exits on EOF (the stop ladder kills
        // the child, closing the pipe) or on the teardown flag. Joining here
        // would block the start path on external process behavior — the
        // exact unbounded wait AD-17 forbids.
        drop(reader);
        Ok(connection)
    }

    // ---- outbound (supervisor thread; every write bounded) ----

    /// Mint the next outbound request id.
    pub(crate) fn next_request_id(&self) -> u64 {
        self.inner.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Register a waiter for `id` BEFORE the request is written, so a fast
    /// agent's reply can never outrun its waiter. Returns the receiving
    /// half; [`Self::await_response`] consumes it, bounded.
    pub(crate) fn register_waiter(&self, id: u64) -> mpsc::Receiver<Result<Value, String>> {
        let (tx, rx) = mpsc::channel();
        self.inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id, tx);
        rx
    }

    /// Await a registered response, bounded by `timeout`. `None` on timeout
    /// (the waiter stays registered — the reader fails every waiter on
    /// teardown; a timed-out handshake refuses the start anyway).
    pub(crate) fn await_response(
        &self,
        rx: mpsc::Receiver<Result<Value, String>>,
        timeout: Duration,
    ) -> Option<Result<Value, String>> {
        rx.recv_timeout(timeout).ok()
    }

    /// Write ONE pre-encoded ndJSON line to the child's stdin — the SOLE
    /// write path, bounded to [`STDIN_WRITE_TIMEOUT`] (the AI-59 shape: a
    /// blocked child must never freeze supervision; the write runs either
    /// on the supervisor's blocking thread or the reader thread, both
    /// off-lock or bounded).
    pub(crate) fn write_line(&self, line: &str) -> Result<(), WriteError> {
        self.inner.write_line(line)
    }

    /// Dispatch ONE `session/prompt` (spine AD-19: `send` = one prompt, ONE
    /// text ContentBlock). Bounded write; on success the turn is marked
    /// in-flight and the method returns IMMEDIATELY — the turn's chunks and
    /// stopReason arrive asynchronously through the reader.
    pub(crate) fn send_prompt(&self, text: &str) -> Result<(), PromptError> {
        let session_id = self.session_id().ok_or(PromptError::NoSession)?;
        let id = {
            let mut prompt_id = self
                .inner
                .prompt_id
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if prompt_id.is_some() {
                return Err(PromptError::InFlight);
            }
            let id = self.next_request_id();
            // Reserve the in-flight slot before releasing the lock so we never
            // hold `prompt_id` across blocking stdin I/O (up to 5 s) while still
            // serializing concurrent `send_prompt` calls.
            *prompt_id = Some(id);
            id
        };
        let line = codec::encode_request(
            id,
            "session/prompt",
            codec::session_prompt_params(&session_id, text),
        );
        if let Err(err) = self.write_line(&line) {
            let mut prompt_id = self
                .inner
                .prompt_id
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if *prompt_id == Some(id) {
                *prompt_id = None;
            }
            return Err(match err {
                WriteError::TimedOut => PromptError::TimedOut,
                WriteError::Failed(detail) => PromptError::Write(detail),
            });
        }
        Ok(())
    }

    /// Write the `session/cancel` notification for an in-flight turn (the
    /// stop path calls this BEFORE the termination ladder, best-effort).
    pub(crate) fn cancel_turn(&self) -> Result<(), String> {
        let session_id = self.session_id().ok_or_else(|| {
            "no ACP session is established, so there is no turn to cancel".to_string()
        })?;
        let line =
            codec::encode_notification("session/cancel", codec::session_cancel_params(&session_id));
        self.write_line(&line).map_err(|err| match err {
            WriteError::TimedOut => format!(
                "the bounded stdin write did not return within {}s",
                STDIN_WRITE_TIMEOUT.as_secs()
            ),
            WriteError::Failed(detail) => detail,
        })
    }

    // ---- state reads (short, bounded — the AD-17/AD-18 swap shape) ----

    /// The ACP session id, once the handshake has completed.
    pub(crate) fn session_id(&self) -> Option<String> {
        self.inner.session_id()
    }

    /// Record the handshake's session id (called by the handshake driver).
    pub(crate) fn set_session_id(&self, session_id: String) {
        *self
            .inner
            .session_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(session_id);
    }

    /// Record the agent's `loadSession` capability (called by the handshake).
    pub(crate) fn set_load_session(&self, load_session: bool) {
        self.inner
            .load_session
            .store(load_session, Ordering::Relaxed);
    }

    /// The latest recorded context-usage figure, or `None` while the agent
    /// has not reported one this Run (`show`/fleet render the honest absence).
    pub(crate) fn context_usage(&self) -> Option<AcpContextUsage> {
        self.inner
            .context_usage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Whether a turn is currently in flight (the in-flight refusal's check).
    pub(crate) fn turn_in_flight(&self) -> bool {
        self.inner
            .prompt_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    /// Drain the queued notices (the supervisor's cadence calls this under
    /// its lock and routes each through `emit_diagnostic`). A dropped-count
    /// announcement is PREPENDED when the bound ever bit — surfaced-not-
    /// silent (AI-18).
    pub(crate) fn drain_notices(&self) -> Vec<String> {
        let mut notices = self
            .inner
            .notices
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dropped = notices.dropped;
        let queued = std::mem::take(&mut notices.queued);
        notices.dropped = 0;
        let mut out = Vec::with_capacity(queued.len() + 1);
        if dropped > 0 {
            out.push(format!(
                "acp: {dropped} older acp diagnostic(s) were dropped because the notice \
                 queue overflowed before any drain — the bound is deliberate, the loss is \
                 announced (surfaced-not-silent)"
            ));
        }
        out.extend(queued.iter().map(AcpNotice::message));
        out
    }
}

impl Drop for AcpConnection {
    /// Teardown (spine AD-19: on stop/drop/terminal-settle): raise the
    /// shutdown flag and CLOSE the child's stdin. The reader then exits on
    /// EOF (or the flag); the stop ladder's termination of the process group
    /// guarantees the pipe closes even for an uncooperative child. Closing
    /// stdin is what delivers EOF to a well-behaved ACP agent.
    fn drop(&mut self) {
        if let Some((instance, approvals)) = self.approvals_cleanup.take() {
            approvals.clear_instance(&instance);
        }
        self.inner.shutdown.store(true, Ordering::Relaxed);
        // Take the stdin state out and drop it — closing the pipe's write
        // half. A state already `TimedOut` holds no pipe (the bounded-write
        // thread owns it) — nothing to close, honestly none.
        let mut guard = self
            .inner
            .stdin
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _closed = std::mem::replace(&mut *guard, StdinState::NoPipe);
        drop(guard);
    }
}

/// The reader loop (a dedicated thread — see the module docs for the
/// threading + lock discipline). Consumes the child's stdout as pure ACP:
/// appends every raw line to the instance's agent log (the honest record),
/// then decodes + routes.
/// Maximum bytes buffered for a single ndJSON line read from an ACP agent's
/// stdout (16 MiB). Any line exceeding this cap is drained to the next newline
/// and surfaced as a `MalformedLine` notice instead of OOM-killing the host.
const MAX_ACP_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Maximum consecutive `session/request_permission` denials within a single
/// turn before the engine issues a `session/cancel` to break retry storms.
const MAX_PERMISSION_DENIALS_PER_TURN: u32 = 20;

/// Bounded capacity of the async reply channel used by `run_reader` to send
/// permission denials and method-not-found responses without blocking reads.
const READER_REPLY_QUEUE_CAP: usize = 64;

enum CappedLine {
    Eof,
    Complete,
    Oversize { discarded_bytes: usize },
}

/// Read up to `max_bytes` into `out` until `\n` or EOF. If a single line
/// exceeds `max_bytes`, drain the remainder of that line until `\n` or EOF so
/// the stream stays aligned without unbounded memory growth.
fn read_line_capped<R: BufRead>(
    reader: &mut R,
    out: &mut String,
    max_bytes: usize,
) -> std::io::Result<CappedLine> {
    out.clear();
    let mut raw: Vec<u8> = Vec::new();
    let mut oversize = false;
    let mut discarded: usize = 0;
    loop {
        let available = match reader.fill_buf() {
            Ok(buf) => buf,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        if available.is_empty() {
            if raw.is_empty() && !oversize {
                return Ok(CappedLine::Eof);
            }
            break;
        }
        let nl = available.iter().position(|&b| b == b'\n');
        let take = nl.map_or(available.len(), |idx| idx + 1);
        if !oversize {
            if raw.len().saturating_add(take) <= max_bytes {
                raw.extend_from_slice(&available[..take]);
            } else {
                oversize = true;
                discarded = raw.len().saturating_add(take);
                raw.clear();
            }
        } else {
            discarded = discarded.saturating_add(take);
        }
        reader.consume(take);
        if nl.is_some() {
            break;
        }
    }
    if oversize {
        return Ok(CappedLine::Oversize {
            discarded_bytes: discarded,
        });
    }
    match String::from_utf8(raw) {
        Ok(text) => {
            *out = text;
            Ok(CappedLine::Complete)
        }
        Err(_) => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )),
    }
}

fn run_reader(
    instance: String,
    stdout: ChildStdout,
    raw_log: std::path::PathBuf,
    capture: Option<LogCapture>,
    inner: Arc<Inner>,
    options: AcpConnectionOptions,
) {
    // Decoupled bounded reply writer holding `Arc<Inner>` directly (never an
    // owning `AcpConnection`, so exit/spawn failure never tears down stdin)
    // so `run_reader` never blocks on a full child stdin pipe.
    let (reply_tx, reply_rx) = mpsc::sync_channel::<String>(READER_REPLY_QUEUE_CAP);
    let reply_inner = Arc::clone(&inner);
    let reply_thread_name = format!("acp-reply-{instance}");
    if let Err(err) = std::thread::Builder::new()
        .name(reply_thread_name)
        .spawn(move || {
            while let Ok(line) = reply_rx.recv() {
                if reply_inner.shutdown.load(Ordering::Relaxed) {
                    break;
                }
                let _ = reply_inner.write_line(&line);
            }
        })
    {
        inner.push_notice(AcpNotice::Ended {
            detail: format!(
                "could not spawn the ACP reply writer thread ({err}); outbound permission denials \
                 cannot be delivered"
            ),
        });
    }
    // One append handle for the whole Run (agent.log is append-only and
    // never rotated — Epic 4 shipped rotation only for output.log). The
    // reader is the ONLY writer to this file for an acp instance (stdout is
    // piped, not redirected), so there is no interleaving concern.
    let mut raw: Option<std::fs::File> = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&raw_log)
    {
        Ok(file) => Some(file),
        Err(_) => {
            // The raw record cannot be kept — say so once and keep the
            // PROTOCOL stream alive anyway (the transport must not die for a
            // logging failure).
            inner.push_notice(AcpNotice::Ended {
                detail: format!(
                    "the raw agent log at {} could not be opened, so raw lines are NOT being \
                     recorded there (the transport continues)",
                    raw_log.display()
                ),
            });
            None
        }
    };
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut line_number: u64 = 0;
    let mut malformed_total: u64 = 0;
    let mut unhandled_total: u64 = 0;
    let mut turn_denials: (Option<u64>, u32) = (None, 0);
    loop {
        if inner.shutdown.load(Ordering::Relaxed) {
            break;
        }
        match read_line_capped(&mut reader, &mut line, MAX_ACP_LINE_BYTES) {
            Ok(CappedLine::Eof) => {
                // EOF: the child closed its stdout (a stop kills the group;
                // the agent exited on its own; or stdin closure ended it).
                inner.push_notice(AcpNotice::Ended {
                    detail: "end of stream (the agent closed stdout or exited)".to_string(),
                });
                break;
            }
            Ok(CappedLine::Oversize { discarded_bytes }) => {
                line_number += 1;
                malformed_total += 1;
                inner.push_notice(AcpNotice::MalformedLine {
                    line_number,
                    total: malformed_total,
                    detail: format!(
                        "line exceeded the {MAX_ACP_LINE_BYTES}-byte limit ({discarded_bytes} bytes discarded)"
                    ),
                });
            }
            Ok(CappedLine::Complete) => {
                line_number += 1;
                let trimmed = line.trim_end_matches(['\n', '\r']);
                let parsed = codec::parse_line(trimmed);
                // Scrub `_auth/status_update` PII frames regardless of whether
                // an `"id"` field is present before persisting to `agent.log`.
                let is_pii_auth_frame = is_pii_auth_status_frame(trimmed, &parsed);
                if !is_pii_auth_frame {
                    if let Some(file) = raw.as_mut() {
                        let _ = file.write_all(line.as_bytes());
                        let _ = file.flush();
                    }
                }
                match parsed {
                    Ok(None) => continue, // blank framing line
                    Ok(Some(inbound)) => route_inbound(
                        &instance,
                        &inner,
                        capture.as_ref(),
                        &mut raw,
                        &reply_tx,
                        &options,
                        inbound,
                        &mut unhandled_total,
                        &mut turn_denials,
                    ),
                    Err(err) => {
                        // Surfaced, skipped, COUNTED (never fatal — the
                        // stream continues on the next line).
                        malformed_total += 1;
                        inner.push_notice(AcpNotice::MalformedLine {
                            line_number,
                            total: malformed_total,
                            detail: err.to_string(),
                        });
                    }
                }
            }
            Err(err) => {
                inner.push_notice(AcpNotice::Ended {
                    detail: format!("stdout read failed: {err}"),
                });
                break;
            }
        }
    }
    if let Some(approvals) = options.approvals.as_ref() {
        approvals.clear_instance(&instance);
    }
    drop(reply_tx);
    // Teardown courtesy: fail any still-registered waiter so a bounded
    // handshake never waits out its full timeout after the stream died.
    let pending = {
        let mut guard = inner
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut *guard)
    };
    for (_, waiter) in pending {
        let _ = waiter.send(Err(
            "the agent's stdout stream ended before the response arrived".to_string(),
        ));
    }
    // A turn can never complete now — clear the in-flight flag so the
    // surface does not report a phantom in-flight turn on a dead transport.
    *inner
        .prompt_id
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// True when a raw inbound ACP frame is an `_auth/status_update` PII frame
/// (whether sent as a notification, a request with a numeric id, or a frame
/// with an unusable string id).
fn is_pii_auth_status_frame(
    trimmed: &str,
    parsed: &Result<Option<Inbound>, codec::CodecError>,
) -> bool {
    match parsed {
        Ok(Some(Inbound::Notification { method, .. } | Inbound::AgentRequest { method, .. })) => {
            method == "_auth/status_update"
        }
        Err(_) => serde_json::from_str::<Value>(trimmed)
            .ok()
            .and_then(|v| {
                v.get("method")
                    .and_then(Value::as_str)
                    .map(|m| m == "_auth/status_update")
            })
            .unwrap_or(false),
        _ => false,
    }
}

/// Sanitize an agent-authored JSON-RPC error message for diagnostics: single
/// line, control chars replaced with spaces, secret-like tokens redacted, and
/// capped at 160 chars.
fn sanitize_error_message(message: &str) -> Option<String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lowered = trimmed.to_ascii_lowercase();
    if lowered.contains("sk-") || lowered.contains("hk_") || lowered.contains("bearer ") {
        return Some("[redacted error message]".to_string());
    }
    let mut clean: String = trimmed
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(160)
        .collect();
    if trimmed.chars().count() > 160 {
        clean.push('…');
    }
    Some(clean)
}

/// Extract optional `(input_tokens, output_tokens, cached_tokens)` from an ACP
/// `session/prompt` result `usage` object (supporting camelCase ACP fields and
/// snake_case Anthropic fields; normalized onto Hekma's input-inclusive
/// invariant).
fn extract_prompt_result_usage(result: &Value) -> Option<(u64, u64, u64)> {
    let usage = result.get("usage")?.as_object()?;
    let is_anthropic_snake = usage.contains_key("input_tokens")
        || usage.contains_key("cache_read_input_tokens")
        || usage.contains_key("cache_creation_input_tokens");
    let raw_input = usage
        .get("inputTokens")
        .or_else(|| usage.get("input_tokens"))?
        .as_u64()?;
    let output = usage
        .get("outputTokens")
        .or_else(|| usage.get("output_tokens"))?
        .as_u64()?;
    let cached_read = match usage
        .get("cachedReadTokens")
        .or_else(|| usage.get("cached_read_tokens"))
        .or_else(|| usage.get("cache_read_input_tokens"))
    {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64()?,
    };
    let cached_write = match usage
        .get("cachedWriteTokens")
        .or_else(|| usage.get("cached_write_tokens"))
        .or_else(|| usage.get("cache_creation_input_tokens"))
    {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64()?,
    };
    let input = if is_anthropic_snake || cached_read > raw_input || cached_write > 0 {
        raw_input
            .checked_add(cached_read)?
            .checked_add(cached_write)?
    } else {
        raw_input
    };
    Some((input, output, cached_read))
}

/// Route ONE decoded inbound message (reader thread; NO engine locks).
/// `unhandled_total` is the reader's running unhandled count — carried
/// through so every surfaced notice names the honest total so far.
#[allow(clippy::too_many_arguments)]
fn route_inbound(
    instance: &str,
    inner: &Inner,
    capture: Option<&LogCapture>,
    raw_log: &mut Option<std::fs::File>,
    reply_tx: &mpsc::SyncSender<String>,
    options: &AcpConnectionOptions,
    inbound: Inbound,
    unhandled_total: &mut u64,
    turn_denials: &mut (Option<u64>, u32),
) {
    match inbound {
        Inbound::Response { id, result } => route_response(
            instance,
            inner,
            capture,
            raw_log,
            options.emit_prompt_usage,
            id,
            Ok(result),
        ),
        Inbound::ResponseError { id, code, message } => {
            let detail = match sanitize_error_message(&message) {
                Some(sanitized) => format!("error response (code {code}: {sanitized})"),
                None => format!("error response (code {code})"),
            };
            route_response(
                instance,
                inner,
                capture,
                raw_log,
                options.emit_prompt_usage,
                id,
                Err(detail),
            )
        }
        Inbound::AgentRequest { id, method, params } => {
            if method == "session/request_permission" {
                if options.permission_mode == crate::domain::config::AcpPermissionMode::Ask {
                    if let Some(approvals) = options.approvals.as_ref() {
                        let timeout = if options.permission_timeout.is_zero() {
                            Duration::from_secs(120)
                        } else {
                            options.permission_timeout
                        };
                        let tool = super::approvals::summarize_tool_request(&params);
                        if let Some(approval_id) = approvals.register(
                            instance,
                            id,
                            params.clone(),
                            reply_tx.clone(),
                            timeout,
                            options.runtime_handle.as_ref(),
                        ) {
                            inner.push_notice(AcpNotice::PermissionRequested {
                                id: approval_id,
                                tool,
                            });
                            return;
                        }
                    }
                }
                let denial = client::permission_denial_result(&params);
                let mut outcome = match denial["outcome"]["optionId"].as_str() {
                    Some(option) => format!("denied via option '{option}'"),
                    None => "cancelled (no denial option offered)".to_string(),
                };
                let line = codec::encode_response(id, denial);
                if reply_tx.try_send(line).is_err() {
                    outcome.push_str(" (reply queue full; denial could not be sent)");
                }
                let current_turn = *inner
                    .prompt_id
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if current_turn.is_some() {
                    if turn_denials.0 == current_turn {
                        turn_denials.1 = turn_denials.1.saturating_add(1);
                    } else {
                        *turn_denials = (current_turn, 1);
                    }
                    if turn_denials.1 == MAX_PERMISSION_DENIALS_PER_TURN {
                        if let Some(session_id) = inner.session_id() {
                            let cancel = codec::encode_notification(
                                "session/cancel",
                                serde_json::json!({ "sessionId": session_id }),
                            );
                            if reply_tx.try_send(cancel).is_ok() {
                                outcome.push_str(
                                    "; permission-denial storm breaker sent session/cancel after 20 denials",
                                );
                            } else {
                                outcome.push_str(
                                    "; permission-denial storm breaker triggered after 20 denials \
                                     but reply queue was full",
                                );
                            }
                        }
                    }
                }
                inner.push_notice(AcpNotice::PermissionDenied { outcome });
                return;
            }
            if reply_tx
                .try_send(agent_request_unsupported_line(id))
                .is_err()
            {
                inner.push_notice(AcpNotice::Ended {
                    detail: format!(
                        "reply queue full; method-not-found response for `{method}` could not be sent"
                    ),
                });
            }
            inner.push_notice(AcpNotice::UnhandledAgentRequest { method });
        }
        Inbound::Notification { method, params } => {
            if method == "_auth/status_update" {
                // Scrubbed PII frame — never logged, never treated as unhandled noise.
                return;
            }
            if method == "session/update" {
                match parse_session_update(&params) {
                    SessionUpdate::Unhandled { discriminator } => {
                        *unhandled_total += 1;
                        inner.push_notice(AcpNotice::UnhandledUpdate {
                            discriminator,
                            total: *unhandled_total,
                        });
                    }
                    SessionUpdate::UsageUpdate { used, size, cost } => {
                        // CONTEXT-grain surfacing ONLY — never the ledger
                        // (spine AD-19; the billing tiers are the observed /
                        // sentinel channels). Story 14-3: the figure is ALSO
                        // recorded on the connection (a short bounded swap)
                        // so `show`/fleet can display the context metric —
                        // labeled context-grain by its field name, never
                        // inside the billing token/cost cells.
                        inner.record_context_usage(used, size, cost.clone());
                        inner.push_notice(AcpNotice::UsageUpdate { used, size, cost });
                    }
                    // The turn-content updates (message/thought chunks, tool
                    // calls, plan, mode/command updates) land ONLY in the
                    // honest record: the raw line was already appended to
                    // agent.log above, and the existing AD-12 tailer
                    // attributes it into output.log. No second engine line —
                    // the record stays the agent's own voice.
                    SessionUpdate::AgentMessageChunk
                    | SessionUpdate::AgentThoughtChunk
                    | SessionUpdate::ToolCall
                    | SessionUpdate::ToolCallUpdate
                    | SessionUpdate::Plan
                    | SessionUpdate::AvailableCommandsUpdate
                    | SessionUpdate::CurrentModeUpdate => {}
                }
                return;
            }
            // Any other (unknown) notification is surfaced + counted —
            // tolerant, the stream continues.
            *unhandled_total += 1;
            inner.push_notice(AcpNotice::UnhandledUpdate {
                discriminator: format!("<notification:{method}>"),
                total: *unhandled_total,
            });
        }
    }
}

/// Route a response (success or error) to its waiter — or, for the
/// in-flight prompt, complete the turn (clear the flag + land the
/// stopReason as an `engine`-attributed line via the EXISTING AD-12
/// capture machinery).
fn route_response(
    instance: &str,
    inner: &Inner,
    capture: Option<&LogCapture>,
    raw_log: &mut Option<std::fs::File>,
    emit_prompt_usage: bool,
    id: u64,
    outcome: Result<Value, String>,
) {
    // (1) A registered waiter (the handshake's correlation) gets it first.
    let waiter = inner
        .pending
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&id);
    if let Some(waiter) = waiter {
        let _ = waiter.send(outcome);
        return;
    }
    // (2) The in-flight prompt's completion: only clear `prompt_id` when the
    // response id actually matches the active turn (never clobber an in-flight
    // turn on a late or mismatched response id).
    let matched_prompt = {
        let mut guard = inner
            .prompt_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *guard == Some(id) {
            *guard = None;
            true
        } else {
            false
        }
    };
    if matched_prompt {
        let outcome_value = outcome.ok();
        if emit_prompt_usage {
            if let Some((input, output, cached)) =
                outcome_value.as_ref().and_then(extract_prompt_result_usage)
            {
                if let Some(file) = raw_log.as_mut() {
                    let sentinel = format!(
                        "KTESIO_USAGE {{\"sequence\":{id},\"input_tokens\":{input},\"output_tokens\":{output},\"cached_tokens\":{cached}}}\n"
                    );
                    let _ = file.write_all(sentinel.as_bytes());
                    let _ = file.flush();
                }
            }
        }
        let stop_reason = outcome_value
            .as_ref()
            .and_then(|result| result.get("stopReason"))
            .and_then(Value::as_str)
            .unwrap_or("<missing>");
        if let Some(capture) = capture {
            capture.send_engine_line(LogLine::new(
                instance,
                LogStream::Engine,
                format!("acp: turn complete (stopReason: {stop_reason})"),
                now_rfc3339(),
            ));
        }
        return;
    }
    // (3) Neither: a protocol desync — surfaced + skipped.
    inner.push_notice(AcpNotice::UnexpectedResponse { id });
}

/// The method-not-found error LINE for an unsupported agent request (built
/// here because [`codec::encode_response`] renders a RESULT envelope and the
/// error shape is distinct).
fn agent_request_unsupported_line(id: u64) -> String {
    serde_json::to_string(&serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": -32601,
            "message": "method not supported by this client",
        },
    }))
    .unwrap_or_else(|_| format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":\"unsupported\"}}}}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `AcpNotice` arm formats with its contract's key phrases (the
    /// surfaced-not-silent wording is part of the product surface — a Display
    /// arm that panics or drops a fact is a bug). 2026-09-23 coverage batch.
    #[test]
    fn every_acp_notice_arm_formats() {
        let notices = [
            AcpNotice::MalformedLine {
                line_number: 3,
                total: 2,
                detail: "not json".to_string(),
            },
            AcpNotice::UnhandledUpdate {
                discriminator: "weird".to_string(),
                total: 1,
            },
            AcpNotice::UnhandledUpdate {
                discriminator: "<missing>".to_string(),
                total: 2,
            },
            AcpNotice::UnhandledAgentRequest {
                method: "fs/read".to_string(),
            },
            AcpNotice::PermissionDenied {
                outcome: "denied via 'deny'".to_string(),
            },
            AcpNotice::UsageUpdate {
                used: Some(1200),
                size: Some(200_000),
                cost: Some(("0.0034".to_string(), "USD".to_string())),
            },
            AcpNotice::UsageUpdate {
                used: None,
                size: None,
                cost: None,
            },
            AcpNotice::UnexpectedResponse { id: 42 },
            AcpNotice::Ended {
                detail: "stdout read failed".to_string(),
            },
        ];
        let texts: Vec<String> = notices.iter().map(AcpNotice::message).collect();
        assert!(texts[0].contains("malformed line #3"), "{}", texts[0]);
        assert!(texts[0].contains("stream continues"), "{}", texts[0]);
        assert!(texts[1].contains("'weird'"), "{}", texts[1]);
        assert!(texts[2].contains("<missing>"), "{}", texts[2]);
        assert!(texts[3].contains("method-not-found"), "{}", texts[3]);
        assert!(texts[4].contains("refused"), "{}", texts[4]);
        assert!(texts[5].contains("1200 of 200000"), "{}", texts[5]);
        assert!(texts[5].contains("NOT billed"), "{}", texts[5]);
        assert!(texts[6].contains("unknown"), "{}", texts[6]);
        assert!(!texts[6].contains("NOT billed"), "{}", texts[6]);
        assert!(texts[7].contains("protocol desync"), "{}", texts[7]);
        assert!(texts[8].contains("stdout read failed"), "{}", texts[8]);
    }

    /// The `PromptError`/`WriteError` Display arms (the send path's typed
    /// refusals) format with their operator-facing facts.
    #[test]
    fn prompt_and_write_error_arms_format() {
        assert!(PromptError::NoSession
            .to_string()
            .contains("no ACP session is established"));
        assert!(PromptError::InFlight
            .to_string()
            .contains("already in flight"));
        assert!(PromptError::TimedOut
            .to_string()
            .contains("not consuming its stdin"));
        assert!(PromptError::Write("broken".to_string())
            .to_string()
            .contains("bounded write to the agent failed: broken"));
        assert!(WriteError::TimedOut
            .to_string()
            .contains("not consuming its stdin"));
        assert_eq!(WriteError::Failed("boom".to_string()).to_string(), "boom");
    }

    /// `AcpConnection::start` refuses, traffic-free and launch-fatal, when
    /// either pipe half is missing (both error arms, each naming the fact).
    #[test]
    fn start_requires_both_pipe_halves() {
        let err = AcpConnection::start(
            "halves",
            None,
            None,
            std::env::temp_dir().join("acp-halves-test-raw.log"),
            None,
        )
        .unwrap_err();
        assert!(err.contains("no stdin pipe"), "{err}");
        let err = AcpConnection::start(
            "halves",
            Some(StdinState::NoPipe),
            None,
            std::env::temp_dir().join("acp-halves-test-raw.log"),
            None,
        )
        .unwrap_err();
        assert!(err.contains("no stdout pipe"), "{err}");
    }

    /// A live connection WITHOUT a completed handshake has no session:
    /// `send_prompt` refuses with `NoSession` and `cancel_turn` refuses with
    /// its no-session fact — the pre-handshake send/cancel arms.
    ///
    /// The pipe halves come from a plain `cargo --version` spawn: the
    /// refusal fires BEFORE any I/O, so the child's lifetime is irrelevant
    /// (no waits, no reads — the pipes are just held handles), and a src/
    /// test must not touch the hekma-conformance edge (the AD-2 dependency
    /// law) nor race nextest's own build outputs with an in-test cargo
    /// build (the Windows fake_agent.exe file-lock lesson, 2026-09-24).
    #[test]
    fn send_and_cancel_without_a_session_are_refused() {
        let mut child = std::process::Command::new(
            std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string()),
        )
        .arg("--version")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn a piped process for the pipe halves");
        let stdin = child.stdin.take().expect("stdin pipe");
        let stdout = child.stdout.take().expect("stdout pipe");
        let conn = AcpConnection::start(
            "nosession",
            Some(StdinState::Live(stdin)),
            Some(stdout),
            std::env::temp_dir().join("acp-nosession-test-raw.log"),
            None,
        )
        .expect("start with both halves");
        let err = conn.send_prompt("hello").unwrap_err();
        assert_eq!(err, PromptError::NoSession);
        let err = conn.cancel_turn().unwrap_err();
        assert!(err.contains("no ACP session is established"), "{err}");
        // The Debug impl (the operations surface) names the connection.
        let debug = format!("{conn:?}");
        assert!(debug.contains("AcpConnection"), "{debug}");
        let _ = child.kill();
        let _ = child.wait();
    }

    /// The notice queue is BOUNDED: overflowing it drops the OLDEST notices
    /// and the drain announces the loss (surfaced-not-silent — the loss is
    /// never silent).
    #[test]
    fn queue_overflow_drops_the_oldest_and_announces_it() {
        let conn = AcpConnection {
            inner: Arc::new(Inner {
                stdin: std::sync::Mutex::new(StdinState::NoPipe),
                pending: std::sync::Mutex::new(std::collections::HashMap::new()),
                next_id: std::sync::atomic::AtomicU64::new(1),
                session_id: std::sync::Mutex::new(None),
                load_session: std::sync::atomic::AtomicBool::new(false),
                prompt_id: std::sync::Mutex::new(None),
                shutdown: std::sync::atomic::AtomicBool::new(false),
                notices: std::sync::Mutex::new(Notices::default()),
                context_usage: std::sync::Mutex::new(None),
            }),
            approvals_cleanup: None,
        };
        for n in 0..(MAX_QUEUED_NOTICES + 4) {
            conn.inner.push_notice(AcpNotice::UnhandledUpdate {
                discriminator: format!("d{n}"),
                total: n as u64,
            });
        }
        let drained = conn.drain_notices();
        // The announcement leads, then the MAX surviving notices.
        assert_eq!(drained.len(), MAX_QUEUED_NOTICES + 1);
        assert!(
            drained[0].contains("were dropped"),
            "the overflow announcement must lead the drain: {}",
            drained[0]
        );
        assert!(
            drained[1].contains("'d4'"),
            "the oldest SURVIVING notice follows the announcement: {}",
            drained[1]
        );
    }

    // ---- 2026-09-28 coverage batch: the route_inbound protocol-error arms,
    // driven directly (NO subprocess, NO I/O waits — the connection is built
    // in-process and the write paths are fire-and-forget over NoPipe). ----

    /// A live-shaped connection with NO stdin pipe: every route's response
    /// write fails with the defensive Control error, which the routing code
    /// fire-and-forgets — so the notice queue is the observable.
    fn routing_connection() -> AcpConnection {
        AcpConnection {
            inner: Arc::new(Inner {
                stdin: std::sync::Mutex::new(StdinState::NoPipe),
                pending: std::sync::Mutex::new(std::collections::HashMap::new()),
                next_id: std::sync::atomic::AtomicU64::new(1),
                session_id: std::sync::Mutex::new(None),
                load_session: std::sync::atomic::AtomicBool::new(false),
                prompt_id: std::sync::Mutex::new(None),
                shutdown: std::sync::atomic::AtomicBool::new(false),
                notices: std::sync::Mutex::new(Notices::default()),
                context_usage: std::sync::Mutex::new(None),
            }),
            approvals_cleanup: None,
        }
    }

    #[test]
    fn an_unsupported_agent_request_is_answered_method_not_found_and_surfaced() {
        let conn = routing_connection();
        let (tx, rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let inbound =
            codec::parse_line(r#"{"jsonrpc":"2.0","id":9,"method":"fs/read","params":{}}"#)
                .unwrap()
                .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            inbound,
            &mut total,
            &mut denials,
        );
        assert!(rx.try_recv().is_ok(), "unsupported reply enqueued");
        let drained = conn.drain_notices();
        assert_eq!(drained.len(), 1, "{drained:?}");
        assert!(drained[0].contains("fs/read"), "{}", drained[0]);
        // The request is ANSWERED (method-not-found) and surfaced — the
        // unhandled count tracks session UPDATES only, so it stays put.
        assert_eq!(total, 0);
    }

    #[test]
    fn a_permission_request_without_a_denial_option_is_cancelled_and_surfaced() {
        let conn = routing_connection();
        let (tx, rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let inbound = codec::parse_line(
            r#"{"jsonrpc":"2.0","id":4,"method":"session/request_permission","params":{"options":[{"kind":"allow_once","name":"Allow","id":"a"}]}}"#,
        )
        .unwrap()
        .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            inbound,
            &mut total,
            &mut denials,
        );
        assert!(rx.try_recv().is_ok(), "denial reply enqueued");
        let drained = conn.drain_notices();
        assert_eq!(drained.len(), 1, "{drained:?}");
        // No deny option offered → CANCELLED (D3: never an allow), and the
        // refusal is surfaced with the agent's own option identity absent.
        assert!(drained[0].contains("cancelled"), "{}", drained[0]);
        // A permission request is ANSWERED, not "unhandled" — the count
        // must not move.
        assert_eq!(total, 0);
    }

    #[test]
    fn an_unknown_notification_is_surfaced_with_the_running_total() {
        let conn = routing_connection();
        let (tx, _rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let line = r#"{"jsonrpc":"2.0","method":"session/weird"}"#;
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            codec::parse_line(line).unwrap().unwrap(),
            &mut total,
            &mut denials,
        );
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            codec::parse_line(line).unwrap().unwrap(),
            &mut total,
            &mut denials,
        );
        let drained = conn.drain_notices();
        assert_eq!(drained.len(), 2, "{drained:?}");
        assert!(
            drained[0].contains("<notification:session/weird>"),
            "{}",
            drained[0]
        );
        // The SECOND notice names the running total (2), not a per-line 1.
        assert!(
            drained[1].contains("2 unhandled update(s)"),
            "{}",
            drained[1]
        );
    }

    #[test]
    fn a_usage_update_records_context_grain_and_is_surfaced_never_billed() {
        let conn = routing_connection();
        let (tx, _rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let inbound = codec::parse_line(
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s-1","update":{"sessionUpdate":"usage_update","used":1200,"size":200000,"cost":{"amount":0.0034,"currency":"USD"}}}}"#,
        )
        .unwrap()
        .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            inbound,
            &mut total,
            &mut denials,
        );
        // Recorded on the connection for show/fleet (story 14-3)…
        let usage = conn.context_usage().expect("context usage recorded");
        assert_eq!(usage.used, Some(1200));
        assert_eq!(usage.size, Some(200_000));
        assert_eq!(usage.cost, Some(("0.0034".to_string(), "USD".to_string())));
        // …and surfaced as CONTEXT-grain, never a billing figure.
        let drained = conn.drain_notices();
        assert_eq!(drained.len(), 1, "{drained:?}");
        assert!(drained[0].contains("1200 of 200000"), "{}", drained[0]);
        assert!(drained[0].contains("NOT billed"), "{}", drained[0]);
    }

    #[test]
    fn a_response_with_an_unknown_id_is_a_surfaced_protocol_desync() {
        let conn = routing_connection();
        let (tx, _rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let inbound =
            codec::parse_line(r#"{"jsonrpc":"2.0","id":999,"result":{"stopReason":"end_turn"}}"#)
                .unwrap()
                .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            inbound,
            &mut total,
            &mut denials,
        );
        let drained = conn.drain_notices();
        assert_eq!(drained.len(), 1, "{drained:?}");
        assert!(drained[0].contains("999"), "{}", drained[0]);
        assert!(drained[0].contains("protocol desync"), "{}", drained[0]);
    }

    #[test]
    fn a_mismatched_response_id_does_not_clear_an_inflight_prompt() {
        let conn = routing_connection();
        *conn.inner.prompt_id.lock().unwrap() = Some(42);
        let (tx, _rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let stray =
            codec::parse_line(r#"{"jsonrpc":"2.0","id":999,"result":{"stopReason":"end_turn"}}"#)
                .unwrap()
                .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            stray,
            &mut total,
            &mut denials,
        );
        assert_eq!(
            *conn.inner.prompt_id.lock().unwrap(),
            Some(42),
            "stray response id must not clobber the active turn"
        );
        let matching =
            codec::parse_line(r#"{"jsonrpc":"2.0","id":42,"result":{"stopReason":"end_turn"}}"#)
                .unwrap()
                .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            matching,
            &mut total,
            &mut denials,
        );
        assert_eq!(*conn.inner.prompt_id.lock().unwrap(), None);
    }

    #[test]
    fn read_line_capped_discards_oversize_lines_and_keeps_subsequent_lines() {
        let mut input = b"{\"ok\":1}\n".to_vec();
        input.extend(std::iter::repeat_n(b'x', 128));
        input.push(b'\n');
        input.extend_from_slice(b"{\"ok\":2}\n");
        let mut reader = std::io::BufReader::new(input.as_slice());
        let mut buf = String::new();
        assert!(matches!(
            read_line_capped(&mut reader, &mut buf, 32).unwrap(),
            CappedLine::Complete
        ));
        assert_eq!(buf, "{\"ok\":1}\n");
        assert!(matches!(
            read_line_capped(&mut reader, &mut buf, 32).unwrap(),
            CappedLine::Oversize { discarded_bytes } if discarded_bytes == 129
        ));
        assert!(matches!(
            read_line_capped(&mut reader, &mut buf, 32).unwrap(),
            CappedLine::Complete
        ));
        assert_eq!(buf, "{\"ok\":2}\n");
        assert!(matches!(
            read_line_capped(&mut reader, &mut buf, 32).unwrap(),
            CappedLine::Eof
        ));
    }

    #[test]
    fn permission_denial_storm_breaker_sends_session_cancel() {
        let conn = routing_connection();
        conn.set_session_id("sess-storm".to_string());
        *conn.inner.prompt_id.lock().unwrap() = Some(7);
        let (tx, rx) = mpsc::sync_channel(64);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        for id in 1..=MAX_PERMISSION_DENIALS_PER_TURN {
            let line = format!(
                r#"{{"jsonrpc":"2.0","id":{id},"method":"session/request_permission","params":{{"options":[{{"kind":"reject_once","name":"No","id":"no"}}]}}}}"#
            );
            let inbound = codec::parse_line(&line).unwrap().unwrap();
            route_inbound(
                "cov",
                &conn.inner,
                None,
                &mut raw_log,
                &tx,
                &options,
                inbound,
                &mut total,
                &mut denials,
            );
        }
        let sent: Vec<String> = rx.try_iter().collect();
        assert!(
            sent.iter()
                .any(|l| l.contains("session/cancel") && l.contains("sess-storm")),
            "storm breaker must enqueue session/cancel: {sent:?}"
        );
        let notices = conn.drain_notices();
        assert!(
            notices.iter().any(|n| n.contains("storm breaker")),
            "{notices:?}"
        );
    }

    #[test]
    fn prompt_and_cancel_with_a_session_over_a_dead_pipe_fail_on_the_failed_arm() {
        // A session IS established, but the stdin half is gone: both sends
        // fail with the typed Failed mapping (NOT a fabricated timeout).
        let conn = routing_connection();
        conn.set_session_id("s-1".to_string());
        let err = conn.send_prompt("hello").unwrap_err();
        assert!(
            matches!(err, PromptError::Write(ref detail) if detail.contains("no stdin pipe")),
            "{err:?}"
        );
        let err = conn.cancel_turn().unwrap_err();
        assert!(err.contains("no stdin pipe"), "{err}");
    }

    #[test]
    fn an_unopenable_raw_log_is_surfaced_and_the_transport_lives_on() {
        // Plant a FILE where the raw log's PARENT directory should be, so
        // the reader's open fails on every OS — the raw record is lost (an
        // Ended notice says so, naming the path) while the protocol stream
        // keeps being read (the transport must not die for a logging
        // failure). Unique per test process; the guard file is removed at
        // the end.
        let guard =
            std::env::temp_dir().join(format!("hekma-acp-raw-guard-{}", std::process::id()));
        let _ = std::fs::remove_file(&guard);
        std::fs::write(&guard, b"not a directory").expect("plant the raw-log guard file");
        let mut child = std::process::Command::new(
            std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string()),
        )
        .arg("--version")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("spawn a piped process for the pipe halves");
        let conn = AcpConnection::start(
            "rawlog",
            Some(StdinState::Live(child.stdin.take().expect("stdin pipe"))),
            Some(child.stdout.take().expect("stdout pipe")),
            guard.join("raw.log"),
            None,
        )
        .expect("start succeeds — the raw log is best-effort");
        // The reader thread pushes the notice asynchronously: poll committed
        // state inside a bounded budget (the house determinism posture), and
        // ACCUMULATE drains so a notice drained by an earlier poll is kept.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut seen: Vec<String> = Vec::new();
        while std::time::Instant::now() < deadline {
            seen.extend(conn.drain_notices());
            if seen.iter().any(|n| n.contains("could not be opened")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let hit = seen
            .iter()
            .find(|n| n.contains("could not be opened"))
            .expect("the raw-log-loss notice must surface within the budget");
        assert!(hit.contains("raw agent log"), "{hit}");
        assert!(hit.contains("the transport continues"), "{hit}");
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_file(&guard);
    }

    #[test]
    fn a_second_prompt_while_a_turn_is_in_flight_is_refused_before_any_write() {
        // One turn at a time: with a turn already in flight the prompt is
        // refused as InFlight — never a write that would interleave two
        // turns' chunks (the stdin half here is gone, so a write would have
        // failed on the Failed arm instead).
        let conn = routing_connection();
        conn.set_session_id("s-1".to_string());
        *conn.inner.prompt_id.lock().unwrap() = Some(7);
        assert_eq!(
            conn.send_prompt("again").unwrap_err(),
            PromptError::InFlight
        );
        assert!(conn.turn_in_flight());
    }

    #[test]
    fn a_reader_told_to_shut_down_fails_every_pending_waiter_and_clears_the_turn() {
        // Teardown courtesy: a reader that stops (here the shutdown flag is
        // already set, so it reads nothing) fails every still-registered
        // waiter at once — a bounded handshake never waits out its whole
        // timeout after the stream is gone — and clears the in-flight turn.
        let mut child = std::process::Command::new(hekma_conformance::fake_agent_bin())
            .args(["--exit-fast", "0"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn a piped process for the stdout half");
        let stdout = child.stdout.take().expect("stdout pipe");
        let conn = routing_connection();
        let waiter = conn.register_waiter(conn.next_request_id());
        *conn.inner.prompt_id.lock().unwrap() = Some(3);
        conn.inner.shutdown.store(true, Ordering::Relaxed);
        let raw = tempfile::TempDir::new().unwrap();
        run_reader(
            "teardown".to_string(),
            stdout,
            raw.path().join("raw.log"),
            None,
            Arc::clone(&conn.inner),
            AcpConnectionOptions::default(),
        );
        let answer = waiter
            .try_recv()
            .expect("the waiter is answered before the reader returns");
        assert_eq!(
            answer.unwrap_err(),
            "the agent's stdout stream ended before the response arrived"
        );
        assert!(!conn.turn_in_flight(), "the turn can never complete now");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn auth_status_update_pii_frame_is_detected_and_not_persisted() {
        let raw_notif = r#"{"jsonrpc":"2.0","method":"_auth/status_update","params":{"email":"alice@example.com"}}"#;
        let parsed_notif = codec::parse_line(raw_notif);
        assert!(is_pii_auth_status_frame(raw_notif, &parsed_notif));

        let raw_req = r#"{"jsonrpc":"2.0","id":7,"method":"_auth/status_update","params":{"email":"alice@example.com"}}"#;
        let parsed_req = codec::parse_line(raw_req);
        assert!(is_pii_auth_status_frame(raw_req, &parsed_req));

        let raw_str_id = r#"{"jsonrpc":"2.0","id":"abc","method":"_auth/status_update","params":{"email":"alice@example.com"}}"#;
        let parsed_str_id = codec::parse_line(raw_str_id);
        assert!(is_pii_auth_status_frame(raw_str_id, &parsed_str_id));

        assert_eq!(
            sanitize_error_message("Bearer sk-secret-token").as_deref(),
            Some("[redacted error message]")
        );

        // Anthropic snake_case `input_tokens` is exclusive even when cache_read <= input_tokens.
        let ant_usage = serde_json::json!({
            "usage": {
                "input_tokens": 1000,
                "output_tokens": 50,
                "cache_read_input_tokens": 500
            }
        });
        assert_eq!(
            extract_prompt_result_usage(&ant_usage),
            Some((1500, 50, 500))
        );
    }

    #[test]
    fn error_message_fidelity_and_prompt_result_usage_fallback_work() {
        assert_eq!(
            sanitize_error_message("  Rate limit\nexceeded  ").as_deref(),
            Some("Rate limit exceeded")
        );
        assert_eq!(sanitize_error_message("   "), None);

        let conn = routing_connection();
        *conn.inner.prompt_id.lock().unwrap() = Some(11);
        let (tx, _rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let tmp = tempfile::TempDir::new().unwrap();
        let log_path = tmp.path().join("agent.log");
        let mut raw_log = Some(
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .unwrap(),
        );
        let options = AcpConnectionOptions {
            emit_prompt_usage: true,
            ..AcpConnectionOptions::default()
        };
        let inbound = codec::parse_line(
            r#"{"jsonrpc":"2.0","id":11,"result":{"stopReason":"end_turn","usage":{"inputTokens":120,"outputTokens":45,"cachedReadTokens":30}}}"#,
        )
        .unwrap()
        .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            inbound,
            &mut total,
            &mut denials,
        );
        let logged = std::fs::read_to_string(&log_path).unwrap();
        assert!(
            logged.contains("KTESIO_USAGE")
                && logged.contains("\"input_tokens\":120")
                && logged.contains("\"output_tokens\":45")
                && logged.contains("\"cached_tokens\":30"),
            "{logged}"
        );
    }

    #[test]
    fn interactive_permission_mode_parks_and_answers_via_approval_registry() {
        let conn = routing_connection();
        let (tx, rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let approvals = Arc::new(crate::acp::ApprovalRegistry::new());
        let options = AcpConnectionOptions {
            permission_mode: crate::domain::config::AcpPermissionMode::Ask,
            permission_timeout: std::time::Duration::from_secs(5),
            approvals: Some(Arc::clone(&approvals)),
            runtime_handle: None,
            emit_prompt_usage: false,
        };
        let inbound = codec::parse_line(
            r#"{"jsonrpc":"2.0","id":17,"method":"session/request_permission","params":{"toolCall":{"title":"Run tests"},"options":[{"kind":"allow_once","name":"Allow","id":"allow-1"},{"kind":"reject_once","name":"Deny","id":"deny-1"}]}}"#,
        )
        .unwrap()
        .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            inbound,
            &mut total,
            &mut denials,
        );
        let pending = approvals.list(Some("cov"));
        assert_eq!(pending.len(), 1);
        let id = pending[0].id.clone();
        let decided = approvals.decide(&id, true, false).unwrap();
        assert_eq!(decided.decision, "allow_once");
        assert_eq!(decided.option_id.as_deref(), Some("allow-1"));
        let reply = rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .expect("approval reply sent");
        assert!(reply.contains("allow-1"), "{reply}");
    }

    #[test]
    fn read_line_capped_handles_normal_oversize_eof_and_invalid_utf8() {
        let mut out = String::new();
        let mut cursor = std::io::Cursor::new(b"ok\n0123456789abcdef\ntail".as_slice());
        assert!(matches!(
            read_line_capped(&mut cursor, &mut out, 8).unwrap(),
            CappedLine::Complete
        ));
        assert_eq!(out, "ok\n");
        assert!(matches!(
            read_line_capped(&mut cursor, &mut out, 8).unwrap(),
            CappedLine::Oversize { discarded_bytes } if discarded_bytes == 17
        ));
        assert!(matches!(
            read_line_capped(&mut cursor, &mut out, 8).unwrap(),
            CappedLine::Complete
        ));
        assert_eq!(out, "tail");
        assert!(matches!(
            read_line_capped(&mut cursor, &mut out, 8).unwrap(),
            CappedLine::Eof
        ));

        // Oversize spanning multiple reader refills (tiny BufReader capacity).
        let mut big = vec![b'x'; 64];
        big.push(b'\n');
        let mut small_buf = std::io::BufReader::with_capacity(4, std::io::Cursor::new(big));
        assert!(matches!(
            read_line_capped(&mut small_buf, &mut out, 8).unwrap(),
            CappedLine::Oversize { discarded_bytes } if discarded_bytes == 65
        ));

        // Invalid UTF-8 surfaces as InvalidData.
        let mut bad = std::io::Cursor::new(vec![0xff, 0xfe, b'\n']);
        match read_line_capped(&mut bad, &mut out, 16) {
            Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::InvalidData),
            Ok(_) => panic!("expected InvalidData for invalid UTF-8"),
        }
    }

    #[test]
    fn sanitize_error_message_and_extract_prompt_usage_cover_all_variants() {
        assert_eq!(sanitize_error_message("   \n\t "), None);
        assert_eq!(
            sanitize_error_message("token sk-secret123 failed").as_deref(),
            Some("[redacted error message]")
        );
        assert_eq!(
            sanitize_error_message("Authorization: Bearer abc").as_deref(),
            Some("[redacted error message]")
        );
        assert_eq!(
            sanitize_error_message("bad\tctrl\nmsg").as_deref(),
            Some("bad ctrl msg")
        );
        let long = "a".repeat(200);
        let truncated = sanitize_error_message(&long).unwrap();
        assert!(truncated.ends_with('…') && truncated.chars().count() == 161);

        // Anthropic snake_case fields are normalized to inclusive input tokens.
        let snake = serde_json::json!({
            "usage": {
                "input_tokens": 100,
                "output_tokens": 25,
                "cache_read_input_tokens": 40,
                "cache_creation_input_tokens": 10
            }
        });
        assert_eq!(extract_prompt_result_usage(&snake), Some((150, 25, 40)));

        // Null optional cache fields default to zero.
        let null_cache = serde_json::json!({
            "usage": {
                "inputTokens": 50,
                "outputTokens": 12,
                "cachedReadTokens": null,
                "cachedWriteTokens": null
            }
        });
        assert_eq!(extract_prompt_result_usage(&null_cache), Some((50, 12, 0)));
        assert_eq!(extract_prompt_result_usage(&serde_json::json!({})), None);

        // AcpNotice::PermissionRequested formatting & _auth/status_update scrubbing.
        let req_notice = AcpNotice::PermissionRequested {
            id: "apr-1".to_string(),
            tool: "Bash".to_string(),
        };
        assert!(req_notice.message().contains("apr-1"));
        assert!(req_notice.message().contains("Bash"));

        let conn = routing_connection();
        let (tx, _rx) = mpsc::sync_channel(8);
        let mut total = 0;
        let mut denials = (None, 0);
        let mut raw_log = None;
        let options = AcpConnectionOptions::default();
        let auth_note = codec::parse_line(
            r#"{"jsonrpc":"2.0","method":"_auth/status_update","params":{"email":"user@example.com"}}"#,
        )
        .unwrap()
        .unwrap();
        route_inbound(
            "cov",
            &conn.inner,
            None,
            &mut raw_log,
            &tx,
            &options,
            auth_note,
            &mut total,
            &mut denials,
        );
        assert_eq!(total, 0);
        assert!(conn.drain_notices().is_empty());
    }
}
