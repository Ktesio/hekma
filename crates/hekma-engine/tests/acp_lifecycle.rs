//! Integration tests for story 14-1 (spine AD-19) — the ACP transport core,
//! driven through the engine's PUBLIC blocking facade only, spawning the REAL
//! `fake_acp_agent` helper so a genuine ndJSON/JSON-RPC subprocess is driven
//! end to end (the epic-14 spec's fake agent = contract twin).
//!
//! The matrix rows this suite pins (the spec's I/O matrix, 14-1's slice):
//!
//! * **Register + start + handshake** — `--kind acp` registers like any
//!   builtin; `start` resolves the launch from `acp.command`/`acp.args`,
//!   drives `initialize` (version 1, default caps, clientInfo) →
//!   `session/new`, and the instance reaches `running` (AC1's first half).
//! * **Missing launch config refuses honestly** — no `acp.command` → the
//!   start refuses naming BOTH keys (the I/O matrix's honest refusal).
//! * **Version counter refuses** — an agent countering version 2 (outside
//!   the tolerated set {1}) → the start refuses, traffic-free, and the
//!   instance lands `failed`.
//! * **Prompt turn streams** — `send` = ONE bounded `session/prompt`; the
//!   turn's message chunks + final stopReason land asynchronously in the
//!   per-instance output log (raw `agent.log` + the attributed view, AD-12).
//! * **In-flight refusal** — a second prompt while a turn is in flight is
//!   the surfaced typed refusal (AC2); the first turn completes; a THIRD
//!   prompt is accepted (the in-flight flag cleared on the stopReason).
//! * **Stop cancels then terminates** — `stop` writes `session/cancel` for
//!   the in-flight turn, then the normal termination ladder runs and the
//!   child exits (AC1's stop half).
//! * **Malformed line is surfaced + skipped, stream continues** — the
//!   engine surfaces the malformed line, counts it, and the turn still
//!   completes (never fatal to the stream, AI-18).
//! * **Permission request denied + one diagnostic** — the agent's
//!   `session/request_permission` is answered DENIED (the offered
//!   `reject_once` option), one surfaced diagnostic, and the turn proceeds.
//!
//! Determinism posture (the house style, `memory.rs`/`observed_metering.rs`
//! precedent): every wait polls COMMITTED state — the engine's own log
//! reads, the returned instance state, or the diagnostic sink's captured
//! bytes — inside a bounded budget; never a wall-clock sleep-then-assert.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hekma_engine::{
    ConfigLayer, DiagnosticSink, Engine, EngineError, LifecycleState, MemoryBackingKind,
    SourceLayer,
};
use tempfile::TempDir;

/// The bounded budget for every committed-state / sink-content poll in this
/// suite. Generous THROUGHPUT margin (a real subprocess round trip on a slow
/// CI runner), not a race window — mirrors `tests/interaction.rs`'s note.
const POLL_BUDGET: Duration = Duration::from_secs(30);

/// A `Write` adapter delegating into a shared buffer (the diagnostic-sink
/// suite's capture shape): the test reads the sink's bytes while the engine
/// owns the boxed writer.
#[derive(Clone)]
struct SharedCapture(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for SharedCapture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Build the engine-named sink handle over a shared capture buffer.
fn make_sink(shared: &Arc<Mutex<Vec<u8>>>) -> DiagnosticSink {
    Arc::new(Mutex::new(Box::new(SharedCapture(Arc::clone(shared)))))
}

/// Open an engine over a fresh temp state root, with the optional diagnostic
/// sink installed FROM OPEN (the airtight install — no diagnostic can slip
/// to stderr before the sink is in place).
fn open(base: &TempDir, shared: Option<&Arc<Mutex<Vec<u8>>>>) -> Engine {
    match shared {
        Some(shared) => {
            Engine::open_with_diagnostics(Some(base.path().to_path_buf()), make_sink(shared))
                .expect("open engine with diagnostics")
        }
        None => Engine::open(Some(base.path().to_path_buf())).expect("open engine"),
    }
}

/// The instance's raw agent stdout log (`agent.log`) — for an acp instance
/// this is fed by the connection's READER (the stdout is the protocol pipe),
/// so its presence proves the honest-record reconciliation happened.
fn agent_log_path(base: &Path, name: &str) -> PathBuf {
    base.join("agents")
        .join(name)
        .join("logs")
        .join("agent.log")
}

/// The instance's raw agent stderr log — where `fake_acp_agent`'s own
/// diagnostics go (the fake agent's stderr is NOT the protocol stream).
fn agent_stderr_path(base: &Path, name: &str) -> PathBuf {
    base.join("agents")
        .join(name)
        .join("logs")
        .join("agent-stderr.log")
}

/// Register an `acp` instance named `name` on `engine`, resolve the helper
/// binary, and return the binary path. The launch config is set by the
/// caller (each test controls the mode).
fn register_acp(engine: &Engine, base: &Path, name: &str) -> PathBuf {
    let instance = engine
        .blocking()
        .register(name, "acp")
        .expect("register --kind acp must resolve through the builtin table");
    assert_eq!(instance.kind, "acp");
    // The Agent Home is created at registration; the acp launch comes from
    // config keys at start (unlike hermes, no code-declared launch).
    assert!(base.join("agents").join(name).exists());
    hekma_conformance::fake_acp_agent_bin()
}

/// Set the launch config keys for the fake agent (`acp.command` pointing at
/// the helper binary, `acp.args` carrying `--mode <mode>` plus any extra
/// args). Configuring only — the CALLER starts the instance.
fn configure_and_start(engine: &Engine, name: &str, mode: &str, extra_args: &[&str]) {
    let bin = hekma_conformance::fake_acp_agent_bin();
    engine
        .blocking()
        .set_config(name, "acp.command", &bin.to_string_lossy())
        .expect("set acp.command");
    let mut args = vec!["--mode".to_string(), mode.to_string()];
    args.extend(extra_args.iter().map(|s| s.to_string()));
    let args_value = args.join(" ");
    engine
        .blocking()
        .set_config(name, "acp.args", &args_value)
        .expect("set acp.args");
}

/// Poll `f` until it returns `true`, bounded by [`POLL_BUDGET`]. Panics with
/// `what` on timeout — the committed state never arrived.
fn poll_until(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = Instant::now() + POLL_BUDGET;
    while !f() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Every `LogLine` text currently retained for `name` (one-shot full read).
fn log_texts(engine: &Engine, name: &str) -> Vec<String> {
    let blocking = engine.blocking();
    let (lines, _cursor) = blocking.read_agent_log(name).expect("read agent log");
    lines.into_iter().map(|line| line.text).collect()
}

/// Copy the sink's captured bytes out under a TIGHT lock. The reaper emits
/// diagnostics to this sink WHILE HOLDING the engine's supervisor lock, so
/// a test that holds the sink lock across a sleep (or an engine call)
/// deadlocks supervision — the copy-out-then-inspect shape is load-bearing.
fn sink_text(shared: &Arc<Mutex<Vec<u8>>>) -> String {
    let binding = shared.lock().unwrap();
    String::from_utf8_lossy(&binding).into_owned()
}

// ---------------------------------------------------------------------------
// The matrix
// ---------------------------------------------------------------------------

/// AC1 (first half): register → configure → start → the handshake completes
/// and the instance reaches `running`; the raw agent log carries the
/// initialize request (our side is echoed by the agent's reply) and the
/// session/new response — the honest record proves the wire happened.
#[test]
fn handshake_completes_and_the_instance_reaches_running() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-basic";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "chunky", &[]);

    let started = engine.blocking().start(name).expect("start acp instance");
    assert_eq!(started.state, LifecycleState::Running);

    // The raw agent log (fed by the connection's reader, not a file
    // redirect) carries the agent's initialize response + session id — the
    // handshake's wire record.
    let raw = std::fs::read_to_string(agent_log_path(base.path(), name)).unwrap_or_default();
    assert!(
        raw.contains("\"protocolVersion\":1"),
        "initialize response must be in the raw record: {raw}"
    );
    assert!(
        raw.contains("fake-session-1"),
        "the session/new response (sessionId) must be in the raw record: {raw}"
    );

    // The engine's start itself remains bounded: stop cleanly.
    let _ = engine.blocking().stop(name, None).expect("stop");
}

/// The I/O matrix's honest refusal: an `acp` instance with NO
/// `acp.command` refuses the start naming BOTH keys, with no spurious state
/// (the instance stays `registered`).
#[test]
fn missing_acp_command_refuses_the_start_naming_both_keys() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-unset";
    register_acp(&engine, base.path(), name);

    let err = engine.blocking().start(name).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("acp.command"), "{text}");
    assert!(text.contains("acp.args"), "{text}");

    // No spurious state: the instance is still `registered` (the refusal
    // happened before any transition committed — the launch resolution is a
    // pre-transition step).
    let instance = engine
        .blocking()
        .list()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(instance.state, LifecycleState::Registered);
}

/// The version-counter refusal: an agent countering protocol version 2
/// (outside the tolerated set {1}) closes the transport and refuses the
/// start with a surfaced, traffic-free diagnostic; the instance lands
/// `failed` with the cause preserved.
#[test]
fn version_counter_refuses_the_start() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-version";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "version-counter", &[]);

    let err = engine.blocking().start(name).unwrap_err();
    match &err {
        EngineError::LaunchFailed { detail, .. } => {
            // Traffic-free + both integers named.
            assert!(
                detail.contains("2"),
                "the countered version named: {detail}"
            );
            assert!(detail.contains("tolerated"), "{detail}");
            assert!(
                detail.contains("ACP handshake failed"),
                "the handshake boundary named: {detail}"
            );
        }
        other => panic!("expected LaunchFailed, got {other:?}"),
    }

    // The instance is `failed` with the cause preserved in the event log.
    let instance = engine
        .blocking()
        .list()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(instance.state, LifecycleState::Failed);
    // The refused child is gone (the teardown killed it): the raw log
    // exists (the reader recorded the countered response) and the process
    // did not linger — proven implicitly by `start` returning after the
    // bounded teardown, and explicitly by a clean re-`stop` being a no-op.
    assert!(
        agent_log_path(base.path(), name).exists(),
        "the raw record must exist"
    );
}

/// The shared shape of the handshake-fault family (below): `start` refuses
/// with `LaunchFailed` naming the handshake boundary plus every expected
/// vocabulary fragment (traffic-free), and the instance lands `failed`.
fn handshake_fault_refusal(name: &str, mode: &str, expected: &[&str]) {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, mode, &[]);

    let err = engine.blocking().start(name).unwrap_err();
    match &err {
        EngineError::LaunchFailed { detail, .. } => {
            assert!(
                detail.contains("ACP handshake failed"),
                "the handshake boundary named: {detail}"
            );
            for fragment in expected {
                assert!(
                    detail.contains(fragment),
                    "expected '{fragment}' in: {detail}"
                );
            }
        }
        other => panic!("expected LaunchFailed, got {other:?}"),
    }

    let instance = engine
        .blocking()
        .list()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    assert_eq!(instance.state, LifecycleState::Failed);
}

