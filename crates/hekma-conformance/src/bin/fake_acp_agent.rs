//! `fake_acp_agent` — a tiny, scriptable ACP v1 agent for the transport
//! tests (story 14-1, spine AD-19; story 14-4 extends it).
//!
//! A DEV/TEST artifact: the engine's `acp_lifecycle` integration tests point
//! an instance's `acp.command` at this binary, so the supervisor drives a
//! REAL subprocess through the JSON-RPC-over-stdio handshake, prompt turns,
//! permission denials, and the stop ladder. It is pure `std` with NO
//! OS-conditional code (the OS-cfg CI gate applies to `hekma-conformance`
//! too), and its STDOUT IS PURE ACP (ndJSON, one message per line) — every
//! diagnostic the binary itself needs goes to stderr, never stdout.
//!
//! ## Protocol behavior (all modes)
//!
//! On startup the agent waits for the client's `initialize` request and
//! echoes `protocolVersion` 1 (the tolerated set) with default agent
//! capabilities (`loadSession` advertised only when `--advertise-load` is
//! passed — the flag story 14-2 will exercise). It answers `session/new`
//! with a fixed `sessionId` (`fake-session-1`). It then loops reading
//! ndJSON requests from stdin until EOF, responding to `session/prompt`.
//!
//! ## Prompt behavior (selected by `--mode <mode>`)
//!
//! * `chunky` (DEFAULT) — for each `session/prompt`, emit 3
//!   `session/update` notifications (`agent_message_chunk` with a numbered
//!   text chunk), then the prompt response `{"stopReason": "end_turn"}`.
//!   This is the happy-path transport proof.
//! * `version-counter` — the `initialize` response counters with
//!   `protocolVersion` 2 (outside the tolerated set {1}), then exits: the
//!   engine must refuse the start with a surfaced, traffic-free refusal.
//! * `error-initialize` / `bare-initialize` — the handshake-fault family,
//!   initialize half: the `initialize` answer is respectively a JSON-RPC
//!   ERROR object (code `-32000`, the logged-out-CLI shape) or a VALID
//!   result with NO `protocolVersion`; the agent exits right after. The
//!   engine must refuse the start naming the method and the reason
//!   (traffic-free), and land the instance `failed`.
//! * `error-session-new` / `bare-session-new` — the handshake-fault
//!   family, session half: `initialize` succeeds, then the `session/new`
//!   answer is respectively a JSON-RPC ERROR object or a valid result with
//!   NO `sessionId`; the agent exits right after. Same refusal surface.
//! * `malformed-line` — after the initialize response, emit ONE non-JSON
//!   line on stdout, then behave exactly like `chunky`: the engine must
//!   surface + skip the malformed line and the stream must continue (the
//!   turn still completes).
//! * `in-flight` — like `chunky`, but DELAYS the prompt response by
//!   `--delay-ms` (default 5000): the turn stays in flight long enough for
//!   a test to attempt a second prompt (the typed in-flight refusal) or a
//!   stop (the `session/cancel` + termination ladder).
//! * `permission-request` — for each `session/prompt`, first send the
//!   client a `session/request_permission` REQUEST (options include a
//!   `reject_once` denial) and read the response; then emit the chunks +
//!   `end_turn`. The engine must answer DENIED and surface one diagnostic;
//!   the turn proceeds to completion so the test can observe both facts.
//! * `noisy-updates` — for each `session/prompt`, the turn's chunks are
//!   wrapped in a deliberately NOISY envelope: a blank framing line before
//!   and after the chunk sequence, plus `session/update` notifications
//!   carrying UNKNOWN `sessionUpdate` discriminators (a future-protocol
//!   addition shape). The engine must skip the blank lines without a
//!   malformed-line diagnostic, count + surface each unknown discriminator
//!   (never fatal), and still complete the turn (`end_turn`).
//! * `exit-on-prompt` — answers `initialize` + `session/new` cleanly, then
//!   on the FIRST `session/prompt` prints nothing and EXITS the process
//!   (stdout closes mid-turn). The engine's reader must surface the Ended
//!   notice, fail any still-registered waiter with the stream-ended error,
//!   clear the in-flight turn marker, and the reaper must land the instance
//!   `failed` with a crashed cause (restart policy `never`).
//! * `garbage-on-prompt` — the NON-UTF-8 sibling of `exit-on-prompt`: the
//!   same clean handshake, but on the FIRST `session/prompt` the agent
//!   writes RAW INVALID-UTF-8 BYTES to stdout and exits. A 0xFF start byte
//!   cannot begin any valid sequence, so the engine's reader `read_line`
//!   FAILS with an io error instead of observing a clean EOF — the Ended
//!   notice must name the READ failure (not the end-of-stream wording),
//!   the still-pending prompt waiter is failed by the same teardown
//!   courtesy, and the reaper lands the instance `failed` (restart policy
//!   `never`).
//! * `no-read` — completes the handshake normally (initialize answered,
//!   `session/new` forwarded), then the process STOPS DRAINING its stdin
//!   forever: the defect model for a stuck agent whose input pipe fills.
//!   A prompt larger than the OS pipe buffer blocks the engine's bounded
//!   writer past its timeout — the honest "not draining" surface — without
//!   ever closing the pipe (an exit would turn the block into an EPIPE,
//!   a different failure).
//!
//! ## Story 14-3 modes (the metering tiers)
//!
//! * `usage-update` — for each `session/prompt`, first emit ONE
//!   `session/update` carrying a `usage_update` (CONTEXT-grain:
//!   `used`/`size` + the optional `cost` block) before the chunks. The
//!   engine must surface it as CONTEXT usage (diagnostic + the
//!   `acp_context_usage` show/fleet field) and mint NOTHING into the
//!   billing ledger.
//! * `sentinel-stderr` — for each `session/prompt`, write ONE
//!   `KTESIO_USAGE {json}` line to STDERR (sequence 0,1,… per turn) before
//!   the chunks. An acp instance's stdout is the protocol stream, so its
//!   self-reported sentinel channel is stderr — the engine's stderr
//!   sentinel drain must land each line in the billing ledger
//!   (input/output tokens). The line carries the OPTIONAL `cached_tokens`
//!   field too (story 14-6's shape; a subset of the input count under the
//!   INPUT-INCLUSIVE invariant) — the HERMES-SHAPED sentinel a cooperative
//!   `hermes-acp` would emit, so story 14-5's parity proof covers the full
//!   billing vocabulary the `hermes` kind's stdout sentinel has carried
//!   since 14-6.
//! * `observed-call` — for each `session/prompt`, make ONE real
//!   OpenAI-compatible POST to `$OPENAI_BASE_URL/chat/completions` (the
//!   env the engine injects when the instance opts into the observed
//!   channel) and consume the response, then the chunks. The loopback
//!   forward listener must parse the fixed `usage` into the billing
//!   ledger, tagged `engine-observed`.
//!
//! Coverage note: like `fake_agent`, this binary only ever runs as a
//! SPAWNED SUBPROCESS (a tarpaulin-instrumented parent can never record its
//! lines), so it is excluded from coverage — its behavior is proven by the
//! spawning tests.