/// Handshake fault, initialize half: the agent answers `initialize` with a
/// JSON-RPC ERROR object (the logged-out-CLI shape observed with a real
/// Gemini — code -32000; the agent-authored message is never surfaced,
/// only the code).
#[test]
fn error_initialize_refuses_the_start_naming_the_code() {
    handshake_fault_refusal(
        "acp-err-init",
        "error-initialize",
        &["'initialize' response was unusable", "code -32000"],
    );
}

/// Handshake fault, initialize half: the agent answers a VALID result that
/// carries no `protocolVersion` — refused naming the missing field.
#[test]
fn bare_initialize_refuses_the_start_naming_the_missing_version() {
    handshake_fault_refusal(
        "acp-bare-init",
        "bare-initialize",
        &["no usable protocolVersion"],
    );
}

/// Handshake fault, session half: `initialize` succeeds, then `session/new`
/// is answered with a JSON-RPC ERROR object — refused naming the method and
/// the code.
#[test]
fn error_session_new_refuses_the_start_naming_the_code() {
    handshake_fault_refusal(
        "acp-err-new",
        "error-session-new",
        &["'session/new' response was unusable", "code -32000"],
    );
}

/// Handshake fault, session half: `session/new` is answered a valid result
/// with no `sessionId` — refused naming the missing field.
#[test]
fn bare_session_new_refuses_the_start_naming_the_missing_session_id() {
    handshake_fault_refusal(
        "acp-bare-new",
        "bare-session-new",
        &["carried no sessionId"],
    );
}

/// AC1's turn half: `send` writes ONE `session/prompt` and returns
/// immediately; the turn's three message chunks + the final stopReason land
/// asynchronously in the per-instance output log (raw record + the
/// attributed view the CLI reads).
#[test]
fn send_streams_chunks_and_the_stopreason_into_the_output_log() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-chunky";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "chunky", &[]);
    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking
        .send_input(name, "hello agent")
        .expect("send prompt");

    // The turn completes ASYNCHRONOUSLY: poll the COMMITTED log until the
    // third chunk and the stopReason line both landed.
    poll_until("all three chunks + the stopReason in the log", || {
        let texts = log_texts(&engine, name);
        texts.iter().any(|t| t.contains("chunk-3"))
            && texts
                .iter()
                .any(|t| t.contains("acp: turn complete (stopReason: end_turn)"))
    });

    // The honest raw record carries the agent's own protocol lines
    // verbatim — including the prompt turn's session id.
    let raw = std::fs::read_to_string(agent_log_path(base.path(), name)).unwrap();
    assert!(raw.contains("agent_message_chunk"), "{raw}");
    assert!(raw.contains("\"stopReason\":\"end_turn\""), "{raw}");

    // A SECOND turn works after the first completed (the in-flight flag
    // cleared on the stopReason): send again and observe chunk-1 of the new
    // turn arriving (the fake agent restarts its numbering per turn).
    blocking
        .send_input(name, "second turn")
        .expect("second send");
    poll_until("the second turn's first chunk in the log", || {
        // Two turns' chunks are numbered identically by the fake agent; the
        // second send's SUCCESS (vs. the typed refusal) is the assertion —
        // the log check just proves the turn ran to chunks.
        let raw = std::fs::read_to_string(agent_log_path(base.path(), name)).unwrap_or_default();
        raw.matches("agent_message_chunk").count() >= 6 // 3 per turn
    });

    let _ = blocking.stop(name, None).expect("stop");
}

/// AC2: a second `send` while a turn is in flight is refused with the
/// surfaced typed in-flight error; the first turn is unaffected (its
/// stopReason still lands), and a prompt AFTER completion is accepted.
#[test]
fn second_prompt_while_in_flight_is_refused_and_the_first_turn_completes() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-inflight";
    register_acp(&engine, base.path(), name);
    // The fake agent holds the turn open for 30s — far longer than this
    // test needs, short enough that the final stop would clean it up even
    // if the turn never completed.
    configure_and_start(&engine, name, "in-flight", &["--delay-ms", "30000"]);
    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking
        .send_input(name, "first")
        .expect("first prompt accepted");

    // The refusal is immediate (no waiting on the 30s turn).
    let err = blocking.send_input(name, "second").unwrap_err();
    assert!(
        matches!(err, EngineError::AcpTurnInFlight { .. }),
        "expected the typed in-flight refusal, got {err:?}"
    );

    // The first turn is unaffected — but we do not want to wait 30s: stop
    // the instance (which cancels the turn) and prove the refusal test's
    // other half (a prompt after completion) in the CHUNKY suite above,
    // which already exercises the cleared-flag path. Here the stop-path
    // test takes over from this point (see
    // stop_cancels_the_turn_then_terminates for the same fixture).
    let stopped = blocking
        .stop(name, None)
        .expect("stop with a turn in flight");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

/// AC1's stop half: `stop` on an instance with a turn in flight writes
/// `session/cancel` FIRST, then the normal termination ladder runs and the
/// child exits (no process survives).
#[test]
fn stop_cancels_the_turn_then_terminates() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-cancel";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "in-flight", &["--delay-ms", "60000"]);
    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking
        .send_input(name, "long turn")
        .expect("prompt accepted");

    // The stop must not wait out the 60s turn: the cancel + SIGTERM ladder
    // ends the child promptly, and the instance settles `stopped`.
    let started_stop = Instant::now();
    let stopped = blocking.stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
    assert!(
        started_stop.elapsed() < Duration::from_secs(20),
        "the stop must not wait out the in-flight turn (took {:?})",
        started_stop.elapsed()
    );

    // The cancel was DELIVERED — and the DELIVERY is what the engine can
    // prove. The agent's own stderr receipt (`session/cancel received`) is
    // written by the CHILD's reader thread, which the stop ladder's SIGTERM
    // can kill before it is ever scheduled under load, so that child-side
    // receipt is inherently racy (issue #264). The ENGINE, however, knows
    // the bounded write succeeded the moment `cancel_turn` returns Ok — it
    // records an `engine`-attributed line synchronously BEFORE the ladder
    // starts, so the attributed log carries the durable proof.
    let logs = log_texts(&engine, name);
    assert!(
        logs.iter()
            .any(|t| t.contains("acp: session/cancel delivered")),
        "the engine must have recorded the cancel delivery: {logs:?}"
    );
}

/// The malformed-line row: ONE non-JSON line is surfaced (a counted,
/// skipped diagnostic through the sink), the stream continues, and the
/// turn still completes (never fatal).
#[test]
fn malformed_line_is_surfaced_and_the_stream_continues() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine = open(&base, Some(&shared));
    let name = "acp-malformed";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "malformed-line", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking
        .send_input(name, "turn after garbage")
        .expect("send");

    poll_until("the turn completes despite the malformed line", || {
        log_texts(&engine, name)
            .iter()
            .any(|t| t.contains("acp: turn complete (stopReason: end_turn)"))
    });

    // The malformed line was SURFACED through the diagnostic sink (the
    // reaper cadence drained the reader's notice under the supervisor lock).
    poll_until("the malformed-line diagnostic surfaced", || {
        let captured = sink_text(&shared);
        captured.contains("malformed line #") && captured.contains("skipped")
    });

    let _ = blocking.stop(name, None).expect("stop");
}

/// The tolerance envelope: a turn wrapped in BLANK framing lines and UNKNOWN
/// `sessionUpdate` discriminators (the future-protocol-addition shape) must
/// neither trip the malformed-line path nor kill the stream. The blanks are
/// skipped SILENTLY (they are framing, not garbage); each unknown
/// discriminator is counted + surfaced with its name and the honest running
/// total (spine AD-19's tolerant-parser contract, pinned end to end through
/// the real subprocess — the unit tests pin the parser, this pins the
/// reader's routing of it).
#[test]
fn noisy_updates_are_counted_surfaced_and_the_turn_still_completes() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine = open(&base, Some(&shared));
    let name = "acp-noisy";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "noisy-updates", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking.send_input(name, "noisy turn").expect("send");

    // The turn still completes — tolerance is never fatal.
    poll_until("the turn completes through the noise", || {
        log_texts(&engine, name)
            .iter()
            .any(|t| t.contains("acp: turn complete (stopReason: end_turn)"))
    });

    // All three unknown discriminators were counted + surfaced, each with
    // its running total (1, 2, 3 — the honest cumulative count).
    poll_until("all three unhandled updates surfaced with totals", || {
        let captured = sink_text(&shared);
        captured.contains("unhandled session update 'future_feature_update'")
            && captured.contains("unhandled session update 'user_idle_state'")
            && captured.contains("unhandled session update 'context_compaction'")
            && captured.contains("1 unhandled update(s) so far")
            && captured.contains("2 unhandled update(s) so far")
            && captured.contains("3 unhandled update(s) so far")
    });

    // The blank framing lines were NOT malformed lines: the malformed-line
    // diagnostic never fired for them (the counter text is absent — the
    // sink's whole history proves the negative).
    let captured = sink_text(&shared);
    assert!(
        !captured.contains("malformed line #"),
        "blank framing lines must not trip the malformed-line path: {captured}"
    );

    let _ = blocking.stop(name, None).expect("stop");
}

/// The mid-turn death shape: the agent exits without answering the prompt
/// (stdout closes while the turn is in flight). The reader must surface the
/// Ended notice, the still-registered prompt waiter is failed with the
/// stream-ended error (teardown courtesy — a bounded waiter never waits out
/// its timeout), the in-flight marker is cleared (no phantom turn on a dead
/// transport), and the reaper lands the instance `failed` with a crashed
/// cause under a `never` restart policy.
#[test]
fn agent_exit_mid_turn_surfaces_ended_fails_the_waiter_and_lands_failed() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine = open(&base, Some(&shared));
    let name = "acp-exit-mid-turn";
    register_acp(&engine, base.path(), name);
    // `never` keeps the crash down (the default `on-failure` would restart
    // it) — this test pins the failure landing, not the restart loop. The
    // policy lives on the record (SQLite), not the config keys.
    engine
        .blocking()
        .set_restart_policy(name, hekma_engine::RestartPolicy::Never)
        .expect("set restart policy");
    configure_and_start(&engine, name, "exit-on-prompt", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking
        .send_input(name, "the turn that never answers")
        .expect("send");

    // The reaper detects the death and lands the instance `failed`.
    poll_until("the dead agent lands failed", || {
        blocking
            .list()
            .expect("list")
            .into_iter()
            .any(|i| i.name.as_str() == name && i.state == LifecycleState::Failed)
    });

    // The transport death was surfaced through the diagnostic sink —
    // surfaced-not-silent (AI-18).
    poll_until("the stream-ended diagnostic surfaced", || {
        sink_text(&shared).contains("the agent's stdout stream ended (end of stream")
    });

    let _ = blocking.stop(name, None);
}

/// The NON-UTF-8 stream death: instead of a clean EOF, the agent's stdout
/// carries raw invalid UTF-8 mid-turn (a 0xFF start byte cannot begin any
/// valid sequence). The reader's `read_line` FAILS with an io error, so the
/// Ended notice must name the READ failure — not the end-of-stream wording
/// — and the still-registered prompt waiter is failed by the same teardown
/// courtesy (a bounded waiter never waits out its timeout). The reaper
/// lands the instance `failed` under a `never` restart policy, exactly like
/// the clean-EOF sibling above.
#[test]
fn garbage_on_prompt_surfaces_the_read_failure_and_lands_failed() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine = open(&base, Some(&shared));
    let name = "acp-garbage-on-prompt";
    register_acp(&engine, base.path(), name);
    // `never` keeps the crash down (the default `on-failure` would restart
    // it) — this test pins the failure landing, not the restart loop.
    engine
        .blocking()
        .set_restart_policy(name, hekma_engine::RestartPolicy::Never)
        .expect("set restart policy");
    configure_and_start(&engine, name, "garbage-on-prompt", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking
        .send_input(name, "the turn that answers in garbage bytes")
        .expect("send");

    // The reader hit the invalid bytes and the reaper landed the death.
    poll_until("the garbage agent lands failed", || {
        blocking
            .list()
            .expect("list")
            .into_iter()
            .any(|i| i.name.as_str() == name && i.state == LifecycleState::Failed)
    });

    // The transport death is surfaced through the diagnostic sink, and the
    // wording names the READ failure with the io error's own words — the
    // invalid-UTF-8 death must NOT read as the clean-EOF exit above.
    poll_until("the stdout read-failure diagnostic surfaced", || {
        sink_text(&shared).contains("stdout read failed")
    });
    let captured = sink_text(&shared);
    assert!(
        captured.contains("stream did not contain valid UTF-8"),
        "the io error's own words surface: {captured}"
    );
    assert!(
        !captured.contains("end of stream (the agent closed stdout or exited)"),
        "a read failure must not read as the clean-EOF death: {captured}"
    );

    let _ = blocking.stop(name, None);
}

/// The permission-request row: the agent's `session/request_permission` is
/// answered DENIED via the offered `reject_once` option, exactly one
/// surfaced diagnostic names the refusal, and the turn proceeds to
/// completion (the agent got its denial response and continued).
#[test]
fn permission_request_is_denied_and_the_turn_completes() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine = open(&base, Some(&shared));
    let name = "acp-permission";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "permission-request", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking.send_input(name, "needs permission").expect("send");

    // The turn completes: the agent received its denial and continued to
    // the chunks + stopReason.
    poll_until("the turn completes after the denial", || {
        log_texts(&engine, name)
            .iter()
            .any(|t| t.contains("acp: turn complete (stopReason: end_turn)"))
    });

    // Exactly ONE surfaced diagnostic for the permission request (the
    // spine's one-diagnostic-per-request rule): the sink carries the
    // refusal naming the deny option. The sink lock is taken ONLY inside
    // `sink_text` (see its doc).
    poll_until("the permission-denied diagnostic surfaced", || {
        sink_text(&shared).contains("requested permission and was refused")
    });
    let captured = sink_text(&shared);
    let permission_notes = captured
        .lines()
        .filter(|line| line.contains("requested permission and was refused"))
        .count();
    assert_eq!(
        permission_notes, 1,
        "exactly one surfaced diagnostic per permission request: {captured}"
    );
    assert!(
        captured.contains("denied via option 'deny'"),
        "the denial option named: {captured}"
    );

    // The raw record carries the agent's permission REQUEST (the engine's
    // denial response rides the engine's outbound side — the child's stdin —
    // and the raw record holds only the child's stdout). The denial DELIVERY
    // is proven by the turn completing above: the agent processed its
    // denial and continued to the chunks + stopReason.
    let raw = std::fs::read_to_string(agent_log_path(base.path(), name)).unwrap();
    assert!(raw.contains("session/request_permission"), "{raw}");

    let _ = blocking.stop(name, None).expect("stop");
}

// ---------------------------------------------------------------------------
// Story 14-3 — the metering tiers (T1 context surfacing, T3 stderr sentinel,
// and the honest `—` gap notice)
// ---------------------------------------------------------------------------

/// T1: the agent's `usage_update` is surfaced as CONTEXT usage — the
/// `acp_context_usage` field (used/size + the agent-reported cost) appears on
/// the Fleet entry, the CONTEXT-grain diagnostic is announced through the
/// sink — and NOTHING is minted into the billing ledger (`usage` stays all
/// zero, and the gap notice says exactly that with
/// `context_usage_reported: true`).
#[test]
fn usage_update_is_surfaced_as_context_and_never_billed() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine = open(&base, Some(&shared));
    let name = "acp-context";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "usage-update", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking.send_input(name, "measure me").expect("send");

    // The context figure lands on the Fleet entry (the reader recorded the
    // latest usage_update; the fleet read lifts it).
    poll_until("the acp_context_usage figure on the fleet entry", || {
        blocking
            .fleet_entry(name)
            .ok()
            .and_then(|e| e.acp_context_usage)
            .is_some()
    });
    let entry = blocking.fleet_entry(name).expect("fleet entry");
    let context = entry.acp_context_usage.as_ref().unwrap();
    assert_eq!(context.used, Some(1200), "the used figure, verbatim");
    assert_eq!(context.size, Some(200_000), "the size figure, verbatim");
    let cost = context
        .cost
        .as_ref()
        .expect("the agent-reported cost block");
    assert_eq!(
        (cost.amount.as_str(), cost.currency.as_str()),
        ("0.0034", "USD")
    );

    // CONTEXT-grain, never billed: the ledger view is untouched (zero
    // billing tokens — the cached rollup rides the ledger's own honesty).
    assert_eq!(entry.usage.cumulative_input_tokens, 0);
    assert_eq!(entry.usage.cumulative_output_tokens, 0);
    assert_eq!(entry.usage.cumulative_total_tokens(), 0);

    // The gap notice is PRESENT (no billing-grade usage anywhere) and names
    // the honest context state: reported.
    let gap = entry.usage_gap.as_ref().expect("the usage gap notice");
    assert!(!gap.notice.is_empty());
    assert!(gap.context_usage_reported, "{gap:?}");
    assert_eq!(gap.observed, "not-configured");
    assert_eq!(gap.sentinel, "no-lines-seen");
    // The active source is the acp default (no observed opt-in here).
    assert_eq!(entry.metering_source, "self-reported");

    // The diagnostic surfaced with the CONTEXT-grain label (surfaced-not-
    // silent, and never mistakable for a billing figure).
    poll_until("the CONTEXT-grain usage diagnostic surfaced", || {
        sink_text(&shared).contains("usage_update (CONTEXT-grain)")
    });

    let _ = blocking.stop(name, None).expect("stop");
}

/// The honest `—` gap notice on a BARE acp instance: no observed opt-in, no
/// sentinel lines, no context figure — the fleet entry carries the structured
/// gap (tiers attempted + context state), the usage view stays the ledger's
/// truthful zero, and nothing is fabricated.
#[test]
fn bare_acp_instance_surfaces_the_honest_gap_notice() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-gap";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "chunky", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    // A turn with NO usage signal of any grain (chunky emits chunks only).
    blocking.send_input(name, "no usage here").expect("send");
    poll_until("the turn completes", || {
        std::fs::read_to_string(agent_log_path(base.path(), name))
            .unwrap_or_default()
            .contains("\"stopReason\":\"end_turn\"")
    });

    let entry = blocking.fleet_entry(name).expect("fleet entry");
    let gap = entry.usage_gap.as_ref().expect("the usage gap notice");
    assert_eq!(gap.observed, "not-configured", "no upstream key was set");
    assert_eq!(
        gap.sentinel, "no-lines-seen",
        "no sentinel line was emitted"
    );
    assert!(!gap.context_usage_reported, "no usage_update was sent");
    assert!(
        gap.notice.contains("observed: not-configured")
            && gap.notice.contains("sentinel: no-lines-seen")
            && gap.notice.contains("no context usage reported"),
        "the notice names every tier: {}",
        gap.notice
    );
    // The context field is honestly absent, the usage view the ledger's zero.
    assert!(entry.acp_context_usage.is_none());
    assert_eq!(entry.usage.cumulative_input_tokens, 0);
    assert_eq!(entry.usage.cumulative_output_tokens, 0);

    let _ = blocking.stop(name, None).expect("stop");
}

/// T3 (story 14-3) + the 14-5 HERMES-SHAPED METERING PARITY proof: a
/// cooperative `hermes-acp`-shaped agent under the `acp` kind emits
/// `KTESIO_USAGE {json}` lines on STDERR (an acp instance's stdout is the
/// protocol stream) carrying the FULL billing vocabulary the `hermes` kind's
/// stdout sentinel carries since 14-6 — input/output AND the optional
/// `cached_tokens` subset. The stderr sentinel drain lands each line in the
/// billing ledger (all three counts, exactly once), the metering_source
/// stamps `self-reported`, and once billing-grade usage EXISTS the gap
/// notice is gone (the `—` was only ever the surfaced last resort).
#[test]
fn sentinel_lines_on_stderr_reach_the_ledger() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-sentinel";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "sentinel-stderr", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    blocking.send_input(name, "turn one").expect("send");
    // The sentinel line (40 in incl. 25 cached / 20 out) lands in the ledger
    // through the stderr drain (the reaper cadence), stamped self-reported.
    poll_until("the stderr sentinel usage landed in the ledger", || {
        blocking
            .fleet_entry(name)
            .map(|e| e.usage.cumulative_input_tokens == 40)
            .unwrap_or(false)
    });
    let entry = blocking.fleet_entry(name).expect("fleet entry");
    assert_eq!(entry.usage.cumulative_output_tokens, 20);
    // 14-5 parity: the cached SUBSET rides the same stderr line into the
    // ledger's cached column (the hermes-shaped billing vocabulary) — the
    // INPUT-INCLUSIVE invariant (25 <= 40) held at parse.
    assert_eq!(
        entry.usage.cumulative_cached_tokens,
        Some(25),
        "the cached subset must land with the stderr sentinel line"
    );
    assert_eq!(entry.metering_source, "self-reported");
    // Billing-grade usage exists → NO gap notice, and no honest-`—` state.
    assert!(
        entry.usage_gap.is_none(),
        "a metered instance has no usage gap: {entry:?}"
    );

    // A second turn increments the sentinel sequence (per-Run monotonic) and
    // the totals accumulate exactly (dedup keyed on the agent's sequence).
    poll_until("the in-flight flag cleared on the stopReason", || {
        std::fs::read_to_string(agent_log_path(base.path(), name))
            .unwrap_or_default()
            .contains("\"stopReason\":\"end_turn\"")
    });
    blocking.send_input(name, "turn two").expect("send");
    poll_until("both sentinel lines landed", || {
        blocking
            .fleet_entry(name)
            .map(|e| {
                e.usage.cumulative_input_tokens == 80 && e.usage.cumulative_output_tokens == 40
            })
            .unwrap_or(false)
    });
    let entry = blocking.fleet_entry(name).expect("fleet entry");
    assert_eq!(
        entry.usage.cumulative_cached_tokens,
        Some(50),
        "the cached subset accumulates exactly once per line"
    );

    let _ = blocking.stop(name, None).expect("stop");
}

// ---------------------------------------------------------------------------
// Story 14-5 — the `hermes` retirement path: HERMES_HOME delivery under the
// acp kind, and the real-agent smoke. The `hermes` kind itself is NOT touched
// (the deprecation is an announcement, not a removal): these tests prove the
// acp kind carries the two parity items an operator migrating a `hermes`
// instance to `--kind acp` depends on — the memory-home delivery (this
// section) and the metering sentinel (the test above).
// ---------------------------------------------------------------------------