//! ## Story 15-1 modes (the real-agent dialect pins)
//!
//! * `opencode-dialect` — the handshake + turn shapes observed against the
//!   REAL opencode v2 ACP server (`opencode acp`, v2.0.28, 2026-10-16):
//!   the `initialize` response carries `authMethods` and a RICH
//!   `agentCapabilities` object (`mcpCapabilities`, `promptCapabilities`,
//!   `sessionCapabilities`, `_meta`) alongside the tolerated
//!   `protocolVersion`; the `session/new` response carries `configOptions`
//!   alongside the `sessionId`; and the turn rides an
//!   `available_commands_update` plus a `usage_update` WITH a `cost` block
//!   before the message chunks. The engine must tolerate every extra
//!   sibling field (handshake still succeeds), classify both known update
//!   kinds (no `unhandled` notice for either), surface the CONTEXT-grain
//!   usage, and still complete the turn. No engine branch ever names
//!   opencode — this mode exists so the TOLERANCE contract stays pinned
//!   against a scripted twin of a real dialect.

//! ## Story 14-2 modes (sessions across lifetimes, D4)
//!
//! * `--advertise-load` — the `initialize` response advertises
//!   `agentCapabilities.loadSession: true` (the gate the engine must honor
//!   before ever sending `session/load`).
//! * `session/load` handler (all modes) — answers the engine's
//!   `session/load` with the resumed session id (`fake-session-1`), logging
//!   receipt to STDERR (`fake_acp_agent: session/load received: <id>` — the
//!   observation channel the tests poll via `agent-stderr.log`). With
//!   `--fail-load`, the handler instead answers with a JSON-RPC ERROR (code
//!   -32000, "session not found"), pinning the engine's fallback-to-
//!   `session/new` + surfaced-note path.
//! * `--linger-on-eof` — on stdin EOF the agent does NOT exit (the default:
//!   an ACP agent whose client is gone exits, which is exactly why a REAL
//!   acp child rarely survives its engine); it parks, so the process
//!   SURVIVES the spawning engine's death for the adoption test to re-hold.

use std::io::{BufRead, Write};
use std::time::Duration;

/// The fixed session id every `session/new` response carries.
const SESSION_ID: &str = "fake-session-1";

/// The ACP protocol version the agent speaks (the tolerated set {1});
/// `version-counter` counters with this instead.
const PROTOCOL_VERSION: i64 = 1;
const COUNTERED_VERSION: i64 = 2;