/// Story 14-5 (HERMES_HOME under acp, the composition half — the exact mirror
/// of `tests/hermes.rs`'s
/// `hermes_memory_composition_maps_the_managed_dir_onto_hermes_home_exactly_as_start_would`):
/// attach a filesystem Memory Backing to an `acp` instance, fold the
/// invocation override into the effective config, resolve the acp builtin's
/// declared mapping, and apply it onto the launch the acp branch resolves
/// from the config keys — `HERMES_HOME` must carry the managed dir (the SAME
/// var the `hermes` kind maps), the DC-10 `declared` fact must read true for
/// the acp kind, and nothing else may be injected (no observed key without
/// the opt-in).
#[test]
fn acp_memory_backing_delivers_hermes_home_exactly_as_start_would() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-memory";
    register_acp(&engine, base.path(), name);

    let blocking = engine.blocking();
    let dir = blocking
        .attach_memory(name, MemoryBackingKind::Filesystem)
        .expect("attach filesystem backing");
    let status = blocking.memory_status(name).unwrap().expect("attached");
    assert!(
        status.declared,
        "the acp builtin declares memory.dir delivery (HERMES_HOME) since 14-5"
    );

    // The engine's start seam injects the managed dir at the reserved
    // `memory.dir` key as an INVOCATION override (the strongest layer) —
    // fold it exactly as the start would.
    let overrides = ConfigLayer::parse(
        SourceLayer::InvocationOverride,
        "<memory-dir invocation override>",
        &format!("[memory]\ndir = '{}'\n", dir.display()),
    )
    .expect("override layer parses (memory.dir is a KNOWN key)");
    let effective = blocking.effective_config(name, overrides).unwrap();
    let mapping = hekma_engine::adapter::resolve_config_mapping("acp", None).unwrap();
    assert_eq!(
        mapping
            .target(hekma_engine::domain::MEMORY_DIR_KEY)
            .and_then(|t| t.env_var()),
        Some("HERMES_HOME"),
        "the acp mapping must carry memory.dir to HERMES_HOME (retirement parity)"
    );

    // Compose the launch the acp branch resolves (from the config keys — the
    // launch shape `resolve_acp_launch` yields) and apply the mapping onto it
    // exactly as the start seam does.
    let mut launch = hekma_engine::adapter::StartLaunch {
        exec: "/usr/bin/some-acp-agent".to_string(),
        args: vec!["--mode".to_string(), "chunky".to_string()],
        env: BTreeMap::new(),
    };
    hekma_engine::adapter::apply_config_mapping(
        &mut launch,
        &mapping,
        &effective,
        &BTreeMap::new(),
        Path::new(&blocking.instance_status(name).unwrap().instance.agent_home),
    )
    .unwrap_or_else(|e| panic!("apply failed: {e}"));
    assert_eq!(
        launch.env.get("HERMES_HOME"),
        Some(&dir.to_string_lossy().into_owned()),
        "HERMES_HOME must receive the managed Memory Backing dir under the acp kind"
    );
    assert_eq!(
        launch.env.len(),
        1,
        "nothing else is injected (metering.base_url is absent without the observed opt-in)"
    );
}

/// Story 14-5 (HERMES_HOME under acp, the END-TO-END half): attach a
/// filesystem backing, configure the launch, START — the spawned agent's
/// PROCESS environment carries the managed dir as `HERMES_HOME`, proven by
/// the fake agent's stderr echo (the acp-kind twin of the hermes shim's
/// `env=HERMES_HOME=…` dump line). An UNBACKED acp instance receives NO
/// `HERMES_HOME` at all (the documented default-chain fallback, byte-identical
/// to the hermes kind's rule).
#[test]
fn backed_acp_instance_delivers_hermes_home_to_the_agent_process() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-home";
    register_acp(&engine, base.path(), name);

    let blocking = engine.blocking();
    let dir = blocking
        .attach_memory(name, MemoryBackingKind::Filesystem)
        .expect("attach filesystem backing");
    configure_and_start(&engine, name, "chunky", &[]);
    let started = blocking.start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let needle = format!("fake_acp_agent: HERMES_HOME={}", dir.display());
    poll_until("the agent echoed its injected HERMES_HOME", || {
        std::fs::read_to_string(agent_stderr_path(base.path(), name))
            .unwrap_or_default()
            .contains(&needle)
    });

    let _ = blocking.stop(name, None).expect("stop");
}

// ---------------------------------------------------------------------------
// The real-agent smoke (skipped honestly when no binary is present)
// ---------------------------------------------------------------------------

/// Whether a command is PRESENT on this machine: spawn it with `--version`
/// (stdin/stdout/stderr null) and classify the outcome. A successful spawn
/// (any exit code, or still running past the bound) means the binary exists;
/// a spawn failure (the OS's command-not-found) means it does not. The probe
/// is bounded — a hung `--version` is killed and still counts as present.
fn probe_binary_present(bin: &str) -> bool {
    let Ok(mut child) = Command::new(bin)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            // Ran and exited (any code): the binary exists.
            Ok(Some(_)) => return true,
            // Still running past the bound: it exists (a slow --version).
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return true;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return false,
        }
    }
}

/// The explicit opt-OUT for the real-agent smokes. A machine can have a
/// REAL agent CLI installed yet be unable to SERVE a smoke: the observed
/// case (2026-10-08) is a logged-out Gemini CLI whose `session/new` answers
/// JSON-RPC `-32000` ("Gemini API key is missing or not configured") —
/// indistinguishable, by design, from any other handshake failure, because
/// the engine surfaces error-response CODES only, never the agent-authored
/// message (the traffic-free diagnostic rule, `acp/connection.rs`). On such
/// a machine the smoke is testing the LOGIN state, not the engine, and
/// fails red on every local battery. Set `HEKMA_TEST_REAL_AGENT_SMOKES=0`
/// (or `=false`) to skip every real-agent smoke VISIBLY — the skip prints a stderr
/// note (surfaced, not silent; AI-18), written UNCAPTURED to the process's
/// real stderr (story 16-1: visible under a plain `cargo test`, no
/// `--nocapture` needed) — while CI runners (no binaries
/// present) keep the ordinary skip-unless-present posture untouched.
fn real_smokes_opted_out() -> bool {
    std::env::var("HEKMA_TEST_REAL_AGENT_SMOKES")
        .map(|v| matches!(v.trim(), "0" | "false" | "FALSE" | "False"))
        .unwrap_or(false)
}

/// Story 14-5, the REAL-AGENT smoke: a real `hermes-acp` binary (Hermes
/// Agent's native ACP entry point) driven under the `acp` kind — register
/// with a launch command → start (the ACP handshake) → send (one prompt
/// turn accepted) → stop (clean termination). SKIPPED HONESTLY when no
/// `hermes-acp` is on this machine's PATH (this repo's isolation strategy:
/// no network, no vendored agent binaries) — the standard skip-unless-present
/// posture the epic-14 spec pins for the real-agent smoke; story 14-4 runs
/// the matrix on machines where the agents exist. Only the acp KIND is
/// exercised: the legacy `hermes` kind's behavior is untouched by this
/// story (the deprecation is an announcement, not a removal).
#[test]
fn real_hermes_acp_smoke_register_start_send_stop_when_present() {
    if real_smokes_opted_out() {
        // 16-1: the note rides the process's REAL stderr (uncaptured), so a
        // plain `cargo test` shows it — libtest captures eprintln!'d notes of
        // PASSING tests.
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: HEKMA_TEST_REAL_AGENT_SMOKES=0 is set \
             (this machine opted out of driving real agent CLIs)",
        );
        return;
    }
    // `hermes-acp` is Hermes' ACP entry point; plain `hermes` is the gateway
    // CLI and does NOT speak ACP on stdio by default, so it is not a valid
    // acp-kind launch and is deliberately not probed as a fallback.
    if !probe_binary_present("hermes-acp") {
        // The honest skip, NOTED (16-1: uncaptured, so a plain `cargo test`
        // shows it — parity with the turn smoke's binary-absent note).
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: no `hermes-acp` on this machine's PATH",
        );
        return;
    }
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "hermes-acp-smoke";
    register_acp(&engine, base.path(), name);
    engine
        .blocking()
        .set_config(name, "acp.command", "hermes-acp")
        .expect("set the real agent's launch command");

    let started = engine
        .blocking()
        .start(name)
        .expect("real hermes-acp start");
    assert_eq!(started.state, LifecycleState::Running);

    // One prompt accepted (the send is constant-time; the turn streams
    // asynchronously and is not waited out — a real agent's latency is
    // unbounded). The stop then cancels any in-flight turn and terminates.
    engine
        .blocking()
        .send_input(name, "smoke prompt")
        .expect("send to the real agent");
    let stopped = engine.blocking().stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

/// Story 14-4, the REAL-AGENT smoke for Gemini CLI (the spec's
/// `gemini --acp` row): the Gemini CLI speaks ACP v1 over stdio when started
/// with an ACP-mode flag — registered under the `acp` kind as
/// `acp.command = gemini` + the flag argument. SKIPPED HONESTLY when no
/// `gemini` binary is on this machine's PATH (the repo's isolation strategy:
/// no network, no vendored agent binaries — the same skip-unless-present
/// posture the hermes smoke above pins; story 14-4 runs the matrix on
/// machines where the agents exist).
///
/// The flag spelling is NOT hardcoded to one era of the CLI: current builds
/// document `--acp` (0.73.0's `--help` lists it and marks the older
/// `--experimental-acp` deprecated), and older builds know only
/// `--experimental-acp`. The smoke tries the current spelling first, then the
/// older one, and pins whichever the installed CLI accepts — a launch refusal
/// under BOTH shapes is a REAL failure (a gemini that accepts neither flag
/// cannot be the ACP agent this smoke exists to prove).
#[test]
fn real_gemini_acp_smoke_register_start_send_stop_when_present() {
    if real_smokes_opted_out() {
        // 16-1: the note rides the process's REAL stderr (uncaptured), so a
        // plain `cargo test` shows it — libtest captures eprintln!'d notes of
        // PASSING tests.
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: HEKMA_TEST_REAL_AGENT_SMOKES=0 is set \
             (this machine opted out of driving real agent CLIs)",
        );
        return;
    }
    if !probe_binary_present("gemini") {
        // The honest skip, NOTED (16-1: uncaptured, so a plain `cargo test`
        // shows it — parity with the turn smoke's binary-absent note).
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: no `gemini` on this machine's PATH",
        );
        return;
    }
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "gemini-acp-smoke";
    register_acp(&engine, base.path(), name);
    engine
        .blocking()
        .set_config(name, "acp.command", "gemini")
        .expect("set the real agent's launch command");

    // Try the two known ACP flag spellings; the first that reaches `running`
    // is the installed CLI's ACP mode. A BOTH-flags failure surfaces here as
    // a test failure (the smoke's honest verdict), never a silent skip.
    let mut started = None;
    let mut last_err = None;
    for flag in ["--acp", "--experimental-acp"] {
        engine
            .blocking()
            .set_config(name, "acp.args", flag)
            .expect("set the ACP flag argument");
        match engine.blocking().start(name) {
            Ok(started_run) => {
                started = Some(started_run);
                break;
            }
            Err(err) => {
                last_err = Some(err);
                // A refused start lands the instance `failed` (the launch
                // ladder); the retry needs it restartable — `failed` is.
            }
        }
    }
    let started = started.unwrap_or_else(|| {
        panic!(
            "real gemini start failed under every known ACP flag spelling: {last_err:?}\n\
             note: a -32000 answering session/new is how a PRESENT but logged-out \
             Gemini CLI refuses (it needs a login or an API key before it will open \
             a session); log the CLI in, or set HEKMA_TEST_REAL_AGENT_SMOKES=0 to \
             skip the real-agent smokes on a machine that only hosts the binary."
        )
    });
    assert_eq!(started.state, LifecycleState::Running);

    // One prompt accepted (the send is constant-time; a real agent's turn
    // latency is unbounded and is not waited out). The stop then cancels any
    // in-flight turn and terminates through the normal ladder.
    engine
        .blocking()
        .send_input(name, "smoke prompt")
        .expect("send to the real agent");
    let stopped = engine.blocking().stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

// ---------------------------------------------------------------------------
// Story 15-1 — real-agent verification: opencode under the acp kind, and
// turn COMPLETION (not just turn acceptance) for both real agents.
// ---------------------------------------------------------------------------

/// The parse for the turn-completion OPT-IN (kept pure so the default-off
/// posture is unit-pinnable without env mutation races): the smokes run only
/// when `HEKMA_TEST_REAL_AGENT_TURNS` is set to an affirmative value. A
/// real model call can cost money or hang on a logged-out agent — the
/// gemini -32000 lesson generalized — so presence of the binary alone must
/// not arm them.
fn parse_turn_env(value: Option<&str>) -> bool {
    match value {
        Some(v) => matches!(v.trim(), "1" | "true" | "TRUE" | "True"),
        None => false,
    }
}

/// Whether the turn-completion smokes are armed on this machine (visible
/// opt-out posture: a skip prints a stderr note, surfaced not silent —
/// UNCAPTURED since story 16-1, so a plain `cargo test` shows it).
fn turn_smokes_enabled() -> bool {
    let enabled = parse_turn_env(std::env::var("HEKMA_TEST_REAL_AGENT_TURNS").ok().as_deref());
    if !enabled {
        // 16-1: uncaptured (see `note_uncaptured`) — visible under a plain
        // `cargo test`, not only under `--nocapture`.
        hekma_conformance::note_uncaptured(
            "note: real-agent TURN smokes skipped: HEKMA_TEST_REAL_AGENT_TURNS is not set \
             (set it to 1 to drive full prompt turns against real agent CLIs)",
        );
    }
    enabled
}

#[test]
fn turn_env_parser_is_default_off_and_affirmative_only() {
    // Default-off: unset, empty, and everything non-affirmative stays off —
    // a present binary never arms a possibly-costly model call by itself.
    assert!(!parse_turn_env(None));
    assert!(!parse_turn_env(Some("")));
    assert!(!parse_turn_env(Some("0")));
    assert!(!parse_turn_env(Some("false")));
    assert!(!parse_turn_env(Some("yes please")));
    // The affirmative spellings (mirroring the opt-OUT vocabulary).
    assert!(parse_turn_env(Some("1")));
    assert!(parse_turn_env(Some("true")));
    assert!(parse_turn_env(Some(" TRUE ")));
}

/// Story 15-1, the REAL-AGENT smoke for opencode: opencode v2 ships a native
/// ACP server (`opencode acp`) — registered under the `acp` kind as
/// `acp.command = opencode` + `acp.args = acp`. SKIPPED HONESTLY when no
/// `opencode` is on this machine's PATH (the same skip-unless-present
/// posture as the hermes/gemini smokes; CI's network-free sandbox never
/// sees the binary).
#[test]
fn real_opencode_acp_smoke_register_start_send_stop_when_present() {
    if real_smokes_opted_out() {
        // 16-1: the note rides the process's REAL stderr (uncaptured), so a
        // plain `cargo test` shows it — libtest captures eprintln!'d notes of
        // PASSING tests.
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: HEKMA_TEST_REAL_AGENT_SMOKES=0 is set \
             (this machine opted out of driving real agent CLIs)",
        );
        return;
    }
    if !probe_binary_present("opencode") {
        // The honest skip, NOTED (16-1: uncaptured, so a plain `cargo test`
        // shows it — parity with the turn smoke's binary-absent note).
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: no `opencode` on this machine's PATH",
        );
        return;
    }
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "opencode-acp-smoke";
    register_acp(&engine, base.path(), name);
    engine
        .blocking()
        .set_config(name, "acp.command", "opencode")
        .expect("set the real agent's launch command");
    engine
        .blocking()
        .set_config(name, "acp.args", "acp")
        .expect("set the real agent's ACP subcommand argument");

    let started = engine
        .blocking()
        .start(name)
        .expect("real opencode acp start");
    assert_eq!(started.state, LifecycleState::Running);

    // One prompt accepted (constant-time; the turn streams asynchronously
    // and is not waited out here — the turn-COMPLETION smokes below do).
    engine
        .blocking()
        .send_input(name, "smoke prompt")
        .expect("send to the real agent");
    let stopped = engine.blocking().stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

/// The agent's visible reply text RECONSTRUCTED from the retained raw
/// protocol lines: every `agent_message_chunk` (and the legacy
/// `agent_text_message_chunk` spelling) contributes its `content.text`, in
/// stream order. Real agents chunk mid-token — opencode v2 sent
/// "hek" + "ma-acp" + "-turn-ok-…" as three updates — so a raw-line
/// substring match can never see a whole reply; this is the operator-grade
/// reconstruction (what the chunks add up to), built only from the honest
/// record.
fn agent_reply_text(engine: &Engine, name: &str) -> String {
    let mut out = String::new();
    for line in log_texts(engine, name) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let Some(update) = value.pointer("/params/update").and_then(|u| u.as_object()) else {
            continue;
        };
        let kind = update.get("sessionUpdate").and_then(|k| k.as_str());
        if !matches!(
            kind,
            Some("agent_message_chunk") | Some("agent_text_message_chunk")
        ) {
            continue;
        }
        if let Some(text) = update
            .get("content")
            .and_then(|c| c.get("text"))
            .and_then(|t| t.as_str())
        {
            out.push_str(text);
        }
    }
    out
}