/// One ndJSON line to stdout, flushed (the agent's half of the framing
/// purity: one message, one line, always flushed so the engine's reader
/// sees it immediately).
#[cfg(not(tarpaulin_include))]
fn emit(value: &serde_json::Value) {
    let mut stdout = std::io::stdout();
    let _ = writeln!(stdout, "{value}");
    let _ = stdout.flush();
}

/// One ndJSON REQUEST/RESPONSE/NOTIFICATION builder — thin `json!` wrappers
/// keep every call site one line.
#[cfg(not(tarpaulin_include))]
fn response(id: u64, result: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

#[cfg(not(tarpaulin_include))]
fn notification(method: &str, params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "jsonrpc": "2.0", "method": method, "params": params })
}

#[cfg(not(tarpaulin_include))]
fn request(id: u64, method: &str, params: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

/// The `session/update` notification for one numbered message chunk.
#[cfg(not(tarpaulin_include))]
fn message_chunk(n: usize) -> serde_json::Value {
    notification(
        "session/update",
        serde_json::json!({
            "sessionId": SESSION_ID,
            "update": {
                "sessionUpdate": "agent_message_chunk",
                "content": { "type": "text", "text": format!("chunk-{n}") },
            },
        }),
    )
}

/// Emit the chunky turn body: three message chunks then `end_turn`.
#[cfg(not(tarpaulin_include))]
fn emit_chunks() {
    for n in 1..=3 {
        emit(&message_chunk(n));
    }
}

/// The `noisy-updates` turn body: the chunk sequence wrapped in blank
/// framing lines and interleave UNKNOWN `sessionUpdate` discriminators —
/// the tolerance envelope. Blank lines must be skipped silently (they are
/// not malformed); unknown discriminators must be counted + surfaced (never
/// fatal); the turn still reaches `end_turn`.
#[cfg(not(tarpaulin_include))]
fn emit_noisy_envelope() {
    let mut stdout = std::io::stdout();
    let _ = writeln!(stdout); // blank framing line BEFORE the chunks
    let _ = stdout.flush();
    emit(&unknown_update("future_feature_update"));
    emit(&message_chunk(1));
    emit(&unknown_update("user_idle_state"));
    let _ = writeln!(stdout); // a blank line BETWEEN updates
    let _ = stdout.flush();
    emit(&message_chunk(2));
    emit(&message_chunk(3));
    emit(&unknown_update("context_compaction"));
    let _ = writeln!(stdout); // blank framing line AFTER the chunks
    let _ = stdout.flush();
}

/// One `session/update` notification carrying an UNKNOWN discriminator —
/// the future-protocol-addition shape the tolerant parser must classify as
/// `Unhandled` (counted + surfaced, never fatal).
#[cfg(not(tarpaulin_include))]
fn unknown_update(discriminator: &str) -> serde_json::Value {
    notification(
        "session/update",
        serde_json::json!({
            "sessionId": SESSION_ID,
            "update": {
                "sessionUpdate": discriminator,
                "sample": "payload-shape-the-engine-does-not-know",
            },
        }),
    )
}

/// The `available_commands_update` notification for one turn (story 15-1):
/// the real opencode v2 shape — the agent's slash-command roster riding the
/// ordinary update stream. A KNOWN update kind the engine classifies (never
/// an `unhandled` notice) and deliberately does not echo as its own line.
#[cfg(not(tarpaulin_include))]
fn available_commands_update() -> serde_json::Value {
    notification(
        "session/update",
        serde_json::json!({
            "sessionId": SESSION_ID,
            "update": {
                "sessionUpdate": "available_commands_update",
                "availableCommands": [
                    { "name": "init", "description": "guided AGENTS.md setup" },
                    { "name": "compact", "description": "Compact the session" }
                ],
            },
        }),
    )
}

/// One `agent_thought_chunk` (story 15-1): the (extended-)thinking stream a
/// real agent interleaves with its visible reply. The classifier knows the
/// kind; the reply RECONSTRUCTION must exclude it (thoughts are not the
/// agent's message), which the dialect pin asserts via the thought's
/// distinctive never-in-the-reply token.
#[cfg(not(tarpaulin_include))]
fn thought_chunk() -> serde_json::Value {
    notification(
        "session/update",
        serde_json::json!({
            "sessionId": SESSION_ID,
            "update": {
                "sessionUpdate": "agent_thought_chunk",
                "content": { "type": "text", "text": "thought-never-in-the-reply" },
            },
        }),
    )
}

/// One LEGACY-spelling message chunk (`agent_text_message_chunk`, story
/// 15-1): the pre-rename ACP vocabulary a real agent may still emit. The
/// engine classifies the legacy name, and the reply reconstruction
/// concatenates it — pinned by its distinctive suffix.
#[cfg(not(tarpaulin_include))]
fn legacy_text_chunk() -> serde_json::Value {
    notification(
        "session/update",
        serde_json::json!({
            "sessionId": SESSION_ID,
            "update": {
                "sessionUpdate": "agent_text_message_chunk",
                "content": { "type": "text", "text": "-legacy" },
            },
        }),
    )
}

/// The `usage_update` notification for one turn (story 14-3, T1): the
/// CONTEXT-grain figure — a fixed `used`/`size` plus the optional
/// agent-reported cost block, so the engine's surfacing (diagnostic + the
/// `acp_context_usage` field) is observable with and without the cost.
#[cfg(not(tarpaulin_include))]
fn usage_update() -> serde_json::Value {
    notification(
        "session/update",
        serde_json::json!({
            "sessionId": SESSION_ID,
            "update": {
                "sessionUpdate": "usage_update",
                "used": 1200,
                "size": 200000,
                "cost": { "amount": 0.0034, "currency": "USD" },
            },
        }),
    )
}

/// One `KTESIO_USAGE {json}` line to STDERR (story 14-3, T3): the acp kind's
/// self-reported sentinel channel. Pure `std`, `sequence` stamped by the
/// caller (per-turn monotonic), token counts FIXED so the ledger total is an
/// exact-match assertion (K turns × 40 in / 20 out). Story 14-5 (parity):
/// the line carries the optional `cached_tokens` subset (25 of the 40 input
/// — the INPUT-INCLUSIVE invariant) so the stderr sentinel proof covers the
/// FULL billing vocabulary (in/out/cached) the `hermes` kind's stdout
/// sentinel has carried since story 14-6; an acp cooperative agent's line
/// must meter identically.
#[cfg(not(tarpaulin_include))]
fn emit_stderr_sentinel(sequence: u64) {
    eprintln!("KTESIO_USAGE {{\"sequence\":{sequence},\"input_tokens\":40,\"output_tokens\":20,\"cached_tokens\":25}}");
}

/// ONE OpenAI-compatible POST to the injected base URL (story 14-3, T2): the
/// observed-call mode's model traffic for the shared metering proxy to
/// intercept. The base URL carries a Run-route path
/// (`http://127.0.0.1:<port>/_hekma/runs/<run id>`) that a conforming agent
/// KEEPS — the endpoint path appends to it (the concatenating behaviour the
/// docs pin). Pure `std` (a blocking `TcpStream`), bounded reads, no
/// dependency; a failed call is noted on stderr and the turn continues (the
/// engine's ledger simply stays empty — the honest gap).
#[cfg(not(tarpaulin_include))]
fn post_one_observed_call(base_url: &str) {
    // Parse `http://127.0.0.1:<port>[/<route path>]` into host:port + path.
    let Some(rest) = base_url.strip_prefix("http://") else {
        eprintln!("fake_acp_agent: unsupported base URL shape: {base_url}");
        return;
    };
    let (authority, route) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, String::new()),
    };
    let route = route.trim_end_matches('/').to_string();
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port),
        None => (authority, "80"),
    };
    let body = r#"{"model":"fake-acp","messages":[{"role":"user","content":"hi"}]}"#;
    let request = format!(
        "POST {route}/chat/completions HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: \
         application/json\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{body}",
        len = body.len(),
    );
    let Ok(port) = port.parse::<u16>() else {
        eprintln!("fake_acp_agent: unsupported base URL port: {base_url}");
        return;
    };
    let outcome = std::net::TcpStream::connect((host, port)).and_then(|mut stream| {
        use std::io::Read;
        stream.write_all(request.as_bytes())?;
        let mut response = String::new();
        // Bounded read: the stub answers a fixed body and closes.
        let _ = stream.take(64 * 1024).read_to_string(&mut response);
        Ok(response)
    });
    match outcome {
        Ok(response) if response.contains("chat.completion") || response.contains("chatcmpl") => {}
        Ok(response) => {
            eprintln!(
                "fake_acp_agent: observed call answered unexpectedly ({} bytes)",
                response.len()
            );
        }
        Err(err) => {
            eprintln!("fake_acp_agent: observed call failed: {err}");
        }
    }
}

#[cfg(not(tarpaulin_include))]
fn main() {
    use std::sync::mpsc;

    // Parse the script: `--mode <mode>`, `--delay-ms <ms>`, `--advertise-load`,
    // `--fail-load`, `--linger-on-eof`.
    let mut mode = "chunky".to_string();
    let mut delay = Duration::from_secs(5);
    let mut advertise_load = false;
    let mut fail_load = false;
    let mut linger_on_eof = false;
    let mut claude_stream = false;
    let mut dump_env: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mode" => {
                if let Some(m) = args.next() {
                    mode = m;
                }
            }
            "--output-format" => {
                if let Some(fmt) = args.next() {
                    if fmt == "stream-json" {
                        claude_stream = true;
                    }
                }
            }
            "--delay-ms" => {
                if let Some(ms) = args.next().and_then(|s| s.parse::<u64>().ok()) {
                    delay = Duration::from_millis(ms);
                }
            }
            "--dump-env" => {
                dump_env = args.next();
            }
            "--advertise-load" => advertise_load = true,
            "--fail-load" => fail_load = true,
            "--linger-on-eof" => linger_on_eof = true,
            other => {
                // Unknown args are ignored (a manifest may pass extra tokens).
                let _ = other;
            }
        }
    }
    if let Some(path) = dump_env.or_else(|| std::env::var("FAKE_ACP_DUMP_ENV").ok()) {
        let mut out = String::new();
        for (key, value) in std::env::vars() {
            out.push_str(&format!("env={key}={value}\n"));
        }
        let _ = std::fs::write(path, out);
    }
    eprintln!("fake_acp_agent: mode={mode} pid={}", std::process::id());
    // Story 14-5 (HERMES_HOME-under-acp delivery proof): echo the memory-home
    // env the engine injected, so the spawning test can prove the managed
    // Memory Backing dir reached THIS process. A separate line (the `pid=`
    // startup line above must stay pid-terminated — the tests parse it), and
    // printed ONLY when set: an unbacked acp instance receives no
    // HERMES_HOME at all (the documented fallback), so its stderr stays
    // free of the fact.
    if let Ok(home) = std::env::var("HERMES_HOME") {
        eprintln!("fake_acp_agent: HERMES_HOME={home}");
    }

    if claude_stream {
        let mut stdout = std::io::stdout();
        let _ = writeln!(
            stdout,
            r#"{{"type":"system","subtype":"init","session_id":"claude-sess-1","model":"claude-sonnet-4-6"}}"#
        );
        let _ = stdout.flush();
        let stdin = std::io::stdin();
        let mut reader = std::io::BufReader::new(stdin.lock());
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let _ = writeln!(
                stdout,
                r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"claude reply"}}]}}}}"#
            );
            let _ = writeln!(
                stdout,
                r#"{{"type":"result","subtype":"success","session_id":"claude-sess-1","usage":{{"input_tokens":20,"cache_creation_input_tokens":5,"cache_read_input_tokens":15,"output_tokens":42}}}}"#
            );
            let _ = stdout.flush();
            line.clear();
        }
        return;
    }

    // A READER THREAD feeds parsed inbound messages to the main loop, so a
    // `session/cancel` is observed WHILE a turn's delay is running (a
    // single-threaded read loop would never see the cancel until the turn
    // finished — the exact hang the stop test would exercise).
    enum Inbound {
        Request {
            id: u64,
            method: String,
            /// The `params.sessionId`, when the request carried one (the
            /// `session/load` receipt log names the REQUESTED id, story 14-2).
            session_id: Option<String>,
        },
        Response {
            id: u64,
        },
        Cancelled,
        Eof,
    }
    let (tx, rx) = mpsc::channel::<Inbound>();
    let reader_mode = mode.clone();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut reader = std::io::BufReader::new(stdin.lock());
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => {
                    // Story 14-2: `--linger-on-eof` models the cooperative
                    // survivor — the process outlives its client's death
                    // (parking instead of exiting) so the adoption test can
                    // re-hold it and read the persisted session state. The
                    // DEFAULT (exit on EOF) is the real-agent behavior this
                    // deviation is deliberately against.
                    if linger_on_eof {
                        eprintln!("fake_acp_agent: stdin EOF; lingering (survivor mode)");
                        loop {
                            std::thread::sleep(Duration::from_secs(3600));
                        }
                    }
                    let _ = tx.send(Inbound::Eof);
                    break;
                }
                Ok(_) => {
                    let Ok(value) = serde_json::from_str::<serde_json::Value>(line.trim_end())
                    else {
                        continue;
                    };
                    if value.get("method").and_then(|m| m.as_str()) == Some("session/cancel") {
                        // An ACP agent aborts its in-flight turn on cancel.
                        // The reader thread wakes the instant the line
                        // arrives and hands the cancellation to the main
                        // loop, which ends the turn (`stopReason: cancelled`)
                        // and exits cooperatively — the graceful stage of the
                        // client's stop ladder then reaps an already-exited
                        // child on every OS. (The engine's unix stop maps a
                        // vanished group to success — ESRCH is pinned — and
                        // its reap-first ordering makes the old fear of a
                        // SIGTERM/zombie race unfounded; an earlier draft of
                        // this branch only LOGGED the cancel and never
                        // exited, which left the WINDOWS stop ladder polling
                        // its whole graceful window for an exit that never
                        // came: the stop test's 30s timeout.)
                        eprintln!("fake_acp_agent: session/cancel received");
                        let _ = tx.send(Inbound::Cancelled);
                        continue;
                    }
                    let id = value.get("id").and_then(|v| v.as_u64());
                    let method = value
                        .get("method")
                        .and_then(|m| m.as_str())
                        .map(str::to_string);
                    match (method, id) {
                        (Some(method), Some(id)) => {
                            let session_id = value
                                .get("params")
                                .and_then(|p| p.get("sessionId"))
                                .and_then(|s| s.as_str())
                                .map(str::to_string);
                            if reader_mode == "no-read" && method == "session/new" {
                                // The `no-read` defect model: the session is
                                // established (this line IS forwarded so the
                                // main loop answers it — the engine's
                                // handshake completes and `start` reports
                                // `running`), but the process then STOPS
                                // DRAINING its stdin — no thread ever reads
                                // the pipe again. The next prompt larger
                                // than the OS pipe buffer therefore blocks
                                // the engine's bounded writer for its full
                                // timeout: the honest "agent is not
                                // draining" surface. Parking forever (not
                                // exiting) is what makes it a NON-GRACEFUL
                                // stuck agent — an exit would close the pipe
                                // and turn the blocked write into an EPIPE.
                                let _ = tx.send(Inbound::Request {
                                    id,
                                    method,
                                    session_id,
                                });
                                eprintln!(
                                    "fake_acp_agent: no-read: parking after session/new; \
                                     stdin will not be drained again"
                                );
                                loop {
                                    std::thread::sleep(Duration::from_secs(3600));
                                }
                            }
                            let _ = tx.send(Inbound::Request {
                                id,
                                method,
                                session_id,
                            });
                        }
                        (None, Some(id)) => {
                            // A response to one of OUR requests (the
                            // permission denial reply).
                            let _ = tx.send(Inbound::Response { id });
                        }
                        _ => {}
                    }
                }
            }
        }
    });

    let mut next_agent_request_id: u64 = 1000;
    // The per-turn counter the sentinel-stderr mode stamps (a per-Run
    // monotonic sequence, the sentinel convention's dedup ordinal).
    let mut next_turn_sequence: u64 = 0;
    let mut authenticated = false;

    while let Ok(message) = rx.recv() {
        let Inbound::Request {
            id,
            method,
            session_id,
        } = message
        else {
            // Eof (or anything unaddressed): the client is gone — exit.
            break;
        };
        match (method.as_str(), id) {
            ("initialize", _) => {
                // Echo (or counter) the protocol version + the agent caps.
                let version = if mode == "version-counter" {
                    COUNTERED_VERSION
                } else {
                    PROTOCOL_VERSION
                };
                let mut agent_capabilities = serde_json::Map::new();
                if advertise_load {
                    agent_capabilities.insert("loadSession".to_string(), true.into());
                }
                let mut initialize_result = serde_json::json!({
                    "protocolVersion": version,
                    "agentCapabilities": agent_capabilities,
                });
                if mode == "error-initialize" || mode == "bare-initialize" {
                    // The handshake-fault family, initialize half: an agent
                    // that refuses the handshake itself. `error-initialize`
                    // answers with a JSON-RPC ERROR object — the logged-out-
                    // CLI shape observed with a real Gemini (`-32000`; the
                    // engine surfaces the CODE traffic-free) — while
                    // `bare-initialize` answers a VALID result that simply
                    // carries no `protocolVersion`. Both close the transport
                    // right after (the version-counter precedent): the
                    // engine will refuse the start, so lingering would only
                    // make the teardown wait on a parked child.
                    let mut stdout = std::io::stdout();
                    let line = if mode == "error-initialize" {
                        serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": { "code": -32000, "message": "not logged in" }
                        })
                    } else {
                        response(id, serde_json::json!({ "agentCapabilities": {} }))
                    };
                    let _ = writeln!(stdout, "{line}");
                    let _ = stdout.flush();
                    break;
                }
                if mode == "opencode-dialect" {
                    // Story 15-1: the real opencode v2 initialize shape —
                    // rich capabilities + an authMethods array riding
                    // ALONGSIDE the fields the handshake actually reads.
                    initialize_result["agentCapabilities"] = serde_json::json!({
                        "loadSession": advertise_load,
                        "mcpCapabilities": { "http": true, "sse": false },
                        "promptCapabilities": { "embeddedContext": true, "image": true },
                        "sessionCapabilities": {
                            "additionalDirectories": {}, "close": {}, "delete": {},
                            "fork": {}, "list": {}, "resume": {}
                        },
                        "_meta": { "fake/dialect": "opencode-dialect" }
                    });
                    initialize_result["authMethods"] = serde_json::json!([
                        { "id": "opencode", "description": "Run `opencode auth login`",
                          "isAuthenticated": false }
                    ]);
                }
                if mode == "require-auth" {
                    initialize_result["authMethods"] = serde_json::json!([
                        { "id": "oauth", "description": "Fake OAuth" }
                    ]);
                }
                emit(&response(id, initialize_result));
                if mode == "version-counter" {
                    // The engine will close the connection; exit promptly so
                    // the refusal test does not wait on a lingering child.
                    break;
                }
                if mode == "malformed-line" {
                    // ONE non-JSON line on stdout, then the normal protocol
                    // continues — the surfaced-and-skipped malformed line.
                    let mut stdout = std::io::stdout();
                    let _ = writeln!(stdout, "this is not json at all <EOF?>");
                    let _ = stdout.flush();
                }
            }
            ("authenticate", _) => {
                authenticated = true;
                emit(&response(id, serde_json::json!({ "authenticated": true })));
            }
            ("session/new", _) => {
                if mode == "require-auth" && !authenticated {
                    let mut stdout = std::io::stdout();
                    let _ = writeln!(
                        stdout,
                        r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32000,"message":"authentication required"}}}}"#
                    );
                    let _ = stdout.flush();
                    continue;
                }
                if mode == "error-session-new" || mode == "bare-session-new" {
                    // The handshake-fault family, session half: initialize
                    // succeeded, but the SESSION step refuses. `error-
                    // session-new` answers a JSON-RPC error (code -32000);
                    // `bare-session-new` answers a valid result with NO
                    // `sessionId`. Same close-after shape as the initialize
                    // half — the start is refused, so exit promptly.
                    let mut stdout = std::io::stdout();
                    let line = if mode == "error-session-new" {
                        serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": { "code": -32000, "message": "no session" }
                        })
                    } else {
                        response(id, serde_json::json!({ "mcpServers": [] }))
                    };
                    let _ = writeln!(stdout, "{line}");
                    let _ = stdout.flush();
                    break;
                }
                let mut new_result =
                    serde_json::json!({ "sessionId": SESSION_ID, "mcpServers": [] });
                if mode == "opencode-dialect" {
                    // Story 15-1: the real opencode v2 session/new shape —
                    // a configOptions array the engine must ignore while
                    // reading the sessionId sibling.
                    new_result["configOptions"] = serde_json::json!([
                        { "id": "model", "name": "Model", "category": "model",
                          "type": "select", "currentValue": "fake/free",
                          "options": [
                              { "value": "fake/free", "name": "Fake Free" },
                              { "value": "fake/paid", "name": "Fake Paid" }
                          ] }
                    ]);
                }
                emit(&response(id, new_result));
            }
            ("session/load", _) => {
                if mode == "require-auth" && !authenticated {
                    let mut stdout = std::io::stdout();
                    let _ = writeln!(
                        stdout,
                        r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32000,"message":"authentication required"}}}}"#
                    );
                    let _ = stdout.flush();
                    continue;
                }
                // Story 14-2: the resume request. Receipt is logged to STDERR
                // (stdout stays pure ACP) naming the REQUESTED session id, so
                // the tests can pin that the engine resumed THE SAME id it
                // persisted. The answer is the resumed session id — or, under
                // `--fail-load`, a JSON-RPC error (the engine must fall back
                // to `session/new` with a surfaced note, never fatal).
                eprintln!(
                    "fake_acp_agent: session/load received: {}",
                    session_id.as_deref().unwrap_or("<none>")
                );
                if fail_load {
                    let mut stdout = std::io::stdout();
                    let _ = writeln!(
                        stdout,
                        r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":-32000,"message":"session not found"}}}}"#
                    );
                    let _ = stdout.flush();
                } else {
                    emit(&response(
                        id,
                        serde_json::json!({ "sessionId": SESSION_ID }),
                    ));
                }
            }
            ("session/prompt", _) => {
                if mode == "exit-on-prompt" {
                    // Print nothing for the prompt and EXIT: stdout closes
                    // MID-TURN, the exact death shape a crashed agent
                    // produces. The engine's reader must surface the Ended
                    // notice, fail any still-registered waiter with the
                    // stream-ended error, clear the in-flight marker, and
                    // the reaper must land the instance `failed` (a restart
                    // policy of `never` keeps it down).
                    eprintln!("fake_acp_agent: exit-on-prompt: exiting without a response");
                    let _ = std::io::stdout().flush();
                    std::process::exit(7);
                }
                if mode == "garbage-on-prompt" {
                    // The NON-UTF-8 death shape: raw invalid bytes on the
                    // protocol stream instead of a response. The engine's
                    // reader `read_line` FAILS with an io error (InvalidData)
                    // — a DIFFERENT arm than `exit-on-prompt`'s clean EOF —
                    // so the Ended notice must name the read failure and the
                    // pending waiter is failed by the same teardown
                    // courtesy. The bytes: 0xFF and 0xFE can never start a
                    // valid UTF-8 sequence, and 0xC3 0x28 pairs a leader
                    // with a non-continuation byte — any one of them trips
                    // the validator; the trailing newline terminates the
                    // "line" so the error surfaces on this read, not the
                    // next. Exit right after: nothing further is readable.
                    eprintln!("fake_acp_agent: garbage-on-prompt: writing invalid UTF-8 instead of a response");
                    use std::io::Write;
                    let mut stdout = std::io::stdout();
                    let _ = stdout.write_all(&[0xFF, 0xFE, 0xC3, 0x28, b'\n']);
                    let _ = stdout.flush();
                    std::process::exit(6);
                }
                if mode == "permission-request" {
                    // Ask the CLIENT for permission (an agent→client request,
                    // method + id), then WAIT for the response before
                    // proceeding. The engine must answer denied (the
                    // reject_once option).
                    next_agent_request_id += 1;
                    let request_id = next_agent_request_id;
                    emit(&request(
                        request_id,
                        "session/request_permission",
                        serde_json::json!({
                            "sessionId": SESSION_ID,
                            "options": [
                                { "kind": "allow_once", "name": "Allow", "id": "allow" },
                                { "kind": "reject_once", "name": "Deny", "id": "deny" },
                            ],
                        }),
                    ));
                    // Bounded wait for the matching client response.
                    let mut answered = false;
                    let deadline = std::time::Instant::now() + Duration::from_secs(30);
                    while !answered {
                        match rx.recv_timeout(Duration::from_millis(50)) {
                            Ok(Inbound::Response { id: reply_id }) if reply_id == request_id => {
                                answered = true;
                            }
                            Ok(Inbound::Eof) => return,
                            Ok(_) => continue,
                            Err(mpsc::RecvTimeoutError::Timeout) => {
                                if std::time::Instant::now() >= deadline {
                                    eprintln!(
                                        "fake_acp_agent: timed out waiting for the \
                                         permission response"
                                    );
                                    break;
                                }
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    if !answered {
                        eprintln!("fake_acp_agent: did not receive a matching permission response");
                    }
                }
                if mode == "in-flight" {
                    // Keep the turn in flight for the delay so a test can
                    // attempt a second prompt or a stop against it. The wait
                    // is CANCELLABLE: a `session/cancel` arriving mid-delay
                    // (relayed by the reader thread) ends the turn the way a
                    // real ACP agent ends it — the prompt response carries
                    // `stopReason: "cancelled"` — and the process exits
                    // cooperatively, so the client's stop ladder reaps an
                    // already-exited child promptly on every OS.
                    let deadline = std::time::Instant::now() + delay;
                    let mut cancelled = false;
                    while std::time::Instant::now() < deadline {
                        match rx.recv_timeout(Duration::from_millis(50)) {
                            Ok(Inbound::Cancelled) => {
                                cancelled = true;
                                break;
                            }
                            Ok(Inbound::Eof) => return,
                            Ok(_) => continue,
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                    if cancelled {
                        emit(&response(
                            id,
                            serde_json::json!({ "stopReason": "cancelled" }),
                        ));
                        let _ = std::io::stdout().flush();
                        return;
                    }
                }
                // Story 14-3 tier modes, in turn order before the chunks.
                if mode == "usage-update" {
                    emit(&usage_update());
                }
                if mode == "observed-call" {
                    // The model traffic for the loopback listener to observe;
                    // the base URL arrives via the env the engine injected.
                    if let Ok(base_url) = std::env::var("OPENAI_BASE_URL") {
                        post_one_observed_call(&base_url);
                    } else {
                        eprintln!(
                            "fake_acp_agent: observed-call mode but OPENAI_BASE_URL is unset"
                        );
                    }
                }
                if mode == "sentinel-stderr" {
                    emit_stderr_sentinel(next_turn_sequence);
                    next_turn_sequence += 1;
                }
                if mode == "opencode-dialect" {
                    // Story 15-1: the real opencode v2 turn preamble — a
                    // slash-command roster change plus a CONTEXT-grain
                    // usage_update carrying a cost block (the exact shapes
                    // observed against `opencode acp` v2.0.28), then a
                    // thought chunk and — after the ordinary chunk sequence —
                    // ONE legacy-spelling text chunk, so the update
                    // classifier's thought/message discrimination and the
                    // reply reconstruction's legacy tolerance are both
                    // pinned deterministically (no real binary needed).
                    emit(&available_commands_update());
                    emit(&usage_update());
                    emit(&thought_chunk());
                }
                if mode == "noisy-updates" {
                    // The noisy envelope: blank framing lines around the
                    // chunk sequence, plus UNKNOWN `sessionUpdate`
                    // discriminators (the future-protocol-addition shape).
                    // The engine must skip the blanks without a
                    // malformed-line diagnostic, count + surface each
                    // unknown discriminator, and still reach `end_turn`.
                    emit_noisy_envelope();
                } else {
                    emit_chunks();
                    if mode == "opencode-dialect" {
                        // The legacy ACP spelling of the message chunk — a
                        // real-agent compatibility shape the reconstruction
                        // must still concatenate.
                        emit(&legacy_text_chunk());
                    }
                }
                emit(&response(
                    id,
                    serde_json::json!({ "stopReason": "end_turn" }),
                ));
            }
            _ => {
                // Unknown request from the client: nothing to answer here —
                // the fake agent only implements the pinned surface.
            }
        }
    }
}