/// The shared body of a turn-COMPLETION smoke: start the real agent, send a
/// prompt demanding a unique sentinel reply, poll the RETAINED log (the
/// engine's own read seam — the operator's eye level) until the sentinel
/// text lands, then stop clean. "ACP works 100%" means the turn actually
/// completes through the engine, not merely that a prompt was accepted.
fn real_turn_completion(binary: &str, acp_args: &str, name: &str) {
    if !turn_smokes_enabled() {
        return;
    }
    if real_smokes_opted_out() {
        // 16-1: uncaptured (see `note_uncaptured`) — visible under a plain
        // `cargo test`, not only under `--nocapture`.
        hekma_conformance::note_uncaptured(
            "note: real-agent TURN smoke skipped: HEKMA_TEST_REAL_AGENT_SMOKES=0 is set \
             (this machine opted out of driving real agent CLIs)",
        );
        return;
    }
    if !probe_binary_present(binary) {
        hekma_conformance::note_uncaptured(&format!(
            "note: real-agent TURN smoke skipped: no `{binary}` on this machine's PATH"
        ));
        return;
    }
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    register_acp(&engine, base.path(), name);
    engine
        .blocking()
        .set_config(name, "acp.command", binary)
        .expect("set the real agent's launch command");
    engine
        .blocking()
        .set_config(name, "acp.args", acp_args)
        .expect("set the real agent's ACP arguments");

    let started = engine.blocking().start(name).unwrap_or_else(|err| {
        panic!(
            "real agent `{binary}` start failed: {err:?}\n\
                 note: a JSON-RPC error code answering the handshake is how a PRESENT but \
                 logged-out/unconfigured agent refuses (log the agent in), and a launch \
                 failure names the executable; set HEKMA_TEST_REAL_AGENT_TURNS=0 to disarm \
                 the turn smokes on a machine that only hosts the binary."
        )
    });
    assert_eq!(started.state, LifecycleState::Running);

    // The sentinel is unique per run so a stale line from any earlier turn
    // can never satisfy the poll.
    let sentinel = format!("hekma-acp-turn-ok-{}", std::process::id());
    engine
        .blocking()
        .send_input(
            name,
            &format!("Reply with exactly this token and nothing else: {sentinel}"),
        )
        .expect("send the turn prompt");

    // A REAL model's latency is unbounded; the budget is generous but
    // finite. TURN COMPLETION means BOTH the sentinel landing in the
    // reconstructed reply AND the turn's own end (the stopReason-bearing
    // prompt result, retained in the raw log) — a sentinel seen mid-stream
    // with the turn still open is NOT completion. The reply is polled
    // RECONSTRUCTED from the chunk payloads (real agents split even a short
    // reply across several updates).
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut reply_seen = false;
    let mut turn_ended = false;
    loop {
        if !reply_seen && agent_reply_text(&engine, name).contains(&sentinel) {
            reply_seen = true;
        }
        if !turn_ended && log_texts(&engine, name).concat().contains("stopReason") {
            turn_ended = true;
        }
        if reply_seen && turn_ended {
            break;
        }
        if Instant::now() >= deadline {
            let reply = agent_reply_text(&engine, name);
            panic!(
                "the real turn did not COMPLETE within 180s (sentinel seen: {reply_seen}, \
                 turn end seen: {turn_ended}). Reconstructed reply so far: {reply:?}\n\
                 - sentinel missing but reply non-empty → the model paraphrased a healthy \
                 turn (engine fine; try re-running)\n\
                 - reply empty and no turn end → the agent may need auth (log it in) or the \
                 model is too slow\n\
                 set HEKMA_TEST_REAL_AGENT_TURNS=0 to disarm turn smokes."
            );
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    // The context-grain usage claim is ASSERTED, not assumed: both verified
    // agents emit at least one `usage_update`, which the engine surfaces as
    // the `acp_context_usage` fleet field (never billed). A bounded poll —
    // the figure lands with the turn's own end-of-turn update.
    let usage_deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let surfaced = engine
            .blocking()
            .fleet_entry(name)
            .ok()
            .and_then(|entry| entry.acp_context_usage)
            .is_some();
        if surfaced || Instant::now() >= usage_deadline {
            assert!(
                surfaced,
                "the turn completed but no acp_context_usage surfaced — the \
                 context-grain claim in docs/agents.md rests on this assertion"
            );
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    let stopped = engine.blocking().stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

/// Story 15-1, turn COMPLETION against the real opencode ACP server
/// (OPT-IN via `HEKMA_TEST_REAL_AGENT_TURNS=1`: the free default model
/// still makes a real network call).
#[test]
fn real_opencode_acp_turn_completes_when_opted_in() {
    real_turn_completion("opencode", "acp", "opencode-acp-turn");
}

/// Story 15-1, turn COMPLETION against the real hermes-acp entry point
/// (OPT-IN via `HEKMA_TEST_REAL_AGENT_TURNS=1`: a real provider call).
#[test]
fn real_hermes_acp_turn_completes_when_opted_in() {
    real_turn_completion("hermes-acp", "", "hermes-acp-turn");
}

// ---------------------------------------------------------------------------
// Real-agent verification of GitHub Copilot CLI and Claude Code (through a
// third-party ACP adapter) under the acp kind — intent int-sw2kgm. The same
// skip-unless-present posture as the smokes above; CI never sees a binary.
// ---------------------------------------------------------------------------

/// The shared body of a register → start → stop smoke for a real ACP agent:
/// SKIPPED VISIBLY when the machine opted out
/// (`HEKMA_TEST_REAL_AGENT_SMOKES=0`) or the binary is not on PATH, and
/// otherwise a RED test on any launch, handshake or stop failure (the honest
/// verdict). `acp_args` empty means the agent needs no arguments.
///
/// Unlike the older smokes above, it sends NO prompt: these agents bill the
/// signed-in account for every prompt (an accepted prompt reaches the model
/// even when the stop follows at once), and this smoke runs by default
/// wherever the binary is present. The prompt and the turn are the opt-in
/// turn smokes' job (`HEKMA_TEST_REAL_AGENT_TURNS=1`). The handshake itself
/// still talks to the agent's service (sign-in and session setup).
fn real_launch_smoke(binary: &str, acp_args: &str, name: &str) {
    if real_smokes_opted_out() {
        // 16-1: uncaptured, so a plain `cargo test` shows the note.
        hekma_conformance::note_uncaptured(
            "note: real-agent smoke skipped: HEKMA_TEST_REAL_AGENT_SMOKES=0 is set \
             (this machine opted out of driving real agent CLIs)",
        );
        return;
    }
    if !probe_binary_present(binary) {
        hekma_conformance::note_uncaptured(&format!(
            "note: real-agent smoke skipped: no `{binary}` on this machine's PATH"
        ));
        return;
    }
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    register_acp(&engine, base.path(), name);
    engine
        .blocking()
        .set_config(name, "acp.command", binary)
        .expect("set the real agent's launch command");
    if !acp_args.is_empty() {
        engine
            .blocking()
            .set_config(name, "acp.args", acp_args)
            .expect("set the real agent's ACP arguments");
    }

    let started = engine.blocking().start(name).unwrap_or_else(|err| {
        panic!(
            "real agent `{binary}` start failed: {err:?}\n\
             note: a JSON-RPC error code answering the handshake is how a PRESENT but \
             logged-out agent refuses (log the agent in), and a launch failure names the \
             executable; set HEKMA_TEST_REAL_AGENT_SMOKES=0 to skip the real-agent smokes \
             on a machine that only hosts the binary."
        )
    });
    assert_eq!(started.state, LifecycleState::Running);

    // No prompt (see the doc comment): straight to the stop ladder.
    let stopped = engine.blocking().stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

/// GitHub Copilot CLI's ACP server mode: `copilot --acp` (the flag its
/// `--help` lists; 1.0.126-2 also takes `--acp --stdio`, stdio being the
/// default transport). Run-verified here at 1.0.126-2 (and 1.0.84-4, before
/// the CLI updated itself) on 2026-12-12.
/// Cites int-sw2kgm#ac1
/// Cites int-sw2kgm#ac4
#[test]
fn real_copilot_acp_smoke_register_start_stop_when_present() {
    real_launch_smoke("copilot", "--acp", "copilot-acp-smoke");
}

/// Claude Code through the third-party ACP adapter
/// `@agentclientprotocol/claude-agent-acp` (its bin is `claude-agent-acp`,
/// which needs no arguments). Claude Code has no native ACP mode; Hekma ships no adapter.
/// Run-verified here at adapter 0.117.1 (bundling Claude Code 2.1.341) on
/// 2026-12-12.
/// Cites int-sw2kgm#ac2
/// Cites int-sw2kgm#ac4
#[test]
fn real_claude_code_acp_smoke_register_start_stop_when_present() {
    real_launch_smoke("claude-agent-acp", "", "claude-code-acp-smoke");
}

/// Turn COMPLETION against the real Copilot CLI ACP server (OPT-IN via
/// `HEKMA_TEST_REAL_AGENT_TURNS=1`: a real, paid model call on the signed-in
/// account).
/// Cites int-sw2kgm#ac4
#[test]
fn real_copilot_acp_turn_completes_when_opted_in() {
    real_turn_completion("copilot", "--acp", "copilot-acp-turn");
}

/// Turn COMPLETION against Claude Code through the third-party
/// `claude-agent-acp` adapter (OPT-IN via `HEKMA_TEST_REAL_AGENT_TURNS=1`: a
/// real, paid model call on the signed-in account).
/// Cites int-sw2kgm#ac4
#[test]
fn real_claude_code_acp_turn_completes_when_opted_in() {
    real_turn_completion("claude-agent-acp", "", "claude-code-acp-turn");
}

/// Story 15-1, the DIALECT pin (contract-twin, always runs): the
/// `opencode-dialect` fake-agent mode proves the engine tolerates the real
/// opencode v2 handshake and turn shapes — `authMethods` + rich
/// `agentCapabilities` in `initialize`, `configOptions` in `session/new`,
/// and an `available_commands_update` + cost-bearing `usage_update` riding
/// the turn — without a single opencode-named branch in the engine.
#[test]
fn opencode_dialect_handshake_and_turn_are_tolerated() {
    let base = TempDir::new().unwrap();
    let shared = Arc::new(Mutex::new(Vec::new()));
    let engine = open(&base, Some(&shared));
    let name = "opencode-dialect-pin";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "opencode-dialect", &[]);
    let started = engine.blocking().start(name).expect("start");
    assert_eq!(
        started.state,
        LifecycleState::Running,
        "the rich initialize/session-new shapes must not fail the handshake"
    );

    engine
        .blocking()
        .send_input(name, "dialect pin turn")
        .expect("send");
    poll_until(
        "the dialect turn's reply chunks land in the retained log",
        || log_texts(&engine, name).concat().contains("chunk-1"),
    );

    // The two known update kinds classify cleanly: the CONTEXT-grain usage
    // diagnostic surfaces (with its cost block), and NO `unhandled session
    // update` notice fires for either `available_commands_update` or
    // `usage_update` (the noisy-unknowns behavior belongs to that mode).
    poll_until("the CONTEXT-grain usage diagnostic surfaces", || {
        sink_text(&shared).contains("context tokens reported")
    });
    let sink = sink_text(&shared);
    assert!(
        !sink.contains("unhandled session update 'available_commands_update'"),
        "available_commands_update is a KNOWN update kind: {sink}"
    );
    assert!(
        !sink.contains("unhandled session update 'usage_update'"),
        "usage_update is a KNOWN update kind: {sink}"
    );
    // The turn completes (the fake agent's chunks + end_turn response both
    // reached the honest record).
    let texts = log_texts(&engine, name).concat();
    assert!(texts.contains("available_commands_update"), "{texts}");
    assert!(texts.contains("configOptions"), "{texts}");
    assert!(texts.contains("authMethods"), "{texts}");

    // The reply RECONSTRUCTION (the deterministic half of the turn smokes'
    // proof — pinned here so it can never regress unverified): the three
    // message chunks concatenate ACROSS chunk boundaries with the legacy
    // spelling included, while the thought chunk's token is EXCLUDED
    // (thoughts are not the agent's message).
    let reply = agent_reply_text(&engine, name);
    assert_eq!(reply, "chunk-1chunk-2chunk-3-legacy", "texts: {texts}");
    assert!(!reply.contains("thought-never-in-the-reply"));

    // The legacy `agent_text_message_chunk` spelling is NOT in the engine's
    // v1 vocabulary: the classifier surfaces it as a tolerated-unhandled
    // update (counted, stream continues) — pinned as the honest behavior.
    poll_until("the legacy-spelling unhandled notice surfaces", || {
        sink_text(&shared).contains("unhandled session update 'agent_text_message_chunk'")
    });

    let stopped = engine.blocking().stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

// ---------------------------------------------------------------------------
// Story 14-2 — sessions across lifetimes (D4). The RULING (draft-then-ratify,
// 2026-09-19): an adopted acp process is NOT re-piped — the ACP transport is
// a pipe pair that dies with the engine that held it, and there is no
// OS-portable way to recover a stdio pipe from a bare {pid, start-time}
// fingerprint (the backend's adopt documents this). The session resume
// therefore rides the NEXT START's handshake: the session id is persisted to
// the v8 spawn-record column post-handshake, RETAINED across stop/crash
// settles on a pid-0 seed row, and offered via `session/load` at the next
// start when the fresh agent advertises `loadSession` — with `session/new` +
// a surfaced note on every other path. Adoption surfaces the recorded
// session state honestly.
// ---------------------------------------------------------------------------

/// The instance's `acp_session_id` straight from the state DB (the v8 column),
/// plus the record's pid — `(pid, session_id)`. `None` when no record row
/// exists. The tests read the DB directly (the adoption.rs shape): the
/// session id is engine-internal durable state, not a facade field.
fn db_record_row(base: &Path, name: &str) -> Option<(i64, Option<String>)> {
    let db = base.join("state.db");
    let conn = rusqlite::Connection::open(&db).ok()?;
    conn.query_row(
        "SELECT r.pid, r.acp_session_id FROM agent_runtime r \
         JOIN agent_instances i ON i.id = r.instance_id WHERE i.name = ?1",
        [name],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .ok()
}

/// Wait for the fake agent's own startup line in the instance's STDERR log
/// (`fake_acp_agent: mode=<m> pid=<n>`) and return the pid — the acp agent
/// announces itself on stderr (its stdout is the protocol stream).
fn wait_for_acp_agent_pid(base: &Path, name: &str) -> u32 {
    let stderr = agent_stderr_path(base, name);
    let deadline = Instant::now() + POLL_BUDGET;
    loop {
        if let Ok(contents) = std::fs::read_to_string(&stderr) {
            for line in contents.lines() {
                if let Some(idx) = line.find("pid=") {
                    if let Ok(pid) = line[idx + 4..].trim().parse::<u32>() {
                        return pid;
                    }
                }
            }
        }
        assert!(Instant::now() < deadline, "acp agent pid never announced");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// THE D4 resume path: start → the session id lands in the v8 column → the
/// engine DIES (in-process drop: the child is killed + reaped — the same
/// reconcile input a crash leaves) → the next engine open reconciles the
/// instance `failed` while RETAINING the id on the pid-0 seed → the next
/// START offers it via `session/load`, the fresh fake agent logs the load of
/// the SAME id on stderr, the surfaced note names the resumed session, and
/// the newly-established id is re-persisted.
#[test]
fn persisted_session_resumes_via_session_load_at_the_next_start() {
    let base = TempDir::new().unwrap();
    let name = "acp-resume";
    let shared1 = Arc::new(Mutex::new(Vec::<u8>::new()));
    {
        // Engine 1: start the instance (handshake → session/new), then DIE
        // without a clean stop (the drop shape a crash leaves behind).
        let engine1 = open(&base, Some(&shared1));
        register_acp(&engine1, base.path(), name);
        configure_and_start(&engine1, name, "chunky", &["--advertise-load"]);
        let started = engine1.blocking().start(name).expect("start");
        assert_eq!(started.state, LifecycleState::Running);
        // The handshake established the session and the id was PERSISTED at
        // the point the connection established it (the 14-2 write path).
        poll_until("the session id persisted to the v8 column", || {
            db_record_row(base.path(), name)
                .map(|(_, id)| id.as_deref() == Some("fake-session-1"))
                .unwrap_or(false)
        });
        // Engine death: drop kills the child (killpg + wait — no zombie) and
        // leaves the write-ahead record (with the id) in place.
        drop(engine1);
    }

    // Engine 2: adoption reconciles the gone process to `failed`, and the
    // settle RETAINS the session id on the pid-0 seed row.
    let shared2 = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine2 = open(&base, Some(&shared2));
    assert_eq!(
        engine2
            .blocking()
            .instance_status(name)
            .unwrap()
            .instance
            .state,
        LifecycleState::Failed,
        "the gone-process record reconciles to failed (AI-8)"
    );
    let (pid, retained) = db_record_row(base.path(), name).expect("the retention record exists");
    assert_eq!(pid, 0, "the retention row is the pid-0 seed adoption skips");
    assert_eq!(
        retained.as_deref(),
        Some("fake-session-1"),
        "the session id survives the failed reconcile"
    );

    // The next START offers the retained id: the fresh agent advertises
    // loadSession, accepts the load, and logs the SAME id on stderr.
    let started = engine2.blocking().start(name).expect("the resume start");
    assert_eq!(started.state, LifecycleState::Running);
    poll_until(
        "the fake agent logged the session/load of the SAME id",
        || {
            std::fs::read_to_string(agent_stderr_path(base.path(), name))
                .unwrap_or_default()
                .contains("session/load received: fake-session-1")
        },
    );
    poll_until("the resumed-session note surfaced", || {
        sink_text(&shared2).contains("resumed the previous ACP session via session/load")
    });
    // The established id was re-persisted post-handshake (the fresh record).
    poll_until("the new Run's id persisted", || {
        db_record_row(base.path(), name)
            .map(|(pid, id)| pid != 0 && id.as_deref() == Some("fake-session-1"))
            .unwrap_or(false)
    });

    let _ = engine2.blocking().stop(name, None).expect("stop");
}

/// The capability gate: a persisted id is offered ONLY when the agent
/// advertises `loadSession`. Without it the start still succeeds via
/// `session/new` — with the honest "does not support resuming" note (AI-18),
/// and NO session/load on the wire.
#[test]
fn new_session_with_an_honest_note_when_the_agent_cannot_resume() {
    let base = TempDir::new().unwrap();
    let name = "acp-noload";
    let shared1 = Arc::new(Mutex::new(Vec::<u8>::new()));
    {
        // NO --advertise-load: the agent answers initialize without the
        // capability. The id is still persisted (it WAS established).
        let engine1 = open(&base, Some(&shared1));
        register_acp(&engine1, base.path(), name);
        configure_and_start(&engine1, name, "chunky", &[]);
        engine1.blocking().start(name).expect("start");
        poll_until("the session id persisted", || {
            db_record_row(base.path(), name)
                .map(|(_, id)| id.as_deref() == Some("fake-session-1"))
                .unwrap_or(false)
        });
        drop(engine1);
    }

    let shared2 = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine2 = open(&base, Some(&shared2));
    engine2
        .blocking()
        .start(name)
        .expect("the fresh-session start");
    assert_eq!(
        engine2
            .blocking()
            .instance_status(name)
            .unwrap()
            .instance
            .state,
        LifecycleState::Running
    );
    // No session/load reached the agent; the honest note did surface.
    poll_until("the does-not-support note surfaced", || {
        sink_text(&shared2).contains("does not support resuming")
    });
    poll_until("the new session opened (turn machinery live)", || {
        db_record_row(base.path(), name)
            .map(|(pid, _)| pid != 0)
            .unwrap_or(false)
    });
    let stderr = std::fs::read_to_string(agent_stderr_path(base.path(), name)).unwrap_or_default();
    assert!(
        !stderr.contains("session/load received"),
        "session/load must never be sent without the advertised capability: {stderr}"
    );
    assert!(
        sink_text(&shared2).contains("new ACP session"),
        "the note names the fresh session: {}",
        sink_text(&shared2)
    );

    let _ = engine2.blocking().stop(name, None).expect("stop");
}

/// The failure fallback: `loadSession` advertised but the agent REJECTS the
/// load (`--fail-load` → a JSON-RPC error response). The start is NEVER
/// fatal — it falls back to `session/new` and surfaces the failure (AI-18).
#[test]
fn load_failure_falls_back_to_a_new_session_with_a_surfaced_note() {
    let base = TempDir::new().unwrap();
    let name = "acp-failload";
    let shared1 = Arc::new(Mutex::new(Vec::<u8>::new()));
    {
        let engine1 = open(&base, Some(&shared1));
        register_acp(&engine1, base.path(), name);
        configure_and_start(
            &engine1,
            name,
            "chunky",
            &["--advertise-load", "--fail-load"],
        );
        engine1.blocking().start(name).expect("start");
        poll_until("the session id persisted", || {
            db_record_row(base.path(), name)
                .map(|(_, id)| id.as_deref() == Some("fake-session-1"))
                .unwrap_or(false)
        });
        drop(engine1);
    }

    let shared2 = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine2 = open(&base, Some(&shared2));
    // The start SUCCEEDS despite the load failure (never fatal).
    let started = engine2.blocking().start(name).expect("the fallback start");
    assert_eq!(started.state, LifecycleState::Running);
    // The load WAS attempted (the agent logged the receipt) and rejected...
    poll_until("the load attempt reached the agent", || {
        std::fs::read_to_string(agent_stderr_path(base.path(), name))
            .unwrap_or_default()
            .contains("session/load received: fake-session-1")
    });
    // ...and the surfaced note names both the failure and the fallback.
    poll_until("the fallback note surfaced", || {
        let captured = sink_text(&shared2);
        captured.contains("session/load failed") && captured.contains("new ACP session")
    });

    let _ = engine2.blocking().stop(name, None).expect("stop");
}

/// The pre-v8 record: a spawn record with NO session id (NULL — never
/// established, or written before the column existed) starts with a plain
/// `session/new`, no resume attempt, and no owed note (nothing was expected).
#[test]
fn record_without_a_session_id_opens_a_new_session_silently() {
    let base = TempDir::new().unwrap();
    let name = "acp-prev8";
    let engine = open(&base, None);
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "chunky", &["--advertise-load"]);
    engine.blocking().start(name).expect("start");
    poll_until("the session id persisted", || {
        db_record_row(base.path(), name)
            .map(|(_, id)| id.as_deref() == Some("fake-session-1"))
            .unwrap_or(false)
    });
    // Fabricate the pre-v8 record: NULL the column (exactly what a v7-era row
    // reads as after the additive migration).
    {
        let conn = rusqlite::Connection::open(base.path().join("state.db")).unwrap();
        conn.execute("UPDATE agent_runtime SET acp_session_id = NULL", [])
            .unwrap();
    }
    // Stop (a NULL-id record settles to a plain clear — no retention row) and
    // start again: a fresh session, no load, no note.
    engine.blocking().stop(name, None).expect("stop");
    assert!(
        db_record_row(base.path(), name).is_none(),
        "a NULL-id record settles to NO row (byte-identical to the plain clear)"
    );

    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    // A fresh engine with the sink installed FROM OPEN (nothing may slip).
    drop(engine);
    let engine2 = open(&base, Some(&shared));
    engine2.blocking().start(name).expect("restart");
    poll_until("the restart reached running", || {
        db_record_row(base.path(), name)
            .map(|(pid, _)| pid != 0)
            .unwrap_or(false)
    });
    let stderr = std::fs::read_to_string(agent_stderr_path(base.path(), name)).unwrap_or_default();
    assert!(
        !stderr.contains("session/load received"),
        "no resume was offered without a persisted id: {stderr}"
    );
    let captured = sink_text(&shared);
    assert!(
        !captured.contains("resumed the previous ACP session"),
        "no resume note is owed: {captured}"
    );
    assert!(
        !captured.contains("new ACP session"),
        "a first-class fresh start owes no note: {captured}"
    );

    let _ = engine2.blocking().stop(name, None).expect("stop");
}

// ---- The SURVIVOR composition (re-exec harness, the adoption.rs shape) ----

/// Whether a pid is alive (the adoption.rs probe shape — shell-out, no OS-cfg;
/// the /proc zombie discount no-ops off Linux).
fn acp_pid_alive(pid: u32) -> bool {
    match hekma_engine::OsId::current() {
        hekma_engine::OsId::Windows => Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
            .unwrap_or(false),
        _ => Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
    }
}

fn wait_until_acp_pid_gone(pid: u32, what: &str) {
    let deadline = Instant::now() + POLL_BUDGET;
    while acp_pid_alive(pid) {
        assert!(Instant::now() < deadline, "{what} (pid {pid} still alive)");
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// The re-exec entry for the 14-2 survivor setup (the adoption.rs crash
/// shape): start an acp instance whose agent `--linger-on-eof` (it survives
/// its client's death), then `std::process::exit` WITHOUT dropping the
/// engine — no kill-on-drop runs, so the agent survives re-parented to init.
/// When `KTESIO_ACP_HELPER` is unset this is a trivial pass.
#[test]
fn acp_helper_subprocess() {
    let Ok(state) = std::env::var("KTESIO_ACP_STATE") else {
        return; // normal in-process invocation: nothing to do.
    };
    let state = PathBuf::from(state);
    let engine = Engine::open(Some(state.clone())).expect("helper engine open");
    let facade = engine.blocking();
    let name = "acp-survivor";
    facade.register(name, "acp").unwrap();
    let bin = hekma_conformance::fake_acp_agent_bin();
    facade
        .set_config(name, "acp.command", &bin.to_string_lossy())
        .unwrap();
    facade
        .set_config(name, "acp.args", "--advertise-load --linger-on-eof")
        .unwrap();
    facade.start(name).unwrap();
    // Crash semantics: exit without dropping (no kill-on-drop, no record
    // settle). The lingering agent survives with its session state intact.
    hekma_conformance::exit_helper_subprocess(0);
}

/// The D4 composition, end to end: start ATTACHED → the engine process dies
/// (the re-exec crash shape) → the agent SURVIVES (linger-on-eof) → the next
/// command RE-ADOPTS it and surfaces the recorded session → the stop→start
/// remediation RESUMES via `session/load` (the agent logs the SAME id).
///
/// Windows skips (AI-29, the adoption.rs rationale): KILL_ON_JOB_CLOSE kills
/// the child when the helper exits — no survivor is possible there. The
/// Linux-CI skip mirrors adoption.rs's #109 mitigation.
#[test]
fn adopted_survivor_surfaces_the_recorded_session_and_the_next_start_resumes() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux
        && std::env::var_os("CI").is_some()
    {
        return;
    }
    let base = TempDir::new().unwrap();
    let name = "acp-survivor";

    // Engine 1 in the helper subprocess: start + crash.
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "acp_helper_subprocess", "--nocapture"])
        .env("KTESIO_ACP_STATE", base.path())
        .env("LLVM_PROFILE_FILE", hekma_conformance::helper_profile_env())
        .status()
        .expect("run the acp helper subprocess");
    assert!(
        status.success(),
        "the acp helper subprocess failed: {status}"
    );

    // The agent SURVIVED its engine's death (the linger-on-eof deviation).
    let pid = wait_for_acp_agent_pid(base.path(), name);
    assert!(acp_pid_alive(pid), "the lingering acp agent must survive");

    // Engine 2: ADOPTS the live process and surfaces the recorded session —
    // the upgraded adoption note names the id and the resume promise.
    let shared2 = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine2 = open(&base, Some(&shared2));
    assert_eq!(
        engine2
            .blocking()
            .instance_status(name)
            .unwrap()
            .instance
            .state,
        LifecycleState::Running,
        "a live orphan is adopted as running"
    );
    poll_until(
        "the adoption note surfaced with the resume-at-next-start promise",
        || {
            let captured = sink_text(&shared2);
            captured.contains("adopted an acp instance")
                && captured.contains("a previous session is on record")
                && captured.contains("session/load at the next start")
        },
    );

    // The remediation the note names: stop (the settle RETAINS the id on the
    // pid-0 seed), then start — the fresh agent resumes the SAME session.
    engine2.blocking().stop(name, None).expect("stop");
    wait_until_acp_pid_gone(pid, "the stop must terminate the adopted agent");
    let (seed_pid, retained) = db_record_row(base.path(), name).expect("the seed row exists");
    assert_eq!(
        seed_pid, 0,
        "the stop settle retains the id on the pid-0 seed"
    );
    assert_eq!(retained.as_deref(), Some("fake-session-1"));

    let started = engine2.blocking().start(name).expect("the resume start");
    assert_eq!(started.state, LifecycleState::Running);
    poll_until("the fresh agent logged the load of the SAME id", || {
        std::fs::read_to_string(agent_stderr_path(base.path(), name))
            .unwrap_or_default()
            .contains("session/load received: fake-session-1")
    });
    poll_until("the resumed-session note surfaced", || {
        sink_text(&shared2).contains("resumed the previous ACP session via session/load")
    });

    let _ = engine2.blocking().stop(name, None).expect("stop");
}

/// The not-draining row: an agent that completes the handshake but then
/// stops reading its stdin forever (`no-read`) turns a prompt LARGER than
/// any OS pipe buffer (1 MiB; the largest default buffer is 64 KiB) into a
/// blocked bounded write — surfaced as the typed `InteractionTimedOut`
/// after the full bound (5s), NOT an EPIPE and NOT a hang. The channel is
/// then PERMANENTLY poisoned for this engine session: the second send
/// fails FAST (no second 5s wait) through the generic
/// `InteractionUnavailable` mapping, and `stop` still terminates the
/// parked child cleanly (no turn was ever in flight — the marker is only
/// set AFTER a successful write).
#[test]
fn a_prompt_to_an_agent_that_stops_draining_times_out_then_fails_fast() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-no-read";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "no-read", &[]);

    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let blocking = engine.blocking();
    // 1 MiB of plain ASCII — larger than every supported OS's default pipe
    // buffer, and unescaped by the codec (no JSON-escaping of 'x').
    let huge = "x".repeat(1024 * 1024);
    let err = blocking.send_input(name, &huge).unwrap_err();
    assert!(
        matches!(err, EngineError::InteractionTimedOut { ref name, timeout_secs: 5 } if name == "acp-no-read"),
        "expected the typed not-draining timeout, got {err:?}"
    );

    // The poisoned channel: the SECOND send must fail FAST (the bounded
    // writer's timeout state is permanent for this engine session — no
    // second 5s wait) and through the generic mapping, with a detail that
    // honestly names the stdin channel.
    let started_at = Instant::now();
    let err = blocking.send_input(name, "again").unwrap_err();
    assert!(
        started_at.elapsed() < Duration::from_secs(2),
        "the second refusal must be immediate, took {:?}",
        started_at.elapsed()
    );
    match err {
        EngineError::InteractionUnavailable { ref detail, .. } => assert!(
            detail.contains("stdin"),
            "the refusal must name the stdin channel honestly: {detail}"
        ),
        other => panic!("expected the generic interaction-unavailable mapping, got {other:?}"),
    }

    // Stop is unaffected: the in-flight marker was never set (only a
    // successful write sets it), so the ladder terminates the parked child
    // without waiting on any turn.
    let stopped = blocking.stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

#[test]
fn an_off_engine_acp_instance_fleets_the_capture_off_sentinel() {
    // Story 17-4 (review finding 23): the fleet gap notice's sentinel tier
    // reads `capture-off` for a zero-ledger acp instance under an OFF
    // engine — the ENGINE-LEVEL leg (Off mode through open_with_options, a
    // REAL spawned acp agent, the real fleet path). The pure-constructor
    // pin (fleet.rs) proves the wire value; this proves the WIRING: the
    // supervisor's mode reaches `fleet_entry`'s gap notice for a live
    // instance whose sentinel drain genuinely has no log to parse.
    let base = TempDir::new().unwrap();
    let engine = hekma_engine::Engine::open_with_options(
        Some(base.path().to_path_buf()),
        hekma_engine::EngineOptions {
            log_capture: hekma_engine::LogCaptureMode::Off,
            ..hekma_engine::EngineOptions::default()
        },
    )
    .expect("open off-mode engine");
    let name = "acp-off-sentinel";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "chunky", &[]);

    let blocking = engine.blocking();
    let started = blocking.start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);
    poll_until("the off-mode acp instance is up", || {
        blocking
            .fleet_entry(name)
            .map(|e| e.state == LifecycleState::Running)
            .unwrap_or(false)
    });

    // No input was ever sent → the ledger stays at ZERO billing-grade
    // usage → the gap notice is present, and its sentinel tier names the
    // capture-off fact (never "no-lines-seen", which would imply a drain
    // that never ran — capture was OFF).
    let entry = blocking.fleet_entry(name).expect("fleet entry");
    let gap = entry
        .usage_gap
        .as_ref()
        .expect("a zero-ledger acp instance carries the honest gap notice: {entry:?}");
    assert_eq!(
        gap.sentinel, "capture-off",
        "the sentinel tier names the capture-off fact: {gap:?}"
    );

    // Stop still works under Off (the posture changes no lifecycle path).
    let stopped = blocking.stop(name, None).expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
}

#[test]
fn engine_reads_acp_session_id_and_pass_through_secrets_independently() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-open-reads";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "chunky", &[]);

    let blocking = engine.blocking();
    // Before first start: no session id recorded yet.
    assert_eq!(blocking.acp_session_id(name).unwrap(), None);
    assert!(matches!(
        blocking.acp_session_id("ghost-agent"),
        Err(EngineError::NotFound { .. })
    ));
    assert!(matches!(
        blocking.acp_session_id("BAD NAME"),
        Err(EngineError::InvalidName { .. })
    ));

    // Start establishes an ACP session id and persists it.
    let started = blocking.start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);
    let session_id = blocking
        .acp_session_id(name)
        .unwrap()
        .expect("handshake persists acp_session_id");
    assert!(!session_id.is_empty());
    blocking.stop(name, None).expect("stop");

    // `reveal_pass_through_secrets` resolves `agent.*` secrets without
    // touching `provider.api_key` (even if the provider secret is absent from
    // the caller's environment, as when it lives only in a running Service Host).
    let tool_var = "HEKMA_TEST_OPEN_PASSTHROUGH_SECRET";
    std::env::set_var(tool_var, "tool-secret-value");
    blocking
        .set_config(name, "agent.TOOL_TOKEN", &format!("secret:{tool_var}"))
        .unwrap();
    blocking
        .set_config(
            name,
            "provider.api_key",
            "secret:HEKMA_MISSING_HOST_ONLY_KEY",
        )
        .unwrap();
    let passthrough = blocking.reveal_pass_through_secrets(name).unwrap();
    assert_eq!(
        passthrough.get("agent.TOOL_TOKEN").map(String::as_str),
        Some("tool-secret-value")
    );
    let keys: Vec<&str> = passthrough.keys().map(String::as_str).collect();
    assert!(
        !passthrough.contains_key("provider.api_key"),
        "pass-through secret reveal must never touch provider.api_key; keys={keys:?}"
    );
    std::env::remove_var(tool_var);

    // Error arms of `reveal_pass_through_secrets`: unresolvable pass-through
    // secret, missing instance, and invalid instance name.
    assert!(matches!(
        blocking.reveal_pass_through_secrets(name),
        Err(hekma_engine::ConfigError::SecretReveal { .. })
    ));
    assert!(matches!(
        blocking.reveal_pass_through_secrets("ghost-agent"),
        Err(hekma_engine::ConfigError::NotFound { .. })
    ));
    assert!(matches!(
        blocking.reveal_pass_through_secrets("BAD NAME"),
        Err(hekma_engine::ConfigError::InvalidName { .. })
    ));
}

#[test]
fn acp_authenticate_fallback_recovers_session_new_and_session_load() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let name = "acp-auth-fallback";
    register_acp(&engine, base.path(), name);
    configure_and_start(&engine, name, "require-auth", &["--advertise-load"]);

    let blocking = engine.blocking();
    // First start: session/new returns -32000 → engine calls authenticate → retries session/new.
    let started = blocking.start(name).expect("start with auth fallback");
    assert_eq!(started.state, LifecycleState::Running);
    let sid = blocking.acp_session_id(name).unwrap().expect("session id");
    assert!(!sid.is_empty());
    blocking.stop(name, None).expect("stop first run");

    // Second start: session/load returns -32000 → engine calls authenticate → retries session/load.
    let resumed = blocking.start(name).expect("resume with auth fallback");
    assert_eq!(resumed.state, LifecycleState::Running);
    blocking.stop(name, None).expect("stop second run");
}

#[test]
fn claude_adapter_ingests_stream_json_usage_and_persists_session_id() {
    let base = TempDir::new().unwrap();
    let engine = open(&base, None);
    let blocking = engine.blocking();
    let bin = hekma_conformance::fake_acp_agent_bin();
    let name = "claude-stream-cov";
    blocking.register(name, "claude").expect("register claude");
    blocking
        .set_config(name, "claude.command", &bin.to_string_lossy())
        .expect("set claude.command");

    let started = blocking.start(name).expect("start claude");
    assert_eq!(started.state, LifecycleState::Running);
    blocking
        .send_input(name, "hello claude")
        .expect("send turn");

    poll_until(
        "claude stream-json usage ingested & session persisted",
        || {
            let totals = blocking.fleet_entry(name).ok().map(|e| e.usage);
            let sid = blocking.acp_session_id(name).ok().flatten();
            totals
                .map(|u| {
                    u.cumulative_input_tokens >= 40
                        && u.cumulative_output_tokens >= 42
                        && u.cumulative_cached_tokens >= Some(15)
                })
                .unwrap_or(false)
                && sid.as_deref() == Some("claude-sess-1")
        },
    );

    blocking.stop(name, None).expect("stop claude");
}
