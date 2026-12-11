//! The shared Metering Proxy end to end (story 23-1): a real engine with
//! its proxy on an OS-picked loopback port, an upstream fake that records
//! every request it is sent, and raw HTTP/1.1 calls. Only the agent-pause
//! tests start a child process (the conformance `fake_agent`, which builds
//! and runs on every OS), so it all runs on every OS.
//!
//! Each test proves what reaches the upstream (and what never does), the
//! typed `proxy-wire v1` answers, attribution to the right Run, and the
//! usage that lands in that Run's ledger rows.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hekma_engine::{
    BindingSpec, BreachAction, CallView, CallsQuery, Engine, EngineOptions, LimitActor,
    ListRunsQuery, ListingView, MeteringProxyOptions, PolicyChange, PolicyLimits, RunLimitChange,
    RunLimits, RunSummary,
};
use tempfile::TempDir;

/// The completion every upstream answer carries: 10 in, 5 out.
const COMPLETION: &str = r#"{"id":"cmpl-1","object":"chat.completion","model":"gpt-demo","choices":[{"index":0,"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}"#;

/// One request as the upstream fake saw it.
#[derive(Clone, Debug)]
struct Seen {
    request_line: String,
    headers: Vec<(String, String)>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A loopback upstream that answers every request with [`COMPLETION`] and
/// records what it was sent.
struct Upstream {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
}

/// How the upstream fake answers.
#[derive(Clone, Copy)]
enum Reply {
    /// [`COMPLETION`] as JSON.
    Completion,
    /// A streamed completion whose final frame carries the usage.
    Sse,
    /// Headers promising more body than is sent, then a close.
    Truncated,
    /// [`COMPLETION`] after a pause.
    Slow(Duration),
    /// A completion padded to about this many bytes (its usage intact).
    Padded(usize),
}

const SSE: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n\
data: {\"choices\":[],\"usage\":{\"prompt_tokens\":7,\"completion_tokens\":3,\"total_tokens\":10}}\n\n\
data: [DONE]\n\n";

fn reply_bytes(reply: Reply) -> Vec<u8> {
    match reply {
        Reply::Completion | Reply::Slow(_) => format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{COMPLETION}",
            COMPLETION.len()
        )
        .into_bytes(),
        Reply::Sse => format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{SSE}",
            SSE.len()
        )
        .into_bytes(),
        Reply::Padded(len) => {
            let body = format!(
                r#"{{"model":"gpt-demo","pad":"{}","usage":{{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}}}"#,
                "x".repeat(len)
            );
            format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            )
            .into_bytes()
        }
        Reply::Truncated => b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
            content-length: 500\r\nconnection: close\r\n\r\n{\"partial\""
            .to_vec(),
    }
}

impl Upstream {
    fn start() -> Self {
        Self::start_with(Reply::Completion)
    }

    fn start_with(reply: Reply) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let record = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let record = Arc::clone(&record);
                std::thread::spawn(move || {
                    if let Some(request) = read_request(&mut stream) {
                        record.lock().unwrap().push(request);
                        if let Reply::Slow(pause) = reply {
                            std::thread::sleep(pause);
                        }
                        let _ = stream.write_all(&reply_bytes(reply));
                    }
                });
            }
        });
        Self { port, seen }
    }

    fn base(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    fn served(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

/// Read one request's head and its `content-length` body.
fn read_request(stream: &mut TcpStream) -> Option<Seen> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(index) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break index;
        }
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?.to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .collect();
    let length: usize = headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse().ok())
        .unwrap_or(0);
    let mut body = buffer[head_end + 4..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    Some(Seen {
        request_line,
        headers,
    })
}

/// One answer from the proxy.
#[derive(Debug)]
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("not JSON: {}", self.body))
    }

    /// The `proxy-wire v1` refusal's `error.type`.
    fn error_type(&self) -> String {
        let json = self.json();
        assert_eq!(json["error"]["proxy_wire"], "v1", "{}", self.body);
        json["error"]["type"].as_str().unwrap().to_string()
    }
}

/// Send one raw request line with `headers` and a JSON body; `None` sends
/// no body (a `GET`).
fn send(port: u16, request_line: &str, headers: &[(&str, &str)], body: Option<&str>) -> Answer {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut request = format!("{request_line}\r\nhost: 127.0.0.1:{port}\r\nconnection: close\r\n");
    for (key, value) in headers {
        request.push_str(&format!("{key}: {value}\r\n"));
    }
    if let Some(body) = body {
        request.push_str(&format!(
            "content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        ));
    } else {
        request.push_str("\r\n");
    }
    stream.write_all(request.as_bytes()).unwrap();
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap_or_else(|| panic!("no status line in: {text}"));
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .collect();
    Answer {
        status,
        headers,
        body: body.to_string(),
    }
}

const CHAT: &str = r#"{"model":"gpt-demo","messages":[{"role":"user","content":"hi"}]}"#;

fn post(port: u16, path: &str, headers: &[(&str, &str)]) -> Answer {
    send(port, &format!("POST {path} HTTP/1.1"), headers, Some(CHAT))
}

fn open(state: &TempDir, identity_headers: bool) -> (Engine, u16) {
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                // Story 21-8: `false` forces them off for this run (the
                // serve flag); `true` follows the stored setting (on).
                identity_headers: (!identity_headers).then_some(false),
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .expect("open with the proxy");
    let port = engine.metering_proxy().expect("the proxy runs").port;
    (engine, port)
}

fn bind(engine: &Engine, name: &str, prefix: &str, upstream: &str, labels: &[(&str, &str)]) {
    engine
        .blocking()
        .create_binding(BindingSpec {
            name: name.to_string(),
            prefix: prefix.to_string(),
            upstream: upstream.to_string(),
            labels: labels
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
            custodied_key: None,
            identity_headers: None,
        })
        .unwrap();
}

/// Every Run in the listing.
fn runs(engine: &Engine) -> Vec<RunSummary> {
    engine
        .blocking()
        .list_runs(ListRunsQuery {
            view: ListingView::All,
            limit: 0,
            ..ListRunsQuery::default()
        })
        .unwrap()
        .items
}

/// Poll until a Run with `identity` has `tokens` of input, returning it
/// (proxied usage commits within the writer's batch window).
fn wait_for_usage(engine: &Engine, identity: (&str, &str), input: u64) -> RunSummary {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let found = runs(engine).into_iter().find(|run| {
            run.identity
                .as_ref()
                .is_some_and(|(ns, id)| ns == identity.0 && id == identity.1)
        });
        if let Some(run) = &found {
            if run.usage.input_tokens >= input {
                return found.unwrap();
            }
        }
        assert!(
            Instant::now() < deadline,
            "no Run {identity:?} with {input} input tokens: {found:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_binding_call_is_forwarded_stripped_labelled_and_metered_once() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );

    let answer = post(
        port,
        "/openai/chat/completions?x=1",
        &[
            ("authorization", "Bearer sk-provider-key"),
            ("x-hekma-anything", "never-forwarded"),
        ],
    );
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.json()["usage"]["prompt_tokens"], 10);
    // No breach is latched, so no breach header.
    assert!(answer.header("x-hekma-breach").is_none());

    let served = upstream.served();
    assert_eq!(served.len(), 1);
    let seen = &served[0];
    // The prefix is replaced by the upstream's path; the query rides along.
    assert_eq!(seen.request_line, "POST /v1/chat/completions?x=1 HTTP/1.1");
    // The provider key passes; every `x-hekma-*` request header is stripped,
    // and the identity headers are added.
    assert_eq!(seen.header("authorization"), Some("Bearer sk-provider-key"));
    assert!(seen.header("x-hekma-anything").is_none());
    assert_eq!(seen.header("x-hekma-labels"), Some("team=core"));
    let run_id = seen.header("x-hekma-run-id").expect("the Run id rides out");
    assert!(run_id.starts_with("run_"), "{run_id}");

    // Attributed to the binding's own Run, which carries its labels.
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    assert_eq!(run.record.run_id.as_str(), run_id);
    assert_eq!(run.usage.output_tokens, 5);
    assert!(
        run.labels
            .iter()
            .any(|label| label.key == "team" && label.value == "core"),
        "{:?}",
        run.labels
    );
    // A second call lands on the same Run, counted once more (no dedup
    // across distinct calls, no double count of one call).
    assert_eq!(post(port, "/openai/chat/completions", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 20);
    assert_eq!(run.usage.input_tokens, 20);
    assert_eq!(run.usage.output_tokens, 10);
}

#[test]
fn identity_headers_can_be_turned_off() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, false);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let seen = &upstream.served()[0];
    assert!(seen.header("x-hekma-run-id").is_none());
    assert!(seen.header("x-hekma-labels").is_none());
}

#[test]
fn every_refusal_is_typed_and_never_reaches_the_upstream() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let unknown = format!("hk_run_{}", "A".repeat(52));
    let bearer = format!("Bearer {unknown}");
    let cases: Vec<(Answer, u16, &str)> = vec![
        (post(port, "/elsewhere/v1", &[]), 404, "hekma_no_route"),
        (
            post(port, "/_hekma/runs/run_GONE/v1", &[]),
            404,
            "hekma_no_route",
        ),
        (
            post(port, &format!("/openai/v1?key={unknown}"), &[]),
            400,
            "hekma_credential_in_url",
        ),
        (
            post(port, "/openai/v1", &[("x-hekma-run-key", &unknown)]),
            401,
            "hekma_unknown_credential",
        ),
        (
            post(port, "/openai/v1", &[("authorization", &bearer)]),
            401,
            "hekma_unknown_credential",
        ),
        (
            send(port, "CONNECT api.example.com:443 HTTP/1.1", &[], None),
            400,
            "hekma_bad_target",
        ),
        (
            send(
                port,
                "POST http://evil.example/v1 HTTP/1.1",
                &[],
                Some(CHAT),
            ),
            400,
            "hekma_bad_target",
        ),
    ];
    for (answer, status, error_type) in &cases {
        assert_eq!(answer.status, *status, "{error_type}: {}", answer.body);
        assert_eq!(answer.error_type(), *error_type);
        assert_eq!(answer.header("content-type"), Some("application/json"));
        assert_eq!(answer.header("x-should-retry"), Some("false"));
        // No body carries the presented token.
        assert!(!answer.body.contains(&unknown), "{}", answer.body);
    }
    assert!(
        upstream.served().is_empty(),
        "a refused call reached the upstream: {:?}",
        upstream.served()
    );
}

#[test]
fn an_unreachable_upstream_is_a_typed_502_with_the_sdk_default_retry() {
    let state = TempDir::new().unwrap();
    // A port nothing listens on.
    let dead = {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    };
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "dead",
        "/dead",
        &format!("http://127.0.0.1:{dead}"),
        &[("team", "core")],
    );
    let answer = post(port, "/dead/v1/chat", &[]);
    assert_eq!(answer.status, 502, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_upstream_error");
    assert!(answer.header("x-should-retry").is_none());
}

#[test]
fn unlabelled_bindings_charge_the_unattributed_run_and_hints_split_labelled_ones() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "plain", "/plain", &upstream.base(), &[]);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );

    // An unlabelled binding: the unattributed Run; a hint there is ignored.
    assert_eq!(
        post(port, "/plain/chat", &[("x-hekma-run", "anyone")]).status,
        200
    );
    let unattributed = wait_for_usage(&engine, ("proxy", "unattributed"), 10);
    assert!(unattributed.record.instance.is_none());
    assert!(
        !runs(&engine)
            .iter()
            .any(|run| run.identity.as_ref().is_some_and(|(_, id)| id == "anyone")),
        "a hint beneath the unattributed Run minted a Run"
    );

    // A labelled binding with hints: one split Run per id, each carrying
    // the binding's labels, each metered on its own.
    for split in ["team-a", "team-b", "team-a"] {
        assert_eq!(
            post(port, "/openai/chat", &[("x-hekma-run", split)]).status,
            200
        );
    }
    let a = wait_for_usage(&engine, ("binding:openai", "team-a"), 20);
    let b = wait_for_usage(&engine, ("binding:openai", "team-b"), 10);
    assert_ne!(a.record.run_id, b.record.run_id);
    assert_eq!(b.usage.input_tokens, 10);
    for run in [&a, &b] {
        assert!(run.record.parent_run_id.is_none(), "a split is top-level");
        assert!(
            run.labels
                .iter()
                .any(|label| label.key == "team" && label.value == "core"),
            "{:?}",
            run.labels
        );
    }
    // Every hint header was stripped before forwarding.
    assert!(upstream
        .served()
        .iter()
        .all(|seen| seen.header("x-hekma-run").is_none()));
}

#[test]
fn block_refuses_a_wire_runs_next_call_and_lets_safe_methods_pass() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(10),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );

    // The first call crosses the 10-token per-run ceiling (15 tokens).
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    wait_for_usage(&engine, ("binding", "openai"), 10);
    // The breach latches `block` for the wire Run.
    let deadline = Instant::now() + Duration::from_secs(15);
    let refused = loop {
        let answer = post(port, "/openai/chat", &[]);
        if answer.status == 402 {
            break answer;
        }
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert!(Instant::now() < deadline, "block never fenced the Run");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(refused.error_type(), "hekma_budget_block");
    assert_eq!(refused.header("x-should-retry"), Some("false"));
    let served_at_block = upstream.served().len();

    // Further non-safe calls stay refused and never reach the upstream.
    assert_eq!(post(port, "/openai/chat", &[]).status, 402);
    assert_eq!(upstream.served().len(), served_at_block);
    // A safe method still passes, and carries the breach header.
    let listing = send(port, "GET /openai/models HTTP/1.1", &[], None);
    assert_eq!(listing.status, 200, "{}", listing.body);
    assert!(
        listing.header("x-hekma-breach").is_some(),
        "{:?}",
        listing.headers
    );
    assert_eq!(upstream.served().len(), served_at_block + 1);

    // Raising the ceiling lifts the latch on this Run with no agent of its
    // own (a binding's Run): the next call is served again.
    // Cites int-w0h567#ac2.
    engine
        .blocking()
        .change_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(1_000_000),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let answer = post(port, "/openai/chat", &[]);
        if answer.status == 200 {
            break;
        }
        assert_eq!(answer.status, 402, "{}", answer.body);
        assert!(
            Instant::now() < deadline,
            "the raised ceiling never lifted the block"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A `pause` latched on a binding's Run (it has no agent of its own) lifts
/// when the Run's own ceiling is raised: the next call is served at once
/// instead of being parked until it times out.
#[test]
fn raising_a_bindings_run_ceiling_lifts_its_pause_and_the_next_call_is_served() {
    // Cites int-w0h567#ac3.
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    let run_id = run.record.run_id.as_str().to_string();
    let limit = |tokens: u64, action: Option<BreachAction>| RunLimitChange {
        set: RunLimits {
            token_per_run: Some(tokens),
            breach_action: action,
            ..RunLimits::default()
        },
        clear: Vec::new(),
    };
    engine
        .blocking()
        .set_run_limits(
            vec![run_id.clone()],
            limit(10, Some(BreachAction::Pause)),
            LimitActor::Operator,
            false,
        )
        .unwrap();
    // The lowering below the usage latched `pause` at once.
    assert!(
        runs(&engine)
            .iter()
            .any(|summary| summary.record.run_id.as_str() == run_id && !summary.latched.is_empty()),
        "the lowering latched the breach"
    );
    // Raised: the latch lifts and the next call is served, not parked.
    engine
        .blocking()
        .set_run_limits(
            vec![run_id.clone()],
            limit(1_000_000, None),
            LimitActor::Operator,
            false,
        )
        .unwrap();
    assert!(
        runs(&engine)
            .iter()
            .any(|summary| summary.record.run_id.as_str() == run_id && summary.latched.is_empty()),
        "the raise lifted the latch"
    );
    let started = Instant::now();
    let answer = post(port, "/openai/chat", &[]);
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "the call was parked: {:?}",
        started.elapsed()
    );
}

/// Lowering a binding's Run ceiling below its usage under `block` refuses
/// its very next call: the breach fires with the change, not after one more
/// billed call.
#[test]
fn lowering_a_bindings_run_ceiling_below_its_usage_refuses_the_next_call() {
    // Cites int-w0h567#ac5.
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    let results = engine
        .blocking()
        .set_run_limits(
            vec![run.record.run_id.as_str().to_string()],
            RunLimitChange {
                set: RunLimits {
                    token_per_run: Some(10),
                    breach_action: Some(BreachAction::Block),
                    ..RunLimits::default()
                },
                clear: Vec::new(),
            },
            LimitActor::Operator,
            false,
        )
        .unwrap();
    let fired: usize = results
        .iter()
        .map(|(_, outcome)| outcome.as_ref().unwrap().fired.len())
        .sum();
    assert_eq!(fired, 1, "the lowering breached at once");
    let served = upstream.served().len();
    let answer = post(port, "/openai/chat", &[]);
    assert_eq!(answer.status, 402, "{}", answer.body);
    assert_eq!(
        upstream.served().len(),
        served,
        "nothing more reached the upstream"
    );
}

/// A Policy that lowers a binding's Run ceiling below its usage under
/// `block` refuses the Run's very next call.
#[test]
fn a_policy_lowering_below_a_bindings_run_usage_refuses_the_next_call() {
    // Cites int-w0h567#ac5.
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    wait_for_usage(&engine, ("binding", "openai"), 10);
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(10),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    let served = upstream.served().len();
    let answer = post(port, "/openai/chat", &[]);
    assert_eq!(answer.status, 402, "{}", answer.body);
    assert_eq!(
        upstream.served().len(),
        served,
        "nothing more reached the upstream"
    );
}

#[test]
fn a_child_runs_key_charges_its_own_run_and_is_refused_once_revoked() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    // The binding's Run exists after its first call.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let parent = wait_for_usage(&engine, ("binding", "openai"), 10);

    // A child Run beneath it, with its Run Key.
    let mut request = hekma_engine::ChildRunRequest::under(hekma_engine::RunParent::Run(
        parent.record.run_id.clone(),
    ));
    request.issue_credentials = true;
    let opened = engine
        .blocking()
        .open_child_run_as(hekma_engine::RunActor::Operator, request)
        .unwrap();
    let credentials = opened.credentials.expect("the pair is issued");
    let key = credentials.run_key().expose_secret().to_string();
    let child = opened.view.record.run_id.clone();

    // The key in x-hekma-run-key charges the child, on the binding's route.
    let answer = post(port, "/openai/chat", &[("x-hekma-run-key", &key)]);
    assert_eq!(answer.status, 200, "{}", answer.body);
    let served = upstream.served();
    let seen = served.last().unwrap();
    assert!(
        seen.header("x-hekma-run-key").is_none(),
        "the key went upstream"
    );
    assert_eq!(seen.header("x-hekma-run-id"), Some(child.as_str()));
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let usage = runs(&engine)
            .into_iter()
            .find(|run| run.record.run_id == child)
            .map(|run| run.usage.input_tokens)
            .unwrap_or_default();
        if usage >= 10 {
            break;
        }
        assert!(Instant::now() < deadline, "the child was never charged");
        std::thread::sleep(Duration::from_millis(50));
    }

    // The same key in the API-key slot would reach the provider: refused.
    let bearer = format!("Bearer {key}");
    let answer = post(port, "/openai/chat", &[("authorization", &bearer)]);
    assert_eq!(answer.status, 400, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_custody_unavailable");

    // Revoked: the next call is told so, and is not forwarded.
    let served_before = upstream.served().len();
    engine
        .blocking()
        .revoke_run_keys(child.as_str(), true)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let answer = loop {
        let answer = post(port, "/openai/chat", &[("x-hekma-run-key", &key)]);
        if answer.status != 200 {
            break answer;
        }
        assert!(Instant::now() < deadline, "the revoked key still served");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(answer.status, 401, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_credential_revoked");
    assert!(
        answer.body.contains("This Run Key was revoked"),
        "{}",
        answer.body
    );
    assert!(!answer.body.contains(&key));
    let served_after = upstream.served().len();
    assert!(
        served_after <= served_before + 1,
        "revoked calls reached the upstream"
    );
    // Once refused, it stays refused.
    assert_eq!(
        post(port, "/openai/chat", &[("x-hekma-run-key", &key)]).status,
        401
    );
    assert_eq!(upstream.served().len(), served_after);
}

#[test]
fn the_binding_lifecycle_through_the_engine_with_its_refusals_and_the_proxy_in_step() {
    use hekma_engine::{BindingCredentialClass, BindingError, BindingPatch, RouteSpec};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let facade = engine.blocking();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let spec = |name: &str, prefix: &str, upstream: &str, key: Option<&str>| BindingSpec {
        name: name.into(),
        prefix: prefix.into(),
        upstream: upstream.into(),
        labels: Vec::new(),
        custodied_key: key.map(str::to_string),
        identity_headers: None,
    };

    // Create refusals, each with its stable code.
    for (bad, code) in [
        (
            spec("openai", "/other", "http://127.0.0.1:9", None),
            "binding-exists",
        ),
        (
            spec("dup", "/openai", "http://127.0.0.1:9", None),
            "binding-prefix-taken",
        ),
        (
            spec("inner", "/_hekma/x", "http://127.0.0.1:9", None),
            "binding-invalid",
        ),
        (
            spec("dots", "/a/../b", "http://127.0.0.1:9", None),
            "binding-invalid",
        ),
        (
            spec("userinfo", "/u", "https://u:p@example.com", None),
            "binding-invalid",
        ),
        (
            spec("query", "/q", "https://example.com/?a=1", None),
            "binding-invalid",
        ),
        (
            spec("scheme", "/s", "ftp://example.com", None),
            "binding-invalid",
        ),
        (
            spec("key", "/k", "https://example.com", Some("sk-plain")),
            "binding-invalid",
        ),
        (
            spec("Bad Name", "/n", "https://example.com", None),
            "binding-invalid",
        ),
    ] {
        let err = facade.create_binding(bad.clone()).unwrap_err();
        assert_eq!(err.code(), code, "{bad:?}: {err}");
    }
    // Story 22-2: a custodied key goes only over https to an origin it is
    // pinned to — an http upstream, and an https one no table or
    // declaration names, are refused.
    for unpinned in [
        upstream.base(),
        "https://gateway.example.com/v1".to_string(),
    ] {
        let err = facade
            .create_binding(spec("keyed", "/keyed", &unpinned, Some("secret:KEY")))
            .unwrap_err();
        assert_eq!(err.code(), "binding-invalid", "{unpinned}: {err}");
    }
    // A custodied-key reference on a pinnable upstream is stored as given.
    let keyed = facade
        .create_binding(spec(
            "keyed",
            "/keyed",
            "https://api.openai.com/v1",
            Some("secret:KEY"),
        ))
        .unwrap();
    assert_eq!(keyed.custodied_key.as_deref(), Some("secret:KEY"));
    assert_eq!(facade.bindings(None, 100).unwrap().len(), 2);
    assert_eq!(
        facade.bindings(Some("keyed"), 100).unwrap()[0].name,
        "openai"
    );

    // A first call opens the binding's Run.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let before = wait_for_usage(&engine, ("binding", "openai"), 10);

    // A prefix change keeps the Run; the old prefix stops routing at once.
    let changed = facade
        .update_binding(
            "openai",
            BindingPatch {
                prefix: Some("/llm".into()),
                ..BindingPatch::default()
            },
        )
        .unwrap();
    assert_eq!(changed.prefix, "/llm");
    assert_eq!(post(port, "/openai/chat", &[]).status, 404);
    assert_eq!(post(port, "/llm/chat", &[]).status, 200);
    let after = wait_for_usage(&engine, ("binding", "openai"), 20);
    assert_eq!(after.record.run_id, before.record.run_id);
    // A label change re-resolves the open Run's labels.
    facade
        .update_binding(
            "openai",
            BindingPatch {
                labels: Some(vec![("team".into(), "platform".into())]),
                ..BindingPatch::default()
            },
        )
        .unwrap();
    let relabelled = runs(&engine)
        .into_iter()
        .find(|run| run.record.run_id == before.record.run_id)
        .unwrap();
    assert!(
        relabelled
            .labels
            .iter()
            .any(|label| label.key == "team" && label.value == "platform"),
        "{:?}",
        relabelled.labels
    );
    // Set and clear the custodied-key reference; refusals on update. A key
    // on the binding's http stub upstream is refused (story 22-2: a
    // custodied key goes only over https to a pinned origin); with a
    // pinnable https upstream it is stored, and clearing it puts the stub
    // back for the calls below.
    let err = facade
        .update_binding(
            "openai",
            BindingPatch {
                custodied_key: Some(Some("secret:OPENAI".into())),
                ..BindingPatch::default()
            },
        )
        .unwrap_err();
    assert_eq!(err.code(), "binding-invalid", "{err}");
    let set = facade
        .update_binding(
            "openai",
            BindingPatch {
                upstream: Some("https://api.openai.com/v1".into()),
                custodied_key: Some(Some("secret:OPENAI".into())),
                ..BindingPatch::default()
            },
        )
        .unwrap();
    assert_eq!(set.custodied_key.as_deref(), Some("secret:OPENAI"));
    let cleared = facade
        .update_binding(
            "openai",
            BindingPatch {
                upstream: Some(upstream.base()),
                custodied_key: Some(None),
                ..BindingPatch::default()
            },
        )
        .unwrap();
    assert!(cleared.custodied_key.is_none());
    for (name, patch, code) in [
        ("ghost", BindingPatch::default(), "binding-not-found"),
        (
            "openai",
            BindingPatch {
                prefix: Some("/keyed".into()),
                ..BindingPatch::default()
            },
            "binding-prefix-taken",
        ),
        (
            "openai",
            BindingPatch {
                upstream: Some("not a url".into()),
                ..BindingPatch::default()
            },
            "binding-invalid",
        ),
        (
            "openai",
            BindingPatch {
                custodied_key: Some(Some("plain".into())),
                ..BindingPatch::default()
            },
            "binding-invalid",
        ),
    ] {
        let err = facade.update_binding(name, patch).unwrap_err();
        assert_eq!(err.code(), code, "{name}: {err}");
    }

    // Routes: add, replace, remove, refusals, and the per-binding cap.
    let route = |name: &str| RouteSpec {
        name: name.into(),
        upstream: "https://backup.example.com/v1".into(),
        custodied_key: None,
    };
    let with = facade.put_binding_route("openai", route("backup")).unwrap();
    assert_eq!(with.routes.len(), 1);
    let replaced = facade
        .put_binding_route(
            "openai",
            RouteSpec {
                upstream: "https://other.example.com".into(),
                ..route("backup")
            },
        )
        .unwrap();
    assert_eq!(replaced.routes.len(), 1);
    assert_eq!(replaced.routes[0].upstream, "https://other.example.com");
    for n in 1..16 {
        facade
            .put_binding_route("openai", route(&format!("r{n}")))
            .unwrap();
    }
    let err = facade
        .put_binding_route("openai", route("r16"))
        .unwrap_err();
    assert_eq!(err.code(), "binding-limit", "{err}");
    let err = facade
        .put_binding_route(
            "openai",
            RouteSpec {
                upstream: "ftp://x".into(),
                ..route("bad")
            },
        )
        .unwrap_err();
    assert_eq!(err.code(), "binding-invalid", "{err}");
    let fewer = facade.remove_binding_route("openai", "backup").unwrap();
    assert_eq!(fewer.routes.len(), 15);
    let err = facade.remove_binding_route("openai", "backup").unwrap_err();
    assert!(matches!(err, BindingError::RouteNotFound { .. }), "{err}");
    let err = facade.remove_binding_route("ghost", "r1").unwrap_err();
    assert_eq!(err.code(), "binding-not-found");

    // Credentials: issue rotates, revoke is per class, listing shows states.
    let first = facade
        .issue_binding_credential("openai", BindingCredentialClass::ProxyAccess)
        .unwrap();
    let second = facade
        .issue_binding_credential("openai", BindingCredentialClass::ProxyAccess)
        .unwrap();
    assert_ne!(first.token_id, second.token_id);
    assert!(second.token.expose_secret().starts_with("hk_pxy_"));
    facade
        .issue_binding_credential("openai", BindingCredentialClass::Announce)
        .unwrap();
    facade
        .revoke_binding_credential("openai", BindingCredentialClass::Announce)
        .unwrap();
    let listing = facade.binding_credentials("openai").unwrap();
    let state_of = |id: &str| {
        listing
            .iter()
            .find(|credential| credential.token_id == id)
            .map(|credential| credential.state.clone())
    };
    assert_eq!(state_of(&first.token_id).as_deref(), Some("revoked"));
    assert_eq!(state_of(&second.token_id).as_deref(), Some("active"));
    assert_eq!(
        listing
            .iter()
            .filter(|c| c.class == BindingCredentialClass::Announce && c.state == "active")
            .count(),
        0
    );
    for err in [
        facade
            .issue_binding_credential("ghost", BindingCredentialClass::Announce)
            .unwrap_err(),
        facade
            .revoke_binding_credential("ghost", BindingCredentialClass::Announce)
            .unwrap_err(),
        facade.binding_credentials("ghost").unwrap_err(),
    ] {
        assert_eq!(err.code(), "binding-not-found", "{err}");
    }

    // Delete: the binding's Run ends, its prefix stops routing.
    facade.delete_binding("openai").unwrap();
    assert!(facade.binding("openai").unwrap().is_none());
    assert_eq!(post(port, "/llm/chat", &[]).status, 404);
    let ended = runs(&engine)
        .into_iter()
        .find(|run| run.record.run_id == before.record.run_id)
        .unwrap();
    assert_eq!(ended.record.status, hekma_engine::RunStatus::Ended);
    assert_eq!(
        facade.delete_binding("openai").unwrap_err().code(),
        "binding-not-found"
    );

    // Stopping the proxy closes its port.
    facade.stop_metering_proxy(Duration::from_secs(1));
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}

#[test]
fn a_streamed_completion_is_metered_from_its_final_usage_frame() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start_with(Reply::Sse);
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let answer = post(port, "/openai/chat", &[]);
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(
        answer.body.contains("[DONE]"),
        "the stream is relayed whole"
    );
    let run = wait_for_usage(&engine, ("binding", "openai"), 7);
    assert_eq!(run.usage.output_tokens, 3);
}

#[test]
fn a_truncated_upstream_body_is_a_typed_502_and_nothing_is_metered() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start_with(Reply::Truncated);
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let answer = post(port, "/openai/chat", &[]);
    assert_eq!(answer.status, 502, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_upstream_error");
    std::thread::sleep(Duration::from_millis(400));
    assert!(runs(&engine).iter().all(|run| run.usage.input_tokens == 0));
}

#[test]
fn an_oversized_or_over_budget_request_is_refused_before_any_dial() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                // One KiB of buffer for every call at once.
                max_buffered_bytes: 1024,
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    // A declared body over the 64 MiB cap: 413 from the header alone.
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream
        .write_all(
            b"POST /openai/chat HTTP/1.1\r\nhost: 127.0.0.1\r\nconnection: close\r\n\
              content-type: application/json\r\ncontent-length: 70000000\r\n\r\n{}",
        )
        .unwrap();
    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    assert!(raw.starts_with("HTTP/1.1 413"), "{raw}");
    assert!(raw.contains("hekma_body_too_large"), "{raw}");
    // A body larger than the whole buffer budget: busy, retryable.
    let big = format!(r#"{{"model":"gpt-demo","pad":"{}"}}"#, "x".repeat(4096));
    let answer = send(port, "POST /openai/chat HTTP/1.1", &[], Some(&big));
    assert_eq!(answer.status, 503, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_proxy_busy");
    assert_eq!(answer.header("x-should-retry"), Some("true"));
    assert_eq!(answer.header("retry-after"), Some("1"));
    assert!(upstream.served().is_empty());
    // A small call still fits.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
}

#[test]
fn a_client_that_disconnects_cancels_the_call_and_is_not_metered() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start_with(Reply::Slow(Duration::from_millis(1_500)));
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let request = format!(
            "POST /openai/chat HTTP/1.1\r\nhost: 127.0.0.1\r\ncontent-type: application/json\r\n\
             content-length: {}\r\n\r\n{CHAT}",
            CHAT.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        // Wait until the call reached the upstream, then hang up.
        let deadline = Instant::now() + Duration::from_secs(10);
        while upstream.served().is_empty() {
            assert!(
                Instant::now() < deadline,
                "the call never reached the upstream"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }
    std::thread::sleep(Duration::from_millis(2_500));
    assert!(
        runs(&engine).iter().all(|run| run.usage.input_tokens == 0),
        "a cancelled call was metered"
    );
    // The proxy keeps serving.
    let upstream2 = Upstream::start();
    bind(
        &engine,
        "next",
        "/next",
        &upstream2.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/next/chat", &[]).status, 200);
}

/// A `Write` into a shared buffer (the engine's diagnostic sink).
#[derive(Clone)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn calls_left_open_by_a_dead_host_are_closed_crash_or_recovered_at_the_next_open() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (run_id, call_id) = {
        let (engine, port) = open(&state, true);
        bind(
            &engine,
            "openai",
            "/openai",
            &upstream.base(),
            &[("team", "core")],
        );
        assert_eq!(post(port, "/openai/chat", &[]).status, 200);
        let run = wait_for_usage(&engine, ("binding", "openai"), 10);
        let db = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
        let call_id: String = db
            .query_row(
                "SELECT call_id FROM usage_events WHERE run_id = ?1",
                [run.record.run_id.as_str()],
                |row| row.get(0),
            )
            .unwrap();
        (run.record.run_id.as_str().to_string(), call_id)
    };
    // Two calls a host that died left open: one whose usage made it into
    // the ledger (recovered), one whose did not (crash). Their owner is a
    // process that does not exist.
    let segment = std::fs::read_dir(state.path().join("calls"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "db"))
        .expect("the calls segment");
    let calls = rusqlite::Connection::open(&segment).unwrap();
    for id in [call_id.as_str(), "call_LOST"] {
        calls
            .execute(
                "INSERT INTO open_calls (call_id, run_id, token_id, control_depth, binding, \
                 started_at, owner_pid, owner_start_time) \
                 VALUES (?1, ?2, NULL, 'wire', 'openai', 't', 2147483000, 1)",
                rusqlite::params![id, run_id],
            )
            .unwrap();
    }
    drop(calls);

    let captured: Arc<Mutex<Vec<u8>>> = Arc::default();
    let sink: hekma_engine::DiagnosticSink =
        Arc::new(Mutex::new(Box::new(Capture(Arc::clone(&captured)))));
    let engine = Engine::open_with_diagnostics(Some(state.path().to_path_buf()), sink).unwrap();
    let text = String::from_utf8(captured.lock().unwrap().clone()).unwrap();
    assert!(
        text.contains(
            "1 proxied call(s) in flight when the previous host stopped were closed as \
                       crashed"
        ) && text.contains("1 as recovered"),
        "{text}"
    );
    let calls = rusqlite::Connection::open(&segment).unwrap();
    let open: i64 = calls
        .query_row("SELECT count(*) FROM open_calls", [], |row| row.get(0))
        .unwrap();
    assert_eq!(open, 0);
    let lost: String = calls
        .query_row(
            "SELECT outcome FROM calls WHERE call_id = 'call_LOST'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(lost, "crash");
    // Nothing was counted twice: the usage is the one real call's.
    let run = runs(&engine)
        .into_iter()
        .find(|run| run.record.run_id.as_str() == run_id)
        .unwrap();
    assert_eq!(run.usage.input_tokens, 10);
    drop(engine);
    // A second open finds nothing left to close.
    let captured: Arc<Mutex<Vec<u8>>> = Arc::default();
    let sink: hekma_engine::DiagnosticSink =
        Arc::new(Mutex::new(Box::new(Capture(Arc::clone(&captured)))));
    drop(Engine::open_with_diagnostics(Some(state.path().to_path_buf()), sink).unwrap());
    let text = String::from_utf8(captured.lock().unwrap().clone()).unwrap();
    assert!(!text.contains("proxied call(s)"), "{text}");
}

#[test]
fn a_wire_runs_usage_and_breach_reach_the_event_bus() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let mut events = engine.subscribe();
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "core-warn".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(10),
                    breach_action: Some(BreachAction::Warn),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let deadline = Instant::now() + Duration::from_secs(15);
    let (mut usage, mut breach) = (false, false);
    while !(usage && breach) {
        assert!(
            Instant::now() < deadline,
            "usage {usage}, breach {breach}: not both published"
        );
        match events.try_recv() {
            Ok(hekma_engine::EngineEvent::UsageUpdate(_)) => usage = true,
            Ok(hekma_engine::EngineEvent::BudgetBreach(_)) => breach = true,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

#[test]
fn past_the_breadth_cap_a_split_hint_stays_on_the_bindings_run_attributed_never_refused() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let captured: Arc<Mutex<Vec<u8>>> = Arc::default();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            diagnostics: Some(Arc::new(Mutex::new(Box::new(Capture(Arc::clone(
                &captured,
            )))))),
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    // The binding's own Run first.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let own = wait_for_usage(&engine, ("binding", "openai"), 10);
    for n in 0..hekma_engine::MAX_CALLER_OPEN_CHILDREN {
        let id = format!("s{n}");
        let answer = post(port, "/openai/chat", &[("x-hekma-run", &id)]);
        assert_eq!(answer.status, 200, "{id}: {}", answer.body);
    }
    // One past the cap: served, and charged to the binding's own Run.
    let answer = post(port, "/openai/chat", &[("x-hekma-run", "one-too-many")]);
    assert_eq!(answer.status, 200, "{}", answer.body);
    let run_id = upstream
        .served()
        .last()
        .unwrap()
        .header("x-hekma-run-id")
        .map(str::to_string);
    assert_eq!(run_id.as_deref(), Some(own.record.run_id.as_str()));
    // The listing pages past 1,000 Runs, so read the Run itself.
    let deadline = Instant::now() + Duration::from_secs(15);
    while engine
        .blocking()
        .run(own.record.run_id.as_str())
        .unwrap()
        .usage
        .input_tokens
        < 20
    {
        assert!(Instant::now() < deadline, "the capped call was not charged");
        std::thread::sleep(Duration::from_millis(50));
    }
    // And it is said, once (rate-limited), never per call.
    let text = String::from_utf8(captured.lock().unwrap().clone()).unwrap();
    assert_eq!(
        text.matches("could not open its own Run").count(),
        1,
        "the capped hint is said once: {text}"
    );
}

#[test]
fn a_calls_store_that_cannot_open_is_said_and_calls_still_meter() {
    let state = TempDir::new().unwrap();
    // A plain file where the calls directory belongs.
    std::fs::write(state.path().join("calls"), b"not a directory").unwrap();
    let upstream = Upstream::start();
    let captured: Arc<Mutex<Vec<u8>>> = Arc::default();
    let sink: hekma_engine::DiagnosticSink =
        Arc::new(Mutex::new(Box::new(Capture(Arc::clone(&captured)))));
    let engine = Engine::open_with_diagnostics(Some(state.path().to_path_buf()), sink).unwrap();
    let text = String::from_utf8(captured.lock().unwrap().clone()).unwrap();
    assert!(
        text.contains("the per-call records store could not be opened"),
        "{text}"
    );
    let port = engine.metering_proxy().expect("the proxy still runs").port;
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    assert_eq!(run.usage.output_tokens, 5);
}

/// Whether any file under `root` carries `needle`.
fn files_carrying(root: &std::path::Path, needle: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(bytes) = std::fs::read(&path) {
                if bytes.windows(needle.len()).any(|w| w == needle.as_bytes()) {
                    found.push(path);
                }
            }
        }
    }
    found
}

#[test]
fn no_provider_key_or_run_key_leaks_into_state_responses_events_or_upstream() {
    const PROVIDER_KEY: &str = "sk-SENTINEL-provider-key-7f3a9c";
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let mut events = engine.subscribe();
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(25),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let provider = format!("Bearer {PROVIDER_KEY}");
    assert_eq!(
        post(port, "/openai/chat", &[("authorization", &provider)]).status,
        200
    );
    let parent = wait_for_usage(&engine, ("binding", "openai"), 10);
    let mut request = hekma_engine::ChildRunRequest::under(hekma_engine::RunParent::Run(
        parent.record.run_id.clone(),
    ));
    request.issue_credentials = true;
    let opened = engine
        .blocking()
        .open_child_run_as(hekma_engine::RunActor::Operator, request)
        .unwrap();
    let run_key = opened
        .credentials
        .unwrap()
        .run_key()
        .expose_secret()
        .to_string();

    // Every path: a keyed call, hints, a refusal of each kind, the key in
    // the API-key slot and in the URL, then the fence and a revocation.
    let mut answers = Vec::new();
    let keyed = [
        ("authorization", provider.as_str()),
        ("x-hekma-run-key", run_key.as_str()),
    ];
    answers.push(post(port, "/openai/chat", &keyed));
    answers.push(post(
        port,
        "/openai/chat",
        &[("authorization", &provider), ("x-hekma-run", "split-1")],
    ));
    answers.push(post(port, "/nowhere", &[("authorization", &provider)]));
    answers.push(post(port, &format!("/openai/chat?k={run_key}"), &[]));
    let in_slot = format!("Bearer {run_key}");
    answers.push(post(port, "/openai/chat", &[("authorization", &in_slot)]));
    answers.push(post(port, "/openai/chat", &[("x-api-key", &run_key)]));
    for _ in 0..3 {
        answers.push(post(port, "/openai/chat", &keyed));
    }
    engine
        .blocking()
        .revoke_run_keys(opened.view.record.run_id.as_str(), true)
        .unwrap();
    answers.push(post(port, "/openai/chat", &keyed));
    std::thread::sleep(Duration::from_millis(600));

    for answer in &answers {
        assert!(
            !answer.body.contains(&run_key),
            "a response carries the Run Key"
        );
        assert!(
            !answer.body.contains(PROVIDER_KEY),
            "a response carries the provider key"
        );
        for (_, value) in &answer.headers {
            assert!(!value.contains(&run_key) && !value.contains(PROVIDER_KEY));
        }
    }
    // The upstream never saw the Run Key, in any header or path.
    for seen in upstream.served() {
        assert!(
            !seen.request_line.contains(&run_key),
            "{}",
            seen.request_line
        );
        for (name, value) in &seen.headers {
            assert!(
                !value.contains(&run_key),
                "the Run Key reached the upstream in {name}"
            );
        }
    }
    // No event carries either.
    while let Ok(event) = events.try_recv() {
        let text = format!("{event:?}");
        assert!(
            !text.contains(&run_key) && !text.contains(PROVIDER_KEY),
            "{text}"
        );
    }
    // Nothing under the state directory carries either, before and after
    // the engine (and its WAL) closes.
    for needle in [PROVIDER_KEY, run_key.as_str()] {
        assert_eq!(
            files_carrying(state.path(), needle),
            Vec::<std::path::PathBuf>::new()
        );
    }
    drop(engine);
    for needle in [PROVIDER_KEY, run_key.as_str()] {
        assert_eq!(
            files_carrying(state.path(), needle),
            Vec::<std::path::PathBuf>::new()
        );
    }
}

#[test]
fn a_lowered_ceiling_applies_on_the_next_proxied_call_and_wire_runs_price_by_model() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let facade = engine.blocking();
    // The default Policy prices the reported model: $1 in, $2 out per 1M.
    let mut rates = std::collections::BTreeMap::new();
    rates.insert(
        "gpt-demo".to_string(),
        Some(hekma_engine::Rate::new(1_000_000, 2_000_000)),
    );
    facade
        .change_policy(
            PolicyChange {
                name: "default".to_string(),
                rates,
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    facade
        .create_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(1_000_000),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    // 10 in × $1/1M + 5 out × $2/1M = 20 micro-dollars, priced by model.
    assert_eq!(
        run.usage.cost_micros,
        hekma_engine::Micros(20),
        "{:?}",
        run.usage
    );
    // A high ceiling: calls pass.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    wait_for_usage(&engine, ("binding", "openai"), 20);

    // Lower the ceiling below the Run's 30 tokens: the very next call's
    // close breaches it, and the call after that is fenced.
    facade
        .change_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                set: PolicyLimits {
                    tokens_per_run: Some(25),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    // The first call after the change is evaluated against the lowered
    // ceiling at its close, which latches `block`; calls made before that
    // batch commits may pass (the documented overshoot, at most one batch
    // window), then every call is fenced.
    let lowered_at = Instant::now();
    let deadline = lowered_at + Duration::from_secs(15);
    loop {
        let answer = post(port, "/openai/chat", &[]);
        if answer.status == 402 {
            break;
        }
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert!(
            Instant::now() < deadline,
            "the lowered ceiling never fenced"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        lowered_at.elapsed() < Duration::from_secs(2),
        "the fence took {:?}",
        lowered_at.elapsed()
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 402);
}

#[test]
fn concurrent_first_calls_for_one_identity_converge_on_one_run() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let barrier = Arc::new(std::sync::Barrier::new(16));
    let calls: Vec<_> = (0..16)
        .map(|n| {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                // Half create the binding's Run, half one split Run.
                let headers: &[(&str, &str)] = if n % 2 == 0 {
                    &[]
                } else {
                    &[("x-hekma-run", "team-a")]
                };
                post(port, "/openai/chat", headers).status
            })
        })
        .collect();
    for call in calls {
        assert_eq!(call.join().unwrap(), 200);
    }
    wait_for_usage(&engine, ("binding", "openai"), 80);
    wait_for_usage(&engine, ("binding:openai", "team-a"), 80);
    let all = runs(&engine);
    let count = |ns: &str, id: &str| {
        all.iter()
            .filter(|run| {
                run.identity
                    .as_ref()
                    .is_some_and(|(n, i)| n == ns && i == id)
            })
            .count()
    };
    assert_eq!(count("binding", "openai"), 1);
    assert_eq!(count("binding:openai", "team-a"), 1);
}

#[test]
fn a_billed_response_over_the_byte_budget_is_recorded_and_relayed_not_refused() {
    // Review round 1, finding 1: the provider billed the call once it
    // answered, so a response the budget cannot hold is still metered and
    // relayed (a 503 would drop the usage and invite a second, billed retry).
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start_with(Reply::Padded(8 * 1024));
    let captured: Arc<Mutex<Vec<u8>>> = Arc::default();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                max_buffered_bytes: 1024,
                ..MeteringProxyOptions::default()
            },
            diagnostics: Some(Arc::new(Mutex::new(Box::new(Capture(Arc::clone(
                &captured,
            )))))),
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    for _ in 0..2 {
        let answer = post(port, "/openai/chat", &[]);
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert!(answer.body.contains("prompt_tokens"), "relayed whole");
    }
    let run = wait_for_usage(&engine, ("binding", "openai"), 20);
    assert_eq!(run.usage.output_tokens, 10);
    let text = String::from_utf8(captured.lock().unwrap().clone()).unwrap();
    assert_eq!(
        text.matches("buffered past the buffered-byte budget")
            .count(),
        1,
        "the overshoot is said once a minute: {text}"
    );
}

#[test]
fn a_streamed_request_body_over_the_budget_is_refused_before_it_is_buffered() {
    // Review round 1, finding 2: the budget is taken as the body arrives.
    // A chunked body larger than the whole budget is refused at its first
    // chunk, without waiting for (or holding) the rest, and nothing is dialled.
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                max_buffered_bytes: 1024,
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let chunk = "x".repeat(4096);
    // The body never ends: no terminating zero-length chunk is sent.
    stream
        .write_all(
            format!(
                "POST /openai/chat HTTP/1.1\r\nhost: 127.0.0.1\r\ncontent-type: application/json\r\n\
                 transfer-encoding: chunked\r\n\r\n{:x}\r\n{chunk}\r\n",
                chunk.len()
            )
            .as_bytes(),
        )
        .unwrap();
    let mut head = [0u8; 12];
    stream
        .read_exact(&mut head)
        .expect("answered before the body ends");
    assert_eq!(&head, b"HTTP/1.1 503");
    assert!(upstream.served().is_empty());
}

/// Poll the calls listing until `done` holds for it (records commit within
/// the writer's batch window; the stream is unacknowledged).
fn wait_for_calls(
    engine: &Engine,
    done: impl Fn(&[hekma_engine::CallRecord]) -> bool,
) -> Vec<hekma_engine::CallRecord> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let items = engine
            .blocking()
            .list_calls(CallsQuery::all())
            .unwrap()
            .items;
        if done(&items) {
            return items;
        }
        assert!(
            Instant::now() < deadline,
            "the calls never landed: {items:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn recorded_calls_read_back_with_their_shapes_and_nothing_secret_anywhere() {
    // The per-call read surface over records the real proxy wrote: a clean
    // pass, an upstream transport failure, and a `block` refusal; read by
    // the proxy-owning engine and by a read-only engine on the same state
    // directory; and no provider key, prompt or upstream address in the
    // listing, the by-id record or the calls segment's bytes.
    const KEY: &str = "sk-SENTINEL-provider-4b1d";
    const PROMPT: &str = "SENTINEL-prompt-9c2e";
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    // A binding whose upstream refuses connections: a transport failure.
    let dead = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead_base = format!("http://{}", dead.local_addr().unwrap());
    drop(dead);
    bind(&engine, "dead", "/dead", &dead_base, &[("team", "dead")]);
    let body =
        format!(r#"{{"model":"gpt-demo","messages":[{{"role":"user","content":"{PROMPT}"}}]}}"#);
    let auth = format!("Bearer {KEY}");
    let ok = send(
        port,
        "POST /openai/chat HTTP/1.1",
        &[("authorization", &auth)],
        Some(&body),
    );
    assert_eq!(ok.status, 200, "{}", ok.body);
    let failed = send(
        port,
        "POST /dead/chat HTTP/1.1",
        &[("authorization", &auth)],
        Some(&body),
    );
    assert_eq!(failed.status, 502, "{}", failed.body);
    // A block Policy on the binding's labels, then one call over it.
    wait_for_usage(&engine, ("binding", "openai"), 10);
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(1),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let refused = loop {
        let answer = send(
            port,
            "POST /openai/chat HTTP/1.1",
            &[("authorization", &auth)],
            Some(&body),
        );
        if answer.status == 402 {
            break answer;
        }
        assert!(Instant::now() < deadline, "the block never fenced");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(refused.error_type(), "hekma_budget_block");

    let items = wait_for_calls(&engine, |items| {
        items
            .iter()
            .any(|call| call.disposition.as_str() == "block")
    });
    let completed = items
        .iter()
        .find(|call| call.outcome.as_str() == "completed")
        .expect("the clean pass");
    assert_eq!(completed.status, Some(200));
    assert_eq!(completed.input_tokens, Some(10));
    assert_eq!(completed.binding.as_deref(), Some("openai"));
    assert!(completed.token_id.is_none(), "no Run Key was presented");
    assert!(completed.hold_end.is_none());
    let transport = items
        .iter()
        .find(|call| call.binding.as_deref() == Some("dead"))
        .expect("the transport failure");
    assert_eq!(transport.outcome.as_str(), "upstream-error");
    assert!(transport.input_tokens.is_none(), "unknown, never 0");
    let blocked = items
        .iter()
        .find(|call| call.disposition.as_str() == "block")
        .expect("the block refusal");
    assert_eq!(blocked.status, Some(402));
    // Newest first, and the problems view drops only the clean pass.
    assert!(items.windows(2).all(|w| w[0].call_id > w[1].call_id));
    let problems = engine
        .blocking()
        .list_calls(CallsQuery {
            view: CallView::Problems,
            ..CallsQuery::all()
        })
        .unwrap();
    assert!(problems
        .items
        .iter()
        .all(|call| call.call_id != completed.call_id));
    assert!(problems.items.len() >= 2);

    // A read-only engine reads the same records while the host writes.
    let reader = Engine::open_read_only(Some(state.path().to_path_buf())).unwrap();
    let read = reader.blocking().list_calls(CallsQuery::all()).unwrap();
    assert_eq!(read.items.len(), items.len());
    let by_id = reader.blocking().call(&blocked.call_id).unwrap();
    assert_eq!(&by_id, blocked);

    // Nothing secret in any surface, nor in the segment's bytes.
    let upstream_addr = upstream.base().trim_start_matches("http://").to_string();
    let document = serde_json::to_string(
        &read
            .clone()
            .into_document(CallsQuery::all().echoed_filters()),
    )
    .unwrap();
    for needle in [KEY, PROMPT, upstream_addr.as_str()] {
        assert!(!document.contains(needle), "the listing carries {needle}");
        assert!(
            !serde_json::to_string(&by_id).unwrap().contains(needle),
            "the record carries {needle}"
        );
    }
    drop(reader);
    drop(engine);
    for entry in std::fs::read_dir(state.path().join("calls")).unwrap() {
        let path = entry.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        for needle in [KEY, PROMPT, upstream_addr.as_str()] {
            assert!(
                !bytes
                    .windows(needle.len())
                    .any(|window| window == needle.as_bytes()),
                "{} carries {needle}",
                path.display()
            );
        }
    }
}

/// Story 23-2: the `x-hekma-announce` header channel end to end — a first
/// announcing call is served and its response carries the Run Key and
/// refresh credential ONCE; the Run is `binding:<name>`/id at `announced`;
/// the minted key identifies the Run, is never custody-eligible, never
/// reaches the upstream or the state directory, and a revoked key wins
/// over an announce of the same identity, which never re-mints.
#[test]
fn a_header_announce_returns_its_pair_once_and_the_key_names_the_run() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let announce = [
        ("x-hekma-announce", "job-7"),
        ("x-hekma-labels", "step=plan"),
    ];
    let first = post(port, "/openai/chat", &announce);
    assert_eq!(first.status, 200, "{}", first.body);
    let key = first.header("x-hekma-run-key").unwrap().to_string();
    let refresh = first.header("x-hekma-refresh").unwrap().to_string();
    assert!(key.starts_with("hk_run_") && refresh.starts_with("hk_ref_"));
    assert_eq!(first.header("cache-control"), Some("no-store"));
    // A re-announce is served with no credentials.
    let again = post(port, "/openai/chat", &announce);
    assert_eq!(again.status, 200);
    assert!(again.header("x-hekma-run-key").is_none());
    assert!(again.header("x-hekma-refresh").is_none());
    let run = wait_for_usage(&engine, ("binding:openai", "job-7"), 20);
    assert_eq!(run.record.control_depth.as_str(), "announced");
    assert!(run.record.wire_path);
    assert!(run
        .labels
        .iter()
        .any(|label| label.key == "team" && label.value == "core"));
    assert!(run
        .labels
        .iter()
        .any(|label| label.key == "step" && label.value == "plan"));
    let shown = engine.blocking().run(run.record.run_id.as_str()).unwrap();
    assert!(
        shown.lease_expires_at.is_some(),
        "an announced Run holds a Lease"
    );
    // The minted key names the Run.
    let keyed = post(port, "/openai/chat", &[("x-hekma-run-key", &key)]);
    assert_eq!(keyed.status, 200, "{}", keyed.body);
    wait_for_usage(&engine, ("binding:openai", "job-7"), 30);
    // A header-announced key never draws custody: in the API-key slot it
    // is `custody_unavailable`, and nothing is forwarded.
    let served = upstream.served().len();
    let slot = post(
        port,
        "/openai/chat",
        &[("authorization", &format!("Bearer {key}"))],
    );
    assert_eq!(slot.status, 400, "{}", slot.body);
    assert_eq!(slot.error_type(), "hekma_custody_unavailable");
    assert_eq!(upstream.served().len(), served);
    // Neither the announce nor a credential reached the upstream.
    for seen in upstream.served() {
        assert!(seen.header("x-hekma-announce").is_none());
        assert!(seen.header("x-hekma-run-key").is_none());
        assert!(!format!("{seen:?}").contains(&refresh));
    }
    // A revoked key presented with an announce of the same identity: the
    // 401 wins, and a later announce renews without a new key.
    engine
        .blocking()
        .revoke_run_keys(run.record.run_id.as_str(), true)
        .unwrap();
    let revoked = post(
        port,
        "/openai/chat",
        &[("x-hekma-run-key", &key), ("x-hekma-announce", "job-7")],
    );
    assert_eq!(revoked.status, 401, "{}", revoked.body);
    assert_eq!(revoked.error_type(), "hekma_credential_revoked");
    let renewed = post(port, "/openai/chat", &announce);
    assert_eq!(renewed.status, 200);
    assert!(
        renewed.header("x-hekma-run-key").is_none(),
        "announcing never re-mints a revoked key"
    );
    // Nothing in the state directory carries either credential.
    drop(engine);
    for secret in [&key, &refresh] {
        assert!(files_carrying(state.path(), secret).is_empty());
    }
}

/// Story 23-2: an announce beneath an unlabelled binding claims its own
/// Run (it is never ignored like a hint there).
#[test]
fn an_announce_beneath_an_unlabelled_binding_claims_its_own_run() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "plain", "/plain", &upstream.base(), &[]);
    let first = post(port, "/plain/chat", &[("x-hekma-announce", "solo")]);
    assert_eq!(first.status, 200, "{}", first.body);
    assert!(first.header("x-hekma-run-key").is_some());
    let run = wait_for_usage(&engine, ("binding:plain", "solo"), 10);
    assert_eq!(run.record.control_depth.as_str(), "announced");
    assert!(
        !runs(&engine)
            .iter()
            .any(|r| r.identity.as_ref().is_some_and(|(ns, _)| ns == "proxy")),
        "the unattributed Run was not used"
    );
}

/// Story 23-2: the fence wins over everything, and a fenced announcing
/// call still carries its credentials on the 402 — the child Run beneath a
/// blocked parent's key exists and is listed; its calls are refused by its
/// ancestor's ceiling.
#[test]
fn a_fenced_announcing_call_answers_402_with_its_credentials() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(10),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    // The parent: announced, its key spends past its 10-token ceiling.
    let first = post(port, "/openai/chat", &[("x-hekma-announce", "parent")]);
    assert_eq!(first.status, 200, "{}", first.body);
    let parent_key = first.header("x-hekma-run-key").unwrap().to_string();
    wait_for_usage(&engine, ("binding:openai", "parent"), 10);
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let answer = post(port, "/openai/chat", &[("x-hekma-run-key", &parent_key)]);
        if answer.status == 402 {
            break;
        }
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert!(Instant::now() < deadline, "block never fenced the parent");
        std::thread::sleep(Duration::from_millis(50));
    }
    let served = upstream.served().len();
    // A child announced beneath the fenced parent's key: 402, nothing
    // forwarded, and the child's pair rides the refusal.
    let fenced = post(
        port,
        "/openai/chat",
        &[
            ("x-hekma-run-key", &parent_key),
            ("x-hekma-announce", "kid"),
        ],
    );
    assert_eq!(fenced.status, 402, "{}", fenced.body);
    assert_eq!(fenced.error_type(), "hekma_budget_block");
    assert!(fenced
        .header("x-hekma-run-key")
        .is_some_and(|key| key.starts_with("hk_run_") && key != parent_key));
    assert!(fenced.header("x-hekma-refresh").is_some());
    assert_eq!(upstream.served().len(), served);
    assert!(runs(&engine).iter().any(|run| run
        .identity
        .as_ref()
        .is_some_and(|(ns, id)| ns.starts_with("run:") && id == "kid")));
}

/// Poll until the Run `identity` has `status`, returning it.
fn wait_for_status(engine: &Engine, identity: (&str, &str), status: &str) -> RunSummary {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let found = runs(engine).into_iter().find(|run| {
            run.identity
                .as_ref()
                .is_some_and(|(ns, id)| ns == identity.0 && id == identity.1)
                && run.record.status.as_str() == status
        });
        if let Some(run) = found {
            return run;
        }
        assert!(
            Instant::now() < deadline,
            "no Run {identity:?} became {status}: {:?}",
            runs(engine)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Story 23-2: the sweeper over a real proxy, with second-scale windows —
/// an announced Run whose Lease lapses goes `silent` (served all the
/// while), a call brings it back to `active`, and past the silent window
/// it ends (`silent-window`) with its key revoked at once; the identity's
/// next announce creates a new Run.
#[test]
fn the_sweeper_silences_renews_and_ends_an_announced_run() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                leases: hekma_engine::LeaseOptions {
                    lease_secs: 1,
                    wire_inactivity_secs: 1,
                    silent_window_secs: 3,
                    sweep_interval_secs: 1,
                },
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    // The unattributed Run (an unlabelled binding's plain call) holds no
    // Lease: it ends by inactivity too, and is recreated on the next call.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let first = post(port, "/openai/chat", &[("x-hekma-announce", "job")]);
    assert_eq!(first.status, 200, "{}", first.body);
    let key = first.header("x-hekma-run-key").unwrap().to_string();
    let identity = ("binding:openai", "job");
    let silent = wait_for_status(&engine, identity, "silent");
    // Silence never stops anything: the next call is served and lifts it.
    let call = post(port, "/openai/chat", &[("x-hekma-run-key", &key)]);
    assert_eq!(call.status, 200, "{}", call.body);
    let active = wait_for_status(&engine, identity, "active");
    assert_eq!(active.record.run_id, silent.record.run_id);
    // Left alone: silent again, then ended past the silent window.
    let ended = wait_for_status(&engine, identity, "ended");
    assert_eq!(ended.record.run_id, silent.record.run_id);
    assert_eq!(ended.record.end_cause.as_deref(), Some("silent-window"));
    let refused = post(port, "/openai/chat", &[("x-hekma-run-key", &key)]);
    assert_eq!(refused.status, 401, "{}", refused.body);
    assert_eq!(refused.error_type(), "hekma_credential_revoked");
    // The identity's next announce is a new Run, with a new pair.
    let again = post(port, "/openai/chat", &[("x-hekma-announce", "job")]);
    assert_eq!(again.status, 200);
    assert!(again
        .header("x-hekma-run-key")
        .is_some_and(|fresh| fresh != key));
    let reborn = wait_for_status(&engine, identity, "active");
    assert_ne!(reborn.record.run_id, ended.record.run_id);
    let unattributed = ("proxy", "unattributed");
    let gone = wait_for_status(&engine, unattributed, "ended");
    assert_eq!(gone.record.end_cause.as_deref(), Some("silent-window"));
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let fresh = wait_for_status(&engine, unattributed, "active");
    assert_ne!(fresh.record.run_id, gone.record.run_id);
}

/// The Operator's stored sweep settings reach a live sweeper at its next
/// tick: with the engine's own windows at ten minutes nothing is swept; after
/// a stored change the unattributed (wire) Run goes `silent` with the
/// `going-silent` Anomaly naming when it ends, a call clears it, and past the
/// silent window it ends.
#[test]
fn the_sweeper_follows_the_stored_windows_at_its_next_tick() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                leases: hekma_engine::LeaseOptions {
                    lease_secs: 60,
                    wire_inactivity_secs: 600,
                    silent_window_secs: 600,
                    sweep_interval_secs: 1,
                },
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let unattributed = ("proxy", "unattributed");
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_status(&engine, unattributed, "active");
    let facade = engine.blocking();
    // Before any change: the engine's own windows, the `wire` scope, never set.
    let view = facade.lease_settings().unwrap();
    assert_eq!(
        (view.wire_inactivity_secs, view.silent_window_secs),
        (600, 600)
    );
    assert_eq!(view.sweep_scope, hekma_engine::SweepScope::Wire);
    assert_eq!(view.updated_at, None);
    // Refused: a window of 0, one past 30 days, an empty change.
    for change in [
        hekma_engine::LeaseSettingsChange {
            wire_inactivity_secs: Some(0),
            ..Default::default()
        },
        hekma_engine::LeaseSettingsChange {
            silent_window_secs: Some(hekma_engine::SWEEP_WINDOW_MAX_SECS + 1),
            ..Default::default()
        },
        hekma_engine::LeaseSettingsChange::default(),
    ] {
        assert_eq!(
            facade.set_lease_settings(change).unwrap_err().code(),
            "invalid-sweep"
        );
    }
    assert_eq!(facade.lease_settings().unwrap(), view, "nothing changed");
    let set = facade
        .set_lease_settings(hekma_engine::LeaseSettingsChange {
            wire_inactivity_secs: Some(1),
            silent_window_secs: Some(5),
            sweep_scope: None,
        })
        .unwrap();
    assert_eq!((set.wire_inactivity_secs, set.silent_window_secs), (1, 5));
    assert!(set.updated_at.is_some());
    // The next tick reads it: silent, flagged, naming its end.
    let silent = wait_for_status(&engine, unattributed, "silent");
    assert_eq!(silent.record.run_id, run.record.run_id);
    assert_eq!(
        silent.record.anomalies,
        vec![hekma_engine::Anomaly::GoingSilent]
    );
    let shown = facade.run(silent.record.run_id.as_str()).unwrap();
    assert!(shown.silent_ends_at.is_some(), "{shown:?}");
    assert_eq!(silent.silent_ends_at, shown.silent_ends_at);
    // A call lifts it, and the flag with it.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let active = wait_for_status(&engine, unattributed, "active");
    assert!(active.record.anomalies.is_empty(), "{:?}", active.record);
    // Left alone again: it ends, carrying no live flag.
    let ended = wait_for_status(&engine, unattributed, "ended");
    assert_eq!(ended.record.end_cause.as_deref(), Some("silent-window"));
    assert!(ended.record.anomalies.is_empty(), "{:?}", ended.record);
}

/// Story 24-3: a Lease that lapses while no host runs is swept by the next
/// one from the stored Lease: the Run goes `silent` once (one status
/// change, never re-issued on later sweeps), and the restart itself renews
/// nothing.
#[test]
fn a_lease_that_lapses_while_no_host_runs_goes_silent_once_at_the_next_start() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let options = || EngineOptions {
        metering_proxy: MeteringProxyOptions {
            leases: hekma_engine::LeaseOptions {
                lease_secs: 2,
                wire_inactivity_secs: 600,
                silent_window_secs: 600,
                sweep_interval_secs: 1,
            },
            ..MeteringProxyOptions::default()
        },
        ..EngineOptions::default()
    };
    let identity = ("binding:openai", "nightly");
    let (run_id, lease) = {
        let engine =
            Engine::open_with_options(Some(state.path().to_path_buf()), options()).unwrap();
        let port = engine.metering_proxy().unwrap().port;
        bind(&engine, "openai", "/openai", &upstream.base(), &[]);
        let call = post(port, "/openai/chat", &[("x-hekma-announce", "nightly")]);
        assert_eq!(call.status, 200, "{}", call.body);
        let run = wait_for_status(&engine, identity, "active");
        let view = engine.blocking().run(run.record.run_id.as_str()).unwrap();
        (run.record.run_id.clone(), view.lease_expires_at)
        // The host goes away with the Lease still held.
    };
    assert!(lease.is_some());
    // The Lease lapses while no host runs.
    std::thread::sleep(Duration::from_secs(3));
    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), options()).unwrap();
    let silent = wait_for_status(&engine, identity, "silent");
    assert_eq!(silent.record.run_id, run_id);
    let view = engine.blocking().run(run_id.as_str()).unwrap();
    assert_eq!(view.lease_expires_at, lease, "the restart renewed nothing");
    // Later sweeps re-issue nothing.
    std::thread::sleep(Duration::from_secs(3));
    let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
    let silenced: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM outbox WHERE event LIKE '%\"kind\":\"run\"%' \
             AND event LIKE '%\"change\":\"status-changed\"%' AND event LIKE ?1 \
             AND event LIKE '%\"status\":\"silent\"%'",
            [format!("%{}%", run_id.as_str())],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(silenced, 1, "one silent change, never re-issued");
}

/// Story 23-2: concurrent first announces of one identity converge on ONE
/// Run and exactly one minted pair (the writer serializes the claims).
#[test]
fn concurrent_first_announces_converge_on_one_run_and_one_pair() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let answers: Vec<Answer> = std::thread::scope(|scope| {
        let calls: Vec<_> = (0..50)
            .map(|_| {
                scope.spawn(move || post(port, "/openai/chat", &[("x-hekma-announce", "same")]))
            })
            .collect();
        calls.into_iter().map(|call| call.join().unwrap()).collect()
    });
    assert!(answers.iter().all(|answer| answer.status == 200));
    let minted = answers
        .iter()
        .filter(|answer| answer.header("x-hekma-run-key").is_some())
        .count();
    assert_eq!(minted, 1, "exactly one pair is issued");
    let matching = runs(&engine)
        .into_iter()
        .filter(|run| {
            run.identity
                .as_ref()
                .is_some_and(|(ns, id)| ns == "binding:openai" && id == "same")
        })
        .count();
    assert_eq!(matching, 1, "exactly one Run");
}

/// Story 23-2: the engine's announce facade (what the Control API's
/// announce, heartbeat and close routes call): a credential resolves, an
/// announce creates then renews, heartbeat and close act on the Run it
/// created, and a revoked or unknown credential is refused.
#[test]
fn the_engine_announce_facade_resolves_creates_renews_and_closes() {
    use hekma_engine::{AnnounceCredentialState, BindingCredentialClass, LeaseActor, RunError};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, _port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let facade = engine.blocking();
    let issued = facade
        .issue_binding_credential("openai", BindingCredentialClass::Announce)
        .unwrap();
    let token = issued.token.expose_secret().to_string();
    let AnnounceCredentialState::Active(credential) = facade.announce_credential(&token).unwrap()
    else {
        panic!("the issued credential resolves");
    };
    assert_eq!(credential.binding, "openai");
    let shown = format!("{credential:?}");
    assert!(shown.contains(&credential.token_id) && !shown.contains(&token));
    // Other shapes, and a value never issued, are unknown.
    for other in [
        format!("hk_run_{}", "9".repeat(52)),
        format!("hk_ann_{}", "9".repeat(52)),
        "not-a-token".to_string(),
    ] {
        assert_eq!(
            facade.announce_credential(&other).unwrap(),
            AnnounceCredentialState::Unknown
        );
    }
    let created = facade
        .announce(
            credential.clone(),
            "job",
            vec![("step".into(), "plan".into())],
        )
        .unwrap();
    assert!(created.created && created.credentials.is_some());
    assert!(created.view.lease_expires_at.is_some());
    let run_id = created.view.record.run_id.as_str().to_string();
    let renewed = facade
        .announce(credential.clone(), "job", Vec::new())
        .unwrap();
    assert!(!renewed.created && renewed.credentials.is_none());
    assert_eq!(renewed.view.record.run_id.as_str(), run_id);
    assert!(matches!(
        facade.announce(credential.clone(), "has space", Vec::new()),
        Err(RunError::Invalid { .. })
    ));
    let by = LeaseActor::Announcer(credential.clone());
    let beat = facade.heartbeat(by.clone(), &run_id).unwrap();
    assert!(beat.last_activity_at.is_some());
    let closed = facade.close_run_by(by, &run_id).unwrap();
    assert_eq!(closed.record.status.as_str(), "ended");
    // Revoked: resolved as revoked, and an announce in flight is refused
    // inside its job.
    facade
        .revoke_binding_credential("openai", BindingCredentialClass::Announce)
        .unwrap();
    assert_eq!(
        facade.announce_credential(&token).unwrap(),
        AnnounceCredentialState::Revoked
    );
    assert!(matches!(
        facade.announce(credential.clone(), "job-2", Vec::new()),
        Err(RunError::CredentialRevoked)
    ));
    // The binding gone, its credentials with it.
    facade.delete_binding("openai").unwrap();
    assert!(matches!(
        facade.announce(credential, "job-3", Vec::new()),
        Err(RunError::CredentialUnknown)
    ));
}

/// Story 23-2: an announce that cannot claim (here a Caller label on a key
/// the binding sets) stays on the binding's Run, served, and issues
/// nothing; under `enforce` an announcing call is served while a plain one
/// is refused. The OTLP counter files each where the docs say: the refused
/// one under `refused`, the announcing one — served, though no Hekma
/// credential identified it — under `served`.
#[test]
fn a_refused_claim_stays_on_the_binding_and_enforce_serves_an_announce() {
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let bound = post(
        port,
        "/openai/chat",
        &[("x-hekma-announce", "job"), ("x-hekma-labels", "team=edge")],
    );
    assert_eq!(bound.status, 200, "{}", bound.body);
    assert!(bound.header("x-hekma-run-key").is_none());
    wait_for_usage(&engine, ("binding", "openai"), 10);
    assert!(!runs(&engine).iter().any(|run| run
        .identity
        .as_ref()
        .is_some_and(|(ns, _)| ns == "binding:openai")));
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "strict".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    scent_check: Some(hekma_engine::ScentCheckMode::Enforce),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let plain = post(port, "/openai/chat", &[]);
        if plain.status == 401 {
            assert_eq!(plain.error_type(), "hekma_unscented_call");
            break;
        }
        assert!(Instant::now() < deadline, "enforce never applied");
        std::thread::sleep(Duration::from_millis(50));
    }
    // Before the announcing call: under `off` nothing counted, and the
    // refused plain call(s) are `refused`.
    let before = engine.export_counters();
    assert_eq!(before.unscented_served, 0, "off counts nothing");
    assert!(before.unscented_refused >= 1, "{before:?}");
    let announced = post(port, "/openai/chat", &[("x-hekma-announce", "strict-job")]);
    assert_eq!(announced.status, 200, "{}", announced.body);
    let key = announced.header("x-hekma-run-key").unwrap().to_string();
    let after = engine.export_counters();
    assert_eq!(
        (after.unscented_served, after.unscented_refused),
        (1, before.unscented_refused),
        "the announcing call is served and counted `served`, not `refused`"
    );
    assert_eq!(
        post(port, "/openai/chat", &[("x-hekma-run-key", &key)]).status,
        200
    );
    let scented = engine.export_counters();
    assert_eq!(
        (scented.unscented_served, scented.unscented_refused),
        (1, before.unscented_refused),
        "a call that presents the minted Run Key is scented, so counted in neither"
    );
}

// ---------------------------------------------------------------------------
// Story 23-3: inbound telemetry through the engine facade.
// ---------------------------------------------------------------------------

fn announce_credential(engine: &Engine, binding: &str) -> hekma_engine::AnnounceCredential {
    let facade = engine.blocking();
    let issued = facade
        .issue_binding_credential(binding, hekma_engine::BindingCredentialClass::Announce)
        .unwrap();
    match facade
        .announce_credential(issued.token.expose_secret())
        .unwrap()
    {
        hekma_engine::AnnounceCredentialState::Active(credential) => credential,
        other => panic!("not active: {other:?}"),
    }
}

fn report(
    credential: &hekma_engine::AnnounceCredential,
    id: &str,
    labels: &[(&str, &str)],
    points: &[(&str, u64)],
) -> hekma_engine::TelemetryReport {
    hekma_engine::TelemetryReport {
        credential: credential.clone(),
        external_id: id.to_string(),
        labels: labels
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        points: points
            .iter()
            .map(|(t, v)| hekma_engine::TelemetryPoint {
                token_type: hekma_engine::TelemetryTokenType::from_wire(t).unwrap(),
                value: *v,
                model: Some("gpt-demo".to_string()),
            })
            .collect(),
    }
}

/// One stored usage row: `(input, output, cached, source, call id)`.
type UsageRow = (i64, i64, Option<i64>, String, Option<String>);

/// The usage rows a Run holds.
fn usage_rows(state: &TempDir, run: &str) -> Vec<UsageRow> {
    let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT input_tokens, output_tokens, cached_tokens, metering_source, call_id \
             FROM usage_events WHERE run_id = ?1 ORDER BY id",
        )
        .unwrap();
    stmt.query_map([run], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        ))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// Story 23-3: a first post creates one `observed` Run in the credential's
/// binding namespace with a Lease and no Run Key; cumulative counts commit
/// their forward difference as `telemetry-reported` rows; a restart
/// re-bases; a repeat commits nothing; a bound-key Caller label is skipped.
#[test]
fn telemetry_creates_an_observed_run_and_commits_only_forward_differences() {
    use hekma_engine::TelemetryOutcome;
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, _port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let credential = announce_credential(&engine, "openai");
    let facade = engine.blocking();
    let first = facade
        .ingest_telemetry(report(
            &credential,
            "job-7",
            &[("step", "plan"), ("team", "edge")],
            &[("input", 1200), ("cached", 100)],
        ))
        .unwrap();
    let TelemetryOutcome::Committed {
        run,
        input,
        cached,
        skipped_labels,
        rebased,
        ..
    } = first
    else {
        panic!("{first:?}")
    };
    assert_eq!(
        (input, cached, skipped_labels, rebased),
        (1200, 100, 1, false)
    );
    assert_eq!(run.record.control_depth.as_str(), "observed");
    assert!(!run.record.wire_path);
    assert!(run.lease_expires_at.is_some());
    assert!(run
        .labels
        .iter()
        .any(|l| l.key == "team" && l.value == "core"));
    assert!(run.labels.iter().any(|l| l.key == "step"));
    assert!(!run.labels.iter().any(|l| l.value == "edge"));
    let run_id = run.record.run_id.as_str().to_string();
    assert!(
        facade.run_keys(&run_id).unwrap().is_empty(),
        "telemetry never issues a Run Key"
    );
    // The second post: only the forward difference.
    let second = facade
        .ingest_telemetry(report(
            &credential,
            "job-7",
            &[],
            &[("input", 1500), ("cached", 100)],
        ))
        .unwrap();
    let TelemetryOutcome::Committed {
        run, input, cached, ..
    } = second
    else {
        panic!("{second:?}")
    };
    assert_eq!((input, cached), (300, 0));
    assert_eq!(run.record.run_id.as_str(), run_id, "one identity, one Run");
    assert_eq!(run.usage.input_tokens, 1500);
    assert_eq!(run.usage.estimate.to_string(), "estimated");
    // A restart re-bases; a repeat commits nothing.
    let third = facade
        .ingest_telemetry(report(&credential, "job-7", &[], &[("input", 200)]))
        .unwrap();
    assert!(matches!(
        third,
        TelemetryOutcome::Committed {
            input: 200,
            rebased: true,
            ..
        }
    ));
    let repeat = facade
        .ingest_telemetry(report(&credential, "job-7", &[], &[("input", 200)]))
        .unwrap();
    assert!(
        matches!(repeat, TelemetryOutcome::NoDelta { .. }),
        "{repeat:?}"
    );
    let listed = runs(&engine)
        .into_iter()
        .find(|r| r.record.run_id.as_str() == run_id)
        .unwrap();
    assert_eq!(listed.usage.input_tokens, 1700);
    drop(engine);
    let rows = usage_rows(&state, &run_id);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows
        .iter()
        .all(|(_, _, _, source, call)| source == "telemetry-reported" && call.is_none()));
    assert_eq!(rows[0].0, 1200);
    assert_eq!(rows[1].0, 300);
    assert_eq!(rows[2].0, 200);
}

/// Story 23-3: a Run with a wire path keeps per-call metering — its
/// telemetry is skipped (the Lease still renews); a revoked credential is
/// refused; a malformed id is refused before any write; and a `block`
/// Policy on an observed Run acts as `warn` with the depth fallback.
#[test]
fn telemetry_skips_wire_runs_and_breaches_observed_runs_as_warn() {
    use hekma_engine::{RunError, TelemetryOutcome};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    engine
        .blocking()
        .create_policy(
            PolicyChange {
                name: "core-cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(1000),
                    breach_action: Some(BreachAction::Block),
                    ..PolicyLimits::default()
                },
                ..PolicyChange::default()
            },
            false,
        )
        .unwrap();
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let credential = announce_credential(&engine, "openai");
    let facade = engine.blocking();
    // A Run on the wire: announced through the proxy, metered per call.
    assert_eq!(
        post(port, "/openai/chat", &[("x-hekma-announce", "wired")]).status,
        200
    );
    let wired = wait_for_usage(&engine, ("binding:openai", "wired"), 10);
    let skipped = facade
        .ingest_telemetry(report(
            &credential,
            "wired",
            &[],
            &[("input", 5000), ("output", 9)],
        ))
        .unwrap();
    assert!(
        matches!(skipped, TelemetryOutcome::SkippedWireRun { points: 2, .. }),
        "{skipped:?}"
    );
    let after = runs(&engine)
        .into_iter()
        .find(|r| r.record.run_id == wired.record.run_id)
        .unwrap();
    assert_eq!(
        after.usage.input_tokens, wired.usage.input_tokens,
        "never summed"
    );
    // An observed Run crossing a `block` Policy ceiling: `warn` + fallback.
    facade
        .ingest_telemetry(report(&credential, "observed", &[], &[("input", 1200)]))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let observed = loop {
        let found = runs(&engine)
            .into_iter()
            .find(|r| r.identity.as_ref().is_some_and(|(_, id)| id == "observed"));
        if let Some(run) = found.filter(|r| {
            let anomalies: Vec<&str> = r.record.anomalies.iter().map(|a| a.as_str()).collect();
            anomalies.contains(&"breach") && anomalies.contains(&"depth-fallback")
        }) {
            break run;
        }
        assert!(
            Instant::now() < deadline,
            "no breach with the depth fallback"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(
        observed.record.status.as_str(),
        "active",
        "nothing is stopped"
    );
    // Refusals.
    assert!(matches!(
        facade.ingest_telemetry(report(&credential, "has space", &[], &[("input", 1)])),
        Err(RunError::Invalid { .. })
    ));
    facade
        .revoke_binding_credential("openai", hekma_engine::BindingCredentialClass::Announce)
        .unwrap();
    assert!(matches!(
        facade.ingest_telemetry(report(&credential, "observed", &[], &[("input", 1300)])),
        Err(RunError::CredentialRevoked)
    ));
}

// ---------------------------------------------------------------------------
// Story 23-4: hold, release, reroute and reject at the metering proxy.
// ---------------------------------------------------------------------------

/// The open Run with `identity`.
fn run_with(engine: &Engine, identity: (&str, &str)) -> RunSummary {
    runs(engine)
        .into_iter()
        .find(|run| {
            run.identity
                .as_ref()
                .is_some_and(|(ns, id)| ns == identity.0 && id == identity.1)
        })
        .unwrap_or_else(|| panic!("no Run {identity:?}"))
}

/// The calls the calls store holds for a Run: `(disposition, hold_end)`,
/// once at least `expected` are recorded.
fn call_dispositions(
    engine: &Engine,
    run_id: &str,
    expected: usize,
) -> Vec<(String, Option<String>)> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let listed = engine
            .blocking()
            .list_calls(CallsQuery {
                run: Some(run_id.to_string()),
                limit: 100,
                ..CallsQuery::default()
            })
            .unwrap();
        let items: Vec<(String, Option<String>)> = listed
            .items
            .iter()
            .map(|call| (call.disposition.as_str().to_string(), call.hold_end.clone()))
            .collect();
        if items.len() >= expected || Instant::now() > deadline {
            return items;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// How many open calls the head calls segment lists, and how many of them
/// are marked as parked at a hold.
fn open_call_marks(state: &TempDir) -> (i64, i64) {
    let segment = std::fs::read_dir(state.path().join("calls"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "db"))
        .expect("the calls segment");
    let calls = rusqlite::Connection::open(&segment).unwrap();
    calls
        .query_row(
            "SELECT count(*), count(held_at) FROM open_calls",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
}

/// A call is marked as parked while it waits at a hold, and the mark is
/// cleared when the hold releases it, so a host killed while the call is in
/// flight closes it as an in-flight call (`crash`/`pass`), not as a held one.
#[test]
fn a_released_call_in_flight_is_no_longer_marked_as_parked() {
    use hekma_engine::DispositionVerb;
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start_with(Reply::Slow(Duration::from_secs(4)));
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    let run_id = run.record.run_id.as_str().to_string();
    let facade = engine.blocking();
    facade
        .set_disposition(&run_id, DispositionVerb::Hold, "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let served = upstream.served().len();
    let call = std::thread::spawn(move || post(port, "/openai/chat/parked", &[]));
    let wait_for = |what: &str, done: &dyn Fn((i64, i64)) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let marks = open_call_marks(&state);
            if done(marks) {
                return;
            }
            assert!(Instant::now() < deadline, "{what}: {marks:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    wait_for("the parked call is marked", &|(open, held)| {
        open == 1 && held == 1
    });
    facade
        .set_disposition(&run_id, DispositionVerb::Release, "operator")
        .unwrap();
    // Forwarded and waiting on the slow upstream: open, no longer parked.
    let deadline = Instant::now() + Duration::from_secs(10);
    while upstream.served().len() <= served {
        assert!(Instant::now() < deadline, "the call was never forwarded");
        std::thread::sleep(Duration::from_millis(25));
    }
    wait_for("the released call's mark is cleared", &|(open, held)| {
        open == 1 && held == 0
    });
    assert_eq!(call.join().unwrap().status, 200);
}

#[test]
fn a_held_run_parks_its_calls_and_release_forwards_them_all() {
    use hekma_engine::DispositionVerb;
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    let run_id = run.record.run_id.as_str().to_string();
    let facade = engine.blocking();
    let held = facade
        .set_disposition(&run_id, DispositionVerb::Hold, "operator")
        .unwrap();
    assert!(held.changed && held.reasons == vec!["hold".to_string()]);
    assert_eq!(
        run_with(&engine, ("binding", "openai"))
            .record
            .status
            .as_str(),
        "held"
    );
    // The snapshot carries the hold before the next call arrives.
    std::thread::sleep(Duration::from_millis(300));
    let served = upstream.served().len();
    let calls: Vec<_> = (0..3)
        .map(|n| {
            let path = format!("/openai/chat/{n}");
            let handle = std::thread::spawn(move || post(port, &path, &[]));
            // Arrival order: each call is parked before the next is sent.
            std::thread::sleep(Duration::from_millis(150));
            handle
        })
        .collect();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        upstream.served().len(),
        served,
        "nothing is forwarded while held"
    );
    // A safe method passes a hold? No: a hold parks every method but the
    // fence's exempt ones.
    let listing = send(port, "GET /openai/models HTTP/1.1", &[], None);
    assert_eq!(listing.status, 200);
    let released = facade
        .set_disposition(&run_id, DispositionVerb::Release, "operator")
        .unwrap();
    assert!(released.changed && released.reasons.is_empty());
    for call in calls {
        assert_eq!(call.join().unwrap().status, 200);
    }
    // Released calls leave the queue in arrival order (pinned in
    // `hold.rs`), then are forwarded concurrently: the upstream may
    // receive them in any order, so only the set is checked here.
    let mut forwarded: Vec<String> = upstream
        .served()
        .iter()
        .skip(served + 1)
        .map(|seen| seen.request_line.clone())
        .collect();
    forwarded.sort();
    assert_eq!(
        forwarded,
        (0..3)
            .map(|n| format!("POST /v1/chat/{n} HTTP/1.1"))
            .collect::<Vec<_>>(),
        "every held call is forwarded once on release"
    );
    assert_eq!(
        run_with(&engine, ("binding", "openai"))
            .record
            .status
            .as_str(),
        "active"
    );
    let dispositions = call_dispositions(&engine, &run_id, 5);
    assert_eq!(
        dispositions
            .iter()
            .filter(|(_, end)| end.as_deref() == Some("released"))
            .count(),
        3,
        "{dispositions:?}"
    );
}

#[test]
fn reject_refuses_reroute_retargets_and_a_full_hold_queue_is_retryable() {
    use hekma_engine::{DispositionVerb, RouteSpec};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let backup = Upstream::start();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                max_held_per_run: 1,
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let facade = engine.blocking();
    facade
        .put_binding_route(
            "openai",
            RouteSpec {
                name: "backup".to_string(),
                upstream: backup.base(),
                custodied_key: None,
            },
        )
        .unwrap();
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run_id = wait_for_usage(&engine, ("binding", "openai"), 10)
        .record
        .run_id
        .as_str()
        .to_string();
    // Reroute: the call goes to the route's upstream, its own rest kept.
    facade
        .set_disposition(
            &run_id,
            DispositionVerb::Reroute(Some("openai/backup".to_string())),
            "operator",
        )
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    assert_eq!(backup.served().len(), 1);
    assert!(backup.served()[0].request_line.starts_with("POST /v1/chat"));
    // An unknown route is refused at set time.
    assert!(facade
        .set_disposition(
            &run_id,
            DispositionVerb::Reroute(Some("openai/nope".into())),
            "operator"
        )
        .is_err());
    facade
        .set_disposition(&run_id, DispositionVerb::Reroute(None), "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let before = upstream.served().len();
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    assert_eq!(
        upstream.served().len(),
        before + 1,
        "back on its own upstream"
    );
    // A full hold queue: one parked, the next refused retryably.
    facade
        .set_disposition(&run_id, DispositionVerb::Hold, "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let parked = std::thread::spawn(move || post(port, "/openai/chat", &[]));
    std::thread::sleep(Duration::from_millis(300));
    let full = post(port, "/openai/chat", &[]);
    assert_eq!(full.status, 503, "{}", full.body);
    assert_eq!(full.error_type(), "hekma_hold_full");
    assert_eq!(full.header("x-should-retry"), Some("true"));
    // Reject wins over the hold: the parked call and new calls get the
    // non-retryable 402; a safe method still passes.
    facade
        .set_disposition(&run_id, DispositionVerb::Reject, "operator")
        .unwrap();
    let rejected = parked.join().unwrap();
    assert_eq!(rejected.status, 402, "{}", rejected.body);
    assert_eq!(rejected.error_type(), "hekma_run_reject");
    assert_eq!(rejected.header("x-should-retry"), Some("false"));
    let fresh = post(port, "/openai/chat", &[]);
    assert_eq!(fresh.error_type(), "hekma_run_reject");
    assert_eq!(
        send(port, "GET /openai/models HTTP/1.1", &[], None).status,
        200
    );
    let dispositions = call_dispositions(&engine, &run_id, 7);
    assert!(
        dispositions.contains(&("reject".to_string(), Some("rejected".to_string()))),
        "{dispositions:?}"
    );
    assert!(
        dispositions.contains(&("hold".to_string(), None)),
        "the hold-full refusal"
    );
    assert!(dispositions.iter().any(|(d, _)| d == "reroute"));
}

#[test]
fn disposition_verbs_need_a_wire_path_and_an_open_run() {
    use hekma_engine::{DispositionVerb, RunError};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let facade = engine.blocking();
    // An observed Run (from telemetry) fails fast naming its depth.
    let issued = facade
        .issue_binding_credential("openai", hekma_engine::BindingCredentialClass::Announce)
        .unwrap();
    let hekma_engine::AnnounceCredentialState::Active(credential) = facade
        .announce_credential(issued.token.expose_secret())
        .unwrap()
    else {
        panic!("credential")
    };
    let outcome = facade
        .ingest_telemetry(hekma_engine::TelemetryReport {
            credential,
            external_id: "tel".into(),
            labels: Vec::new(),
            points: vec![hekma_engine::TelemetryPoint {
                token_type: hekma_engine::TelemetryTokenType::Input,
                value: 1,
                model: None,
            }],
        })
        .unwrap();
    let hekma_engine::TelemetryOutcome::Committed { run, .. } = outcome else {
        panic!("{outcome:?}")
    };
    let refused = facade
        .set_disposition(
            run.record.run_id.as_str(),
            DispositionVerb::Hold,
            "operator",
        )
        .unwrap_err();
    assert!(
        matches!(refused, RunError::VerbUnavailable { .. }),
        "{refused:?}"
    );
    assert!(refused.to_string().contains("observed"));
    // An unknown Run, and an ended one.
    assert!(matches!(
        facade.set_disposition("run_NONE", DispositionVerb::Hold, "operator"),
        Err(RunError::NotFound { .. })
    ));
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let wire = wait_for_usage(&engine, ("proxy", "unattributed"), 10);
    facade.close_run(wire.record.run_id.as_str()).unwrap();
    assert!(matches!(
        facade.set_disposition(
            wire.record.run_id.as_str(),
            DispositionVerb::Reject,
            "operator"
        ),
        Err(RunError::RunEnded { .. })
    ));
}

/// Story 23-4 (R1.7): a call parked under a Run Key that is revoked
/// before the release is refused with the revoked-key 401, never
/// forwarded; a graceful stop answers a parked call with the retryable
/// interruption.
#[test]
fn a_parked_call_is_re_validated_at_release_and_a_stop_interrupts_it() {
    use hekma_engine::DispositionVerb;
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let first = post(port, "/openai/chat", &[("x-hekma-announce", "job")]);
    let key = first.header("x-hekma-run-key").unwrap().to_string();
    let run_id = wait_for_usage(&engine, ("binding:openai", "job"), 10)
        .record
        .run_id
        .as_str()
        .to_string();
    let facade = engine.blocking();
    facade
        .set_disposition(&run_id, DispositionVerb::Hold, "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let served = upstream.served().len();
    let presented = key.clone();
    let parked =
        std::thread::spawn(move || post(port, "/openai/chat", &[("x-hekma-run-key", &presented)]));
    std::thread::sleep(Duration::from_millis(400));
    facade.revoke_run_keys(&run_id, true).unwrap();
    facade
        .set_disposition(&run_id, DispositionVerb::Release, "operator")
        .unwrap();
    let answer = parked.join().unwrap();
    assert_eq!(answer.status, 401, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_credential_revoked");
    assert_eq!(upstream.served().len(), served, "never forwarded");
    // A graceful stop with a call parked: the retryable interruption.
    facade
        .set_disposition(&run_id, DispositionVerb::Hold, "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    // The announce names the held Run (a bare call would go to the
    // unattributed Run).
    let parked =
        std::thread::spawn(move || post(port, "/openai/chat", &[("x-hekma-announce", "job")]));
    std::thread::sleep(Duration::from_millis(400));
    facade.stop_metering_proxy(Duration::from_secs(2));
    let interrupted = parked.join().unwrap();
    assert_eq!(interrupted.status, 503, "{}", interrupted.body);
    assert_eq!(interrupted.error_type(), "hekma_hold_interrupted");
    assert_eq!(interrupted.header("x-should-retry"), Some("true"));
}

#[test]
fn a_parked_call_whose_client_leaves_records_a_hold_and_a_rerouted_release_goes_to_the_route() {
    // Story 23-4: a call dropped while parked is recorded as a held call
    // (`hold_end` disconnect, never forwarded); a held call released onto a
    // reroute goes to the route's upstream and ends `rerouted`.
    use hekma_engine::{DispositionVerb, RouteSpec};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let backup = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let facade = engine.blocking();
    facade
        .put_binding_route(
            "openai",
            RouteSpec {
                name: "backup".to_string(),
                upstream: backup.base(),
                custodied_key: None,
            },
        )
        .unwrap();
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let run = wait_for_usage(&engine, ("binding", "openai"), 10);
    let run_id = run.record.run_id.as_str().to_string();
    facade
        .set_disposition(&run_id, DispositionVerb::Hold, "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));

    // A parked call whose client hangs up.
    let body = r#"{"model":"m","messages":[]}"#;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "POST /openai/chat/gone HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(400));
    drop(stream);
    let dispositions = call_dispositions(&engine, &run_id, 2);
    assert!(
        dispositions.contains(&("hold".to_string(), Some("disconnect".to_string()))),
        "{dispositions:?}"
    );

    // A parked call released onto a reroute.
    let served = upstream.served().len();
    let parked = std::thread::spawn(move || post(port, "/openai/chat/later", &[]));
    std::thread::sleep(Duration::from_millis(400));
    facade
        .set_disposition(
            &run_id,
            DispositionVerb::Reroute(Some("openai/backup".to_string())),
            "operator",
        )
        .unwrap();
    facade
        .set_disposition(&run_id, DispositionVerb::Release, "operator")
        .unwrap();
    assert_eq!(parked.join().unwrap().status, 200);
    assert_eq!(
        upstream.served().len(),
        served,
        "never the binding's upstream"
    );
    assert_eq!(backup.served().len(), 1);
    let dispositions = call_dispositions(&engine, &run_id, 3);
    assert!(
        dispositions.contains(&("reroute".to_string(), Some("rerouted".to_string()))),
        "{dispositions:?}"
    );
}

#[test]
fn the_stored_identity_header_switch_applies_to_the_next_call_and_a_binding_overrides_it() {
    // Story 21-8: on by default; `set_proxy_identity_headers(false)` is
    // stored, published before it returns, and the very next call carries
    // neither header; a binding's own `on` wins over a stored `off`;
    // `inherit` follows the root again; a client's own `x-hekma-*` headers
    // never reach the upstream in either position; nothing but the run id
    // and labels is ever added.
    use hekma_engine::{BindingPatch, EngineEvent};
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let facade = engine.blocking();
    let settings = facade.proxy_settings().unwrap();
    assert!(settings.identity_headers && settings.stored_identity_headers);
    assert!(!settings.forced_by_flag);
    let sentinel = "SENTINEL-21-8-CONTENT";
    let client_headers = [("x-hekma-evil", sentinel), ("x-hekma-run-id", "run_FORGED")];
    let call = |n: usize| {
        assert_eq!(post(port, "/openai/chat", &client_headers).status, 200);
        upstream.served()[n].clone()
    };
    let added = |seen: &Seen| -> Vec<String> {
        let mut names: Vec<String> = seen
            .headers
            .iter()
            .filter(|(key, _)| key.to_ascii_lowercase().starts_with("x-hekma-"))
            .map(|(key, _)| key.to_ascii_lowercase())
            .collect();
        names.sort();
        names
    };
    let no_sentinel = |seen: &Seen| {
        assert!(
            seen.headers
                .iter()
                .all(|(_, value)| !value.contains(sentinel) && !value.contains("hk_")),
            "{:?}",
            seen.headers
        );
    };

    let on = call(0);
    assert_eq!(added(&on), vec!["x-hekma-labels", "x-hekma-run-id"]);
    assert_eq!(on.header("x-hekma-labels"), Some("team=core"));
    assert!(on.header("x-hekma-run-id").unwrap().starts_with("run_"));
    assert_ne!(on.header("x-hekma-run-id"), Some("run_FORGED"));
    no_sentinel(&on);

    let mut events = engine.subscribe();
    let settings = facade.set_proxy_identity_headers(false).unwrap();
    assert!(!settings.identity_headers && !settings.stored_identity_headers);
    let off = call(1);
    assert!(added(&off).is_empty(), "{:?}", off.headers);
    no_sentinel(&off);
    let event = events.try_recv().expect("one proxy_setting event");
    match event {
        EngineEvent::ProxySetting(setting) => {
            assert_eq!(setting.setting, "identity-headers");
            assert_eq!(setting.value, "off");
        }
        other => panic!("{other:?}"),
    }

    // The binding's own setting wins over the stored root, then inherits.
    facade
        .update_binding(
            "openai",
            BindingPatch {
                identity_headers: Some(Some(true)),
                ..BindingPatch::default()
            },
        )
        .unwrap();
    assert_eq!(
        facade.binding("openai").unwrap().unwrap().identity_headers,
        Some(true)
    );
    assert_eq!(added(&call(2)), vec!["x-hekma-labels", "x-hekma-run-id"]);
    facade
        .update_binding(
            "openai",
            BindingPatch {
                identity_headers: Some(None),
                ..BindingPatch::default()
            },
        )
        .unwrap();
    assert!(added(&call(3)).is_empty());

    // Stored: a reopen of the state directory reads it.
    drop(engine);
    let (engine, port) = open(&state, true);
    assert!(!engine.blocking().proxy_settings().unwrap().identity_headers);
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    assert!(added(&upstream.served()[4]).is_empty());
}

#[test]
fn a_serve_flag_overrides_the_stored_identity_header_setting_for_its_run_only() {
    // Story 21-8: `Some(false)` over a stored `on` sends neither header and
    // reports `forced_by_flag`; the stored value is untouched.
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, false);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let settings = engine.blocking().proxy_settings().unwrap();
    assert!(!settings.identity_headers && settings.stored_identity_headers);
    assert!(settings.forced_by_flag);
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    assert!(upstream.served()[0].header("x-hekma-run-id").is_none());
    // A Run-route call has no binding: it follows the run's setting too,
    // and a stored change keeps the flag's value in force.
    let settings = engine.blocking().set_proxy_identity_headers(true).unwrap();
    assert!(!settings.identity_headers && settings.stored_identity_headers);
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    assert!(upstream.served()[1].header("x-hekma-run-id").is_none());
}

#[test]
fn a_proxied_calls_usage_event_carries_its_runs_depth_and_labels() {
    // Story 24-5: the usage event is stamped with its Run's context in the
    // job that commits it (the exporter reads it from the event).
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    let mut events = engine.subscribe();
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let deadline = Instant::now() + Duration::from_secs(10);
    let update = loop {
        match events.try_recv() {
            Ok(hekma_engine::EngineEvent::UsageUpdate(update)) => break update,
            Ok(_) => {}
            Err(_) => {
                assert!(Instant::now() < deadline, "no usage event");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    };
    assert_eq!(update.control_depth, Some(hekma_engine::ControlDepth::Wire));
    assert_eq!(
        update.labels,
        vec![("team".to_string(), "core".to_string())]
    );
    assert!(
        update.policies.contains(&"default".to_string()),
        "{:?}",
        update.policies
    );
    // The fields are additive: an older event without them still decodes.
    let mut wire = serde_json::to_value(&update).unwrap();
    for key in ["control_depth", "policies", "labels"] {
        wire.as_object_mut().unwrap().remove(key);
    }
    let older: hekma_engine::UsageUpdateEvent = serde_json::from_value(wire).unwrap();
    assert!(older.control_depth.is_none() && older.labels.is_empty());
}

// ---- An agent's pause parks its Runs' calls at the proxy ----

/// A pause the current OS honours: a real suspension on Unix, best-effort
/// on Windows.
const PAUSABLE: &str = "\n[capabilities.pause]\nlinux = \"guaranteed\"\n\
                        macos = \"guaranteed\"\nwindows = \"best-effort\"\n";

/// A manifest for the conformance `fake_agent` with engine-observed
/// metering (its Run gets a Run route); `extra` adds the pause capability,
/// the lifecycle commands or the `[drain]` section (none: pause is
/// unsupported).
fn write_agent_manifest(dir: &std::path::Path, extra: &str) {
    let bin = hekma_conformance::fake_agent_bin();
    let body = format!(
        r#"
contract_version = "1.1.0"

[adapter]
kind = "parkkind"

[lifecycle.start]
exec = {exec:?}
args = ["--linger-ms", "600000"]

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

[metering]
source = "engine-observed"

[config."metering.base_url"]
env = "OPENAI_BASE_URL"
{extra}
"#,
        exec = bin.to_string_lossy(),
    );
    std::fs::write(dir.join("adapter.toml"), body).unwrap();
}

/// The cooperative `[lifecycle.pause]`/`[lifecycle.resume]` pair, each the
/// `fake_agent` run with these arguments (a TOML array body).
fn lifecycle_commands(pause_args: &str, resume_args: &str) -> String {
    let bin = hekma_conformance::fake_agent_bin();
    let exec = bin.to_string_lossy();
    format!(
        "\n[lifecycle.pause]\nexec = {exec:?}\nargs = [{pause_args}]\n\
         \n[lifecycle.resume]\nexec = {exec:?}\nargs = [{resume_args}]\n"
    )
}

/// Register and start the agent `name` with its upstream at `upstream`;
/// returns its process-owning Run's id once its Run route forwards.
fn start_agent(
    engine: &Engine,
    port: u16,
    name: &str,
    manifest: &std::path::Path,
    upstream: &str,
    extra: &str,
) -> String {
    write_agent_manifest(manifest, extra);
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            name,
            &hekma_engine::AdapterRef::Manifest(manifest.to_path_buf()),
        )
        .unwrap();
    facade
        .set_config(name, "metering.upstream_base_url", upstream)
        .unwrap();
    // An engine-observed agent starts only when Hekma holds its provider
    // key; custody off, so the calls go with what the client sends.
    std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
    facade
        .set_config(name, "provider.api_key", "secret:HEKMA_TEST_PROVIDER_KEY")
        .unwrap();
    facade.set_config(name, "provider.custody", "off").unwrap();
    facade.start(name).unwrap();
    let owner = runs(engine)
        .into_iter()
        .find(|run| {
            run.record.process_owner
                && run.record.instance.as_deref() == Some(name)
                && run.record.status.as_str() != "ended"
        })
        .expect("the agent's Run")
        .record
        .run_id
        .as_str()
        .to_string();
    let route = format!("/_hekma/runs/{owner}/chat");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let answer = post(port, &route, &[]);
        if answer.status == 200 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the Run route never forwarded: {answer:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    owner
}

/// Open a child Run under `parent` with its Run Key; returns `(id, key)`.
fn child_with_key(engine: &Engine, parent: hekma_engine::RunParent) -> (String, String) {
    let mut request = hekma_engine::ChildRunRequest::under(parent);
    request.issue_credentials = true;
    let opened = engine
        .blocking()
        .open_child_run_as(hekma_engine::RunActor::Operator, request)
        .unwrap();
    let key = opened
        .credentials
        .expect("the pair is issued")
        .run_key()
        .expose_secret()
        .to_string();
    (opened.view.record.run_id.as_str().to_string(), key)
}

/// Poll until the Run `run_id` lists `count` held calls.
fn wait_for_held(engine: &Engine, run_id: &str, count: u64) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let held = runs(engine)
            .into_iter()
            .find(|run| run.record.run_id.as_str() == run_id)
            .map(|run| run.held_calls);
        if held == Some(count) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{run_id} never listed {count} held calls: {held:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

// Cites int-n2jn9c#ac1
// Cites int-n2jn9c#ac7
// Cites int-rd9ajj#ac1
#[test]
fn pausing_an_agent_parks_its_runs_calls_and_its_resume_forwards_them() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                max_held_per_run: 2,
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    // Another tool's route: a Run Key handed to it still names its Run.
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let owner = start_agent(
        &engine,
        port,
        "parker",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    let facade = engine.blocking();
    // Child B inside the agent, and B's child C; and a second such pair,
    // D and E, whose D is closed while the agent is paused.
    let (child, _) = child_with_key(&engine, hekma_engine::RunParent::Instance("parker".into()));
    let (grandchild, grandchild_key) = child_with_key(
        &engine,
        hekma_engine::RunParent::Run(hekma_engine::RunId::from_wire(child.clone())),
    );
    let (closing, _) = child_with_key(&engine, hekma_engine::RunParent::Instance("parker".into()));
    let (under_closing, under_closing_key) = child_with_key(
        &engine,
        hekma_engine::RunParent::Run(hekma_engine::RunId::from_wire(closing.clone())),
    );
    let route = format!("/_hekma/runs/{owner}/chat");
    assert_eq!(
        post(
            port,
            "/openai/chat",
            &[("x-hekma-run-key", &grandchild_key)]
        )
        .status,
        200,
        "served before the pause"
    );

    facade.pause("parker").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let served = upstream.served().len();
    // E's call parks, and D's close ends E: the call is answered with the
    // revoked-key refusal, never forwarded.
    let ending = call_in_background(port, "/openai/chat".to_string(), Some(under_closing_key));
    wait_for_held(&engine, &under_closing, 1);
    facade.close_run(&closing).unwrap();
    let answer = ending.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.status, 401, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_credential_revoked");
    let own: Vec<_> = (0..2)
        .map(|n| {
            let path = format!("/_hekma/runs/{owner}/chat/{n}");
            let handle = std::thread::spawn(move || post(port, &path, &[]));
            std::thread::sleep(Duration::from_millis(150));
            handle
        })
        .collect();
    let key = grandchild_key.clone();
    let helper =
        std::thread::spawn(move || post(port, "/openai/chat/helper", &[("x-hekma-run-key", &key)]));
    wait_for_held(&engine, &owner, 2);
    wait_for_held(&engine, &grandchild, 1);
    // The queue bound holds as for any hold.
    let full = post(port, &route, &[]);
    assert_eq!(full.status, 503, "{}", full.body);
    assert_eq!(full.error_type(), "hekma_hold_full");
    // The fence's exempt methods pass, as under a hold.
    let listing = send(
        port,
        &format!("GET /_hekma/runs/{owner}/models HTTP/1.1"),
        &[],
        None,
    );
    assert_eq!(listing.status, 200);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        upstream.served().len(),
        served + 1,
        "nothing but the exempt GET is forwarded while the agent is paused"
    );

    facade.resume("parker").unwrap();
    for call in own {
        assert_eq!(call.join().unwrap().status, 200);
    }
    assert_eq!(helper.join().unwrap().status, 200);
    let mut forwarded: Vec<String> = upstream
        .served()
        .iter()
        .skip(served)
        .map(|seen| seen.request_line.clone())
        .filter(|line| line.starts_with("POST"))
        .collect();
    forwarded.sort();
    assert_eq!(
        forwarded,
        vec![
            "POST /v1/chat/0 HTTP/1.1".to_string(),
            "POST /v1/chat/1 HTTP/1.1".to_string(),
            "POST /v1/chat/helper HTTP/1.1".to_string(),
        ],
        "every parked call is forwarded once on resume"
    );
    let dispositions = call_dispositions(&engine, &owner, 5);
    assert_eq!(
        dispositions
            .iter()
            .filter(|(disposition, end)| disposition == "pass" && end.as_deref() == Some("released"))
            .count(),
        2,
        "{dispositions:?}"
    );
    assert!(
        dispositions
            .iter()
            .any(|(disposition, end)| disposition == "hold" && end.is_none()),
        "the hold-full refusal: {dispositions:?}"
    );
    // A parked call is no stop-, pause- or block-class action of its own.
    let unauthorized: Vec<_> = hekma_conformance::sm7::audit_state_dir(state.path())
        .into_iter()
        .filter(|action| action.clause.is_none())
        .collect();
    assert!(unauthorized.is_empty(), "{unauthorized:?}");
    facade.stop("parker", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-n2jn9c#ac5
#[test]
fn stopping_a_paused_agent_answers_its_parked_calls_and_never_forwards_them() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let owner = start_agent(
        &engine,
        port,
        "stopper",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    let facade = engine.blocking();
    facade.pause("stopper").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let served = upstream.served().len();
    let route = format!("/_hekma/runs/{owner}/chat");
    let parked = std::thread::spawn(move || post(port, &route, &[]));
    wait_for_held(&engine, &owner, 1);
    // A drain takes only a running agent: a paused one is refused and its
    // calls stay parked.
    let refused = facade.drain("stopper", None).unwrap_err().to_string();
    assert!(refused.contains("paused"), "{refused}");
    wait_for_held(&engine, &owner, 1);
    facade
        .stop("stopper", Some(Duration::from_secs(5)))
        .unwrap();
    let answer = parked.join().unwrap();
    assert_eq!(answer.status, 401, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_credential_revoked");
    assert_eq!(upstream.served().len(), served, "never forwarded");
    let dispositions = call_dispositions(&engine, &owner, 2);
    assert!(
        dispositions
            .iter()
            .any(|(disposition, end)| disposition == "hold" && end.as_deref() == Some("rejected")),
        "{dispositions:?}"
    );
}

/// A call made on its own thread; the receiver yields its answer.
fn call_in_background(
    port: u16,
    path: String,
    key: Option<String>,
) -> std::sync::mpsc::Receiver<Answer> {
    let (send_answer, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let headers: Vec<(&str, &str)> = key
            .as_deref()
            .map(|key| vec![("x-hekma-run-key", key)])
            .unwrap_or_default();
        let _ = send_answer.send(post(port, &path, &headers));
    });
    answer
}

/// The Run `run_id` as the listing shows it.
fn listed(engine: &Engine, run_id: &str) -> RunSummary {
    runs(engine)
        .into_iter()
        .find(|run| run.record.run_id.as_str() == run_id)
        .unwrap_or_else(|| panic!("no Run {run_id}"))
}

/// The Run's stored status, read from the state database: a drain or a
/// resume in progress holds the engine's supervision lock.
fn stored_status(state: &TempDir, run_id: &str) -> String {
    rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .query_row(
            "SELECT status FROM runs WHERE run_id = ?1",
            [run_id],
            |row| row.get(0),
        )
        .unwrap()
}

/// Poll until `done`.
fn wait_until(what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

// Cites int-n2jn9c#ac2
#[test]
fn a_draining_agents_calls_are_served_so_the_drain_completes() {
    // A drain stops new work and lets the work in hand finish, model calls
    // included: its cooperative pause must not park them.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let extra = format!(
        "{}\n[drain]\ntimeout_ms = 20000\nidle_file = \"idle.sentinel\"\n",
        lifecycle_commands(
            "\"--touch\", \"pause.sentinel\"",
            "\"--touch\", \"resume.sentinel\""
        )
    );
    let owner = start_agent(
        &engine,
        port,
        "drainer",
        manifest.path(),
        &upstream.base(),
        &extra,
    );
    let route = format!("/_hekma/runs/{owner}/chat/last");
    std::thread::scope(|scope| {
        let drain = scope.spawn(|| engine.blocking().drain("drainer", None));
        wait_until("the drain's pause is recorded", || {
            stored_status(&state, &owner) == "held"
        });
        // The work in hand makes one more model call, then goes idle.
        let answer = call_in_background(port, route.clone(), None)
            .recv_timeout(Duration::from_secs(5))
            .expect("the draining agent's call was parked");
        assert_eq!(answer.status, 200, "{}", answer.body);
        std::fs::write(state.path().join("agents/drainer/idle.sentinel"), b"idle").unwrap();
        let report = drain.join().unwrap().unwrap();
        assert!(report.outcome.completed, "{:?}", report.outcome);
    });
}

// Cites int-n2jn9c#ac4
#[test]
fn a_cooperative_resume_lifts_the_parking_before_its_command_runs() {
    // The adapter's resume command may need a model call to finish.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let extra = lifecycle_commands(
        "\"--touch\", \"pause.sentinel\"",
        "\"--hang-before\", \"4000\", \"--touch\", \"resume.sentinel\"",
    );
    let owner = start_agent(
        &engine,
        port,
        "waker",
        manifest.path(),
        &upstream.base(),
        &extra,
    );
    engine.blocking().pause("waker").unwrap();
    let route = format!("/_hekma/runs/{owner}/chat");
    let parked = call_in_background(port, route.clone(), None);
    wait_for_held(&engine, &owner, 1);
    std::thread::scope(|scope| {
        let resume = scope.spawn(|| engine.blocking().resume("waker"));
        let answer = parked
            .recv_timeout(Duration::from_secs(3))
            .expect("still parked while the resume command runs");
        assert_eq!(answer.status, 200, "{}", answer.body);
        let needed = call_in_background(port, route.clone(), None)
            .recv_timeout(Duration::from_secs(3))
            .expect("the resume command's own call was parked");
        assert_eq!(needed.status, 200, "{}", needed.body);
        assert!(!resume.is_finished(), "both answered while the command ran");
        // Not marked running until the command succeeds.
        assert_eq!(stored_status(&state, &owner), "held");
        resume.join().unwrap().unwrap();
    });
    engine
        .blocking()
        .stop("waker", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-n2jn9c#ac4
#[test]
fn a_failed_cooperative_resume_parks_the_calls_again() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let extra = lifecycle_commands(
        "\"--touch\", \"pause.sentinel\"",
        "\"--exit-with\", \"1:3000\"",
    );
    let owner = start_agent(
        &engine,
        port,
        "sleeper",
        manifest.path(),
        &upstream.base(),
        &extra,
    );
    engine.blocking().pause("sleeper").unwrap();
    let route = format!("/_hekma/runs/{owner}/chat");
    std::thread::scope(|scope| {
        let resume = scope.spawn(|| engine.blocking().resume("sleeper"));
        std::thread::sleep(Duration::from_millis(500));
        let during = call_in_background(port, route.clone(), None)
            .recv_timeout(Duration::from_secs(2))
            .expect("parked while the resume command runs");
        assert_eq!(during.status, 200, "{}", during.body);
        let failed = resume.join().unwrap().unwrap_err().to_string();
        assert!(failed.contains("resume"), "{failed}");
    });
    // The agent is still paused: its next call is parked again.
    let served = upstream.served().len();
    let after = call_in_background(port, route.clone(), None);
    wait_for_held(&engine, &owner, 1);
    assert_eq!(upstream.served().len(), served);
    engine
        .blocking()
        .stop("sleeper", Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(
        after.recv_timeout(Duration::from_secs(10)).unwrap().status,
        401
    );
}

// Cites int-n2jn9c#ac3
#[test]
fn a_budget_pause_on_an_agent_that_cannot_be_paused_parks_its_calls() {
    // No pause capability: the breach's `pause` cannot act on the process,
    // so the proxy parking its calls is the whole pause.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let owner = start_agent(
        &engine,
        port,
        "spender",
        manifest.path(),
        &upstream.base(),
        "",
    );
    let facade = engine.blocking();
    let (child, _) = child_with_key(&engine, hekma_engine::RunParent::Instance("spender".into()));
    let (grandchild, grandchild_key) = child_with_key(
        &engine,
        hekma_engine::RunParent::Run(hekma_engine::RunId::from_wire(child.clone())),
    );
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    let ceiling = |tokens: u64| RunLimitChange {
        set: RunLimits {
            token_per_run: Some(tokens),
            breach_action: Some(BreachAction::Pause),
            ..RunLimits::default()
        },
        clear: Vec::new(),
    };
    facade
        .set_run_limits(
            vec![owner.clone()],
            ceiling(10),
            LimitActor::Operator,
            false,
        )
        .unwrap();
    assert!(!listed(&engine, &owner).latched.is_empty(), "breached");
    assert_eq!(
        listed(&engine, &owner).record.status.as_str(),
        "active",
        "the agent could not be paused"
    );
    let served = upstream.served().len();
    let own = call_in_background(port, format!("/_hekma/runs/{owner}/chat"), None);
    let helper = call_in_background(port, "/openai/chat".to_string(), Some(grandchild_key));
    wait_for_held(&engine, &owner, 1);
    wait_for_held(&engine, &grandchild, 1);
    assert_eq!(upstream.served().len(), served, "nothing is forwarded");
    // A release says the calls stay parked, and why.
    let released = facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Release, "operator")
        .unwrap();
    let why = released.still_parked.expect("still parked");
    assert!(why.contains("budget") && why.contains("ceiling"), "{why}");
    // Raising the ceiling lifts it.
    facade
        .set_run_limits(
            vec![owner.clone()],
            ceiling(1_000_000),
            LimitActor::Operator,
            false,
        )
        .unwrap();
    for answer in [own, helper] {
        let answer = answer.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(answer.status, 200, "{}", answer.body);
    }
    facade
        .stop("spender", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-n2jn9c#ac3
#[test]
fn an_operators_resume_of_a_budget_paused_agent_lets_its_calls_through() {
    // The budget's `pause` really paused this agent: the Operator's resume
    // means "go ahead and spend", so the breach no longer parks its calls.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let owner = start_agent(
        &engine,
        port,
        "capped",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    let facade = engine.blocking();
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    facade
        .set_run_limits(
            vec![owner.clone()],
            RunLimitChange {
                set: RunLimits {
                    token_per_run: Some(10),
                    breach_action: Some(BreachAction::Pause),
                    ..RunLimits::default()
                },
                clear: Vec::new(),
            },
            LimitActor::Operator,
            false,
        )
        .unwrap();
    wait_until("the budget pauses the agent", || {
        listed(&engine, &owner).record.status.as_str() == "held"
    });
    let route = format!("/_hekma/runs/{owner}/chat");
    let parked = call_in_background(port, route.clone(), None);
    wait_for_held(&engine, &owner, 1);

    facade.resume("capped").unwrap();
    let answer = parked
        .recv_timeout(Duration::from_secs(5))
        .expect("still parked after the Operator's resume");
    assert_eq!(answer.status, 200, "{}", answer.body);
    let next = call_in_background(port, route, None)
        .recv_timeout(Duration::from_secs(5))
        .expect("the next call was parked");
    assert_eq!(next.status, 200, "{}", next.body);
    // The breach stays on record; it just parks nothing now.
    assert!(!listed(&engine, &owner).latched.is_empty());
    facade.stop("capped", Some(Duration::from_secs(5))).unwrap();
}

/// Lower `run_id`'s token ceiling to `tokens` under `pause`.
fn cap(engine: &Engine, run_id: &str, tokens: u64) {
    engine
        .blocking()
        .set_run_limits(
            vec![run_id.to_string()],
            RunLimitChange {
                set: RunLimits {
                    token_per_run: Some(tokens),
                    breach_action: Some(BreachAction::Pause),
                    ..RunLimits::default()
                },
                clear: Vec::new(),
            },
            LimitActor::Operator,
            false,
        )
        .unwrap();
}

/// A diagnostic sink the test reads back.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<u8>>>);

impl Write for Said {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Said {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

fn open_saying(state: &TempDir, said: &Said) -> (Engine, u16) {
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            diagnostics: Some(Arc::new(Mutex::new(Box::new(said.clone())))),
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let port = engine.metering_proxy().unwrap().port;
    (engine, port)
}

// Cites int-n2jn9c#ac3
#[test]
fn a_breach_on_an_operator_paused_agent_is_lifted_by_the_operators_resume() {
    // The agent is already paused when the breach latches: the budget has
    // nothing left to pause, and the Operator's resume overrides it.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let owner = start_agent(
        &engine,
        port,
        "held-first",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    let facade = engine.blocking();
    facade.pause("held-first").unwrap();
    cap(&engine, &owner, 10);
    assert!(!listed(&engine, &owner).latched.is_empty(), "breached");
    let route = format!("/_hekma/runs/{owner}/chat");
    let parked = call_in_background(port, route, None);
    wait_for_held(&engine, &owner, 1);
    facade.resume("held-first").unwrap();
    let answer = parked
        .recv_timeout(Duration::from_secs(5))
        .expect("still parked after the Operator's resume");
    assert_eq!(answer.status, 200, "{}", answer.body);
    facade
        .stop("held-first", Some(Duration::from_secs(5)))
        .unwrap();
}

/// Register and start a self-reported agent that no budget can pause (it
/// has only its own pause commands): no Run route, no metered upstream.
/// `dump` makes it write its environment there. Returns its Run's id.
fn start_self_reported(
    engine: &Engine,
    name: &str,
    manifest: &std::path::Path,
    dump: Option<&std::path::Path>,
) -> String {
    write_agent_manifest(
        manifest,
        &lifecycle_commands(
            "\"--touch\", \"pause.sentinel\"",
            "\"--touch\", \"resume.sentinel\"",
        ),
    );
    let path = manifest.join("adapter.toml");
    let mut body = std::fs::read_to_string(&path)
        .unwrap()
        .replace("engine-observed", "self-reported")
        .replace(
            "[config.\"metering.base_url\"]\nenv = \"OPENAI_BASE_URL\"\n",
            "",
        );
    if let Some(dump) = dump {
        body = body.replace(
            "args = [\"--linger-ms\", \"600000\"]",
            &format!(
                "args = [\"--linger-ms\", \"600000\", \"--dump\", {:?}]",
                dump.to_string_lossy()
            ),
        );
    }
    std::fs::write(&path, body).unwrap();
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            name,
            &hekma_engine::AdapterRef::Manifest(manifest.to_path_buf()),
        )
        .unwrap();
    facade.start(name).unwrap();
    let owner = runs(engine)
        .into_iter()
        .find(|run| run.record.process_owner)
        .expect("the agent's Run");
    assert!(!owner.record.wire_path);
    owner.record.run_id.as_str().to_string()
}

// Cites int-n2jn9c#ac6
#[test]
fn an_agent_whose_only_way_to_the_proxy_is_its_run_key_is_told_what_would_be_parked() {
    // Every launch gets a Run Key; a self-reported agent that calls a
    // binding with it is parked like any other, so it is not left to hang
    // in silence. It may never use the key: the words say "calls it makes".
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let dump = state.path().join("keyed.dump");
    let owner = start_self_reported(&engine, "keyed", manifest.path(), Some(&dump));
    let facade = engine.blocking();
    let read_key = || {
        std::fs::read_to_string(&dump).ok().and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("env=HEKMA_RUN_KEY="))
                .map(str::to_string)
        })
    };
    wait_until("the agent dumps its environment", || read_key().is_some());
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    let parked = call_in_background(port, "/openai/chat".to_string(), read_key());
    wait_for_held(&engine, &owner, 1);
    let conditional = "calls it makes through the metering proxy, with its Run Key included,";
    facade.pause("keyed").unwrap();
    facade.resume("keyed").unwrap();
    let text = said.text();
    // The breach's own line and the resume command's.
    assert_eq!(text.matches(conditional).count(), 2, "{text}");
    assert!(!text.contains("its model calls"), "{text}");
    let why = facade.parked_after_resume("keyed").expect("said");
    assert!(facade.parked_now(owner.as_str()).is_some());
    assert!(
        why.starts_with(conditional) && why.contains("hekma budget set keyed"),
        "{why}"
    );
    facade.stop("keyed", Some(Duration::from_secs(5))).unwrap();
    assert_eq!(
        parked.recv_timeout(Duration::from_secs(10)).unwrap().status,
        401
    );
}

// Cites int-fm79jv#ac1
// Cites int-fm79jv#ac3
#[test]
fn a_resumed_agent_is_told_an_operator_hold_on_its_run_still_parks_its_keyed_calls() {
    // Only a `release` deletes a hold, so the agent's resume leaves the
    // calls made with its Run Key parked. The answer says so, with the Run
    // and what lifts the hold, beside any budget `pause` that still parks.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let said = Said::default();
    let (engine, _port) = open_saying(&state, &said);
    let owner = start_self_reported(&engine, "held-agent", manifest.path(), None);
    let facade = engine.blocking();
    let conditional = "calls it makes through the metering proxy, with its Run Key included,";
    // No hold, no budget latch: nothing is said.
    facade.pause("held-agent").unwrap();
    facade.resume("held-agent").unwrap();
    assert_eq!(facade.parked_after_resume("held-agent"), None);
    // The hold stands through a resume.
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Hold, "operator")
        .unwrap();
    facade.pause("held-agent").unwrap();
    facade.resume("held-agent").unwrap();
    let why = facade.parked_after_resume("held-agent").expect("said");
    assert_eq!(
        why,
        format!(
            "{conditional} stay parked: an Operator hold on its Run `{owner}` holds them \
             (until it is released: `hekma release {owner}`)"
        )
    );
    // With a budget `pause` that could not pause the agent too, both are said.
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    facade.pause("held-agent").unwrap();
    facade.resume("held-agent").unwrap();
    let both = facade.parked_after_resume("held-agent").expect("said");
    assert!(
        both.starts_with(conditional)
            && both.contains("hekma budget set held-agent")
            && both.contains(&format!("hekma release {owner}")),
        "{both}"
    );
    // The release deletes the hold; the budget sentence stands alone.
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Release, "operator")
        .unwrap();
    let alone = facade.parked_after_resume("held-agent").expect("said");
    assert!(!alone.contains("hekma release"), "{alone}");
    assert!(alone.contains("hekma budget set held-agent"), "{alone}");
    facade
        .stop("held-agent", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-fm79jv#ac5
#[test]
fn a_resume_does_not_say_calls_are_parked_that_a_reject_or_a_refusing_breach_refuses() {
    // A reject (and a breach latched under `block` or `stop`) wins over a
    // hold and a budget `pause`: the calls get an error, not a wait, and a
    // release changes nothing. Neither sentence claims them parked.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let said = Said::default();
    let (engine, _port) = open_saying(&state, &said);
    let owner = start_self_reported(&engine, "rejected", manifest.path(), None);
    let facade = engine.blocking();
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Hold, "operator")
        .unwrap();
    facade.pause("rejected").unwrap();
    facade.resume("rejected").unwrap();
    assert!(facade.parked_after_resume("rejected").is_some());
    // The hold still stands, and now a reject refuses the calls too.
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Reject, "operator")
        .unwrap();
    assert!(facade.parked_now(&owner).is_none());
    facade.pause("rejected").unwrap();
    facade.resume("rejected").unwrap();
    assert_eq!(facade.parked_after_resume("rejected"), None);
    // The budget `pause` sentence is guarded the same way.
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    assert_eq!(facade.parked_after_resume("rejected"), None);
    facade
        .stop("rejected", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-fm79jv#ac5
#[test]
fn a_resume_says_nothing_of_calls_a_block_breach_refuses_on_a_metered_agent() {
    // A breach latched under `block` refuses the agent's calls
    // (`402 hekma_budget_block`) before a hold could park them, so neither
    // the resume after a pause nor the refused resume of a running agent
    // says they are parked. (`block` needs a Run the proxy meters.)
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    let owner = start_agent(
        &engine,
        port,
        "fenced",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    let facade = engine.blocking();
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    facade
        .set_run_limits(
            vec![owner.clone()],
            RunLimitChange {
                set: RunLimits {
                    token_per_run: Some(10),
                    breach_action: Some(BreachAction::Block),
                    ..RunLimits::default()
                },
                clear: Vec::new(),
            },
            LimitActor::Operator,
            false,
        )
        .unwrap();
    let route = format!("/_hekma/runs/{owner}/chat");
    wait_until("the block fences the agent's calls", || {
        post(port, &route, &[]).status == 402
    });
    assert_eq!(post(port, &route, &[]).error_type(), "hekma_budget_block");
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Hold, "operator")
        .unwrap();
    assert!(facade.parked_now(&owner).is_none());
    facade.pause("fenced").unwrap();
    facade.resume("fenced").unwrap();
    assert_eq!(facade.parked_after_resume("fenced"), None);
    let refusal = refused_resume(&facade, "fenced");
    assert_eq!(facade.parked_when_resume_refused("fenced", &refusal), None);
    facade.stop("fenced", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-fm79jv#ac6
#[test]
fn a_refused_resume_of_a_running_agent_says_an_operator_hold_still_parks_its_calls() {
    // The agent is `running` (nothing to resume), so its resume is refused.
    // An Operator hold on its Run parks its keyed calls all the same, and
    // the refusal says so, beside a budget `pause` or alone.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let said = Said::default();
    let (engine, _port) = open_saying(&state, &said);
    let owner = start_self_reported(&engine, "running-held", manifest.path(), None);
    let facade = engine.blocking();
    let conditional = "calls it makes through the metering proxy, with its Run Key included,";
    let hold = format!(
        "an Operator hold on its Run `{owner}` holds them (until it is released: \
         `hekma release {owner}`)"
    );
    // Nothing parks: the refusal stands as it was.
    let refusal = refused_resume(&facade, "running-held");
    assert_eq!(
        facade.parked_when_resume_refused("running-held", &refusal),
        None
    );
    // Only the hold.
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Hold, "operator")
        .unwrap();
    let refusal = refused_resume(&facade, "running-held");
    assert_eq!(
        facade.parked_when_resume_refused("running-held", &refusal),
        Some(format!("{conditional} stay parked: {hold}"))
    );
    // The hold and a budget `pause` the agent could not be paused for.
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    let refusal = refused_resume(&facade, "running-held");
    let both = facade
        .parked_when_resume_refused("running-held", &refusal)
        .expect("said");
    assert!(
        both.starts_with(conditional)
            && both.contains("`hekma agent resume` cannot lift")
            && both.ends_with(&hold),
        "{both}"
    );
    // A reject refuses the calls instead of parking them.
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Reject, "operator")
        .unwrap();
    assert_eq!(
        facade.parked_when_resume_refused("running-held", &refusal),
        None
    );
    facade
        .stop("running-held", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-fm79jv#ac1
#[test]
fn a_resumed_agent_on_a_metered_route_is_told_its_calls_stay_parked_by_an_operator_hold() {
    // An engine-observed agent's own Run has a wire path, so the sentence
    // names its calls through the metering proxy, not only those made with
    // its Run Key.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    let owner = start_agent(
        &engine,
        port,
        "metered",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    let facade = engine.blocking();
    facade
        .set_disposition(&owner, hekma_engine::DispositionVerb::Hold, "operator")
        .unwrap();
    facade.pause("metered").unwrap();
    facade.resume("metered").unwrap();
    assert_eq!(
        facade.parked_after_resume("metered"),
        Some(format!(
            "its calls through the metering proxy stay parked: an Operator hold on its Run \
             `{owner}` holds them (until it is released: `hekma release {owner}`)"
        ))
    );
    facade
        .stop("metered", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-n2jn9c#ac6
#[test]
fn a_self_reported_agents_run_key_children_are_said_to_be_parked_too() {
    // The agent's own calls skip the proxy, but a child Run's Run Key does
    // not: its calls are parked, and that is said.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let owner = start_self_reported(&engine, "reporter", manifest.path(), None);
    let facade = engine.blocking();
    let (child, key) = child_with_key(
        &engine,
        hekma_engine::RunParent::Instance("reporter".into()),
    );
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    assert!(said.text().contains("parked"), "{}", said.text());
    let parked = call_in_background(port, "/openai/chat".to_string(), Some(key));
    wait_for_held(&engine, &child, 1);
    // A resume (the adapter's own commands) says so too.
    facade.pause("reporter").unwrap();
    facade.resume("reporter").unwrap();
    let why = facade
        .parked_after_resume("reporter")
        .expect("still parked");
    assert!(why.contains("hekma budget set reporter"), "{why}");
    assert!(
        said.text()
            .contains("still parks its model calls, the resume command's included"),
        "{}",
        said.text()
    );
    facade
        .stop("reporter", Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(
        parked.recv_timeout(Duration::from_secs(10)).unwrap().status,
        401
    );
}

// Cites int-n2jn9c#ac3
#[test]
fn a_resume_stands_when_lifting_its_budget_pause_cannot_be_written() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    let owner = start_agent(
        &engine,
        port,
        "stuck",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    cap(&engine, &owner, 10);
    wait_until("the budget pauses the agent", || {
        listed(&engine, &owner).record.status.as_str() == "held"
    });
    rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_lift BEFORE UPDATE ON run_latches \
             BEGIN SELECT RAISE(ABORT, 'latches are read-only'); END;",
        )
        .unwrap();
    let facade = engine.blocking();
    let resumed = facade.resume("stuck").expect("the resume stands");
    assert_eq!(resumed.state, hekma_engine::LifecycleState::Running);
    wait_until("the failure is said", || {
        said.text().contains("latches are read-only")
    });
    // The latch is only pending: it was never "could not pause".
    let why = facade.parked_after_resume("stuck").expect("still parked");
    assert!(
        why.contains("pause it and resume it") && !why.contains("could not pause"),
        "{why}"
    );
    facade.stop("stuck", Some(Duration::from_secs(5))).unwrap();
}

/// The refusal a resume of a `running` agent meets at the transition gate.
fn refused_resume(facade: &hekma_engine::Blocking<'_>, name: &str) -> hekma_engine::EngineError {
    facade
        .resume(name)
        .expect_err("a running agent has nothing to resume")
}

// Cites int-j3vt2e#ac1
#[test]
fn a_refused_resume_of_an_agent_its_budget_could_not_pause_says_what_parks_its_calls() {
    // No pause capability: the budget pause cannot pause the agent, so it
    // stays `running` and an Operator's resume is refused. The refusal says
    // what still parks its calls, and that resuming cannot lift it.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    let owner = start_agent(
        &engine,
        port,
        "plain",
        manifest.path(),
        &upstream.base(),
        "",
    );
    let facade = engine.blocking();
    // Nothing parks its calls yet: the refusal stands as it was.
    // Cites int-j3vt2e#ac2
    let refusal = refused_resume(&facade, "plain");
    assert_eq!(facade.parked_when_resume_refused("plain", &refusal), None);
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    let refusal = refused_resume(&facade, "plain");
    let why = facade
        .parked_when_resume_refused("plain", &refusal)
        .expect("its calls are parked");
    assert_eq!(
        why,
        "its calls through the metering proxy stay parked: the budget `pause` could not pause \
         the agent, and holds them until the ceiling is raised or cleared with \
         `hekma budget set plain`, which `hekma agent resume` cannot lift"
    );
    // Only a refusal of a resume of a running agent is told.
    // Cites int-j3vt2e#ac2
    for other in [
        hekma_engine::EngineError::NotFound {
            name: "plain".to_string(),
        },
        hekma_engine::EngineError::InvalidTransition(
            hekma_engine::LifecycleError::InvalidTransition {
                from: hekma_engine::LifecycleState::Stopped,
                command: hekma_engine::LifecycleCommand::Resume,
            },
        ),
        hekma_engine::EngineError::InvalidTransition(
            hekma_engine::LifecycleError::InvalidTransition {
                from: hekma_engine::LifecycleState::Running,
                command: hekma_engine::LifecycleCommand::Pause,
            },
        ),
    ] {
        assert_eq!(facade.parked_when_resume_refused("plain", &other), None);
    }
    // The same test as the success path: raising the ceiling lifts the latch
    // and with it the note.
    cap(&engine, &owner, 1_000_000);
    wait_until("the raise lifts the latch", || {
        let refusal = refused_resume(&facade, "plain");
        facade
            .parked_when_resume_refused("plain", &refusal)
            .is_none()
    });
    facade.stop("plain", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-j3vt2e#ac1
#[test]
fn a_refused_resume_of_a_run_key_only_agent_is_worded_conditionally() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, _port) = open_saying(&state, &said);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let owner = start_self_reported(&engine, "keyed", manifest.path(), None);
    let facade = engine.blocking();
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    let refusal = refused_resume(&facade, "keyed");
    let why = facade
        .parked_when_resume_refused("keyed", &refusal)
        .expect("what would be parked");
    assert!(
        why.starts_with(
            "calls it makes through the metering proxy, with its Run Key included, stay parked"
        ) && why.contains("hekma budget set keyed")
            && why.contains("cannot lift"),
        "{why}"
    );
    assert!(!why.contains("its calls through"), "{why}");
    facade.stop("keyed", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-j3vt2e#ac2
#[test]
fn a_refused_resume_after_an_operators_resume_lifted_the_budget_pause_is_not_told_of_parking() {
    // The budget paused the agent, the Operator's resume overrode it (the
    // latch is `resumed`), and the agent runs: a second resume is refused
    // as it was, with nothing parked to say.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    let owner = start_agent(
        &engine,
        port,
        "lifted",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    cap(&engine, &owner, 10);
    wait_until("the budget pauses the agent", || {
        listed(&engine, &owner).record.status.as_str() == "held"
    });
    let facade = engine.blocking();
    facade.resume("lifted").unwrap();
    assert_eq!(facade.parked_after_resume("lifted"), None);
    // Read from the snapshot as it stands: the same answer for the Run.
    assert_eq!(facade.parked_now(owner.as_str()), None);
    let refusal = refused_resume(&facade, "lifted");
    assert_eq!(facade.parked_when_resume_refused("lifted", &refusal), None);
    facade.stop("lifted", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-j3vt2e#ac1
#[test]
fn a_refused_resume_of_an_agent_with_a_pending_budget_pause_does_not_say_it_could_not_pause() {
    // The Operator's resume stood but lifting the latch could not be
    // written: the latch is only pending, never "could not pause".
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, port) = open_saying(&state, &said);
    let owner = start_agent(
        &engine,
        port,
        "pending",
        manifest.path(),
        &upstream.base(),
        PAUSABLE,
    );
    wait_until("the agent's usage lands", || {
        listed(&engine, &owner).usage.input_tokens >= 10
    });
    cap(&engine, &owner, 10);
    wait_until("the budget pauses the agent", || {
        listed(&engine, &owner).record.status.as_str() == "held"
    });
    rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER no_lift BEFORE UPDATE ON run_latches \
             BEGIN SELECT RAISE(ABORT, 'latches are read-only'); END;",
        )
        .unwrap();
    let facade = engine.blocking();
    facade.resume("pending").expect("the resume stands");
    let refusal = refused_resume(&facade, "pending");
    let why = facade
        .parked_when_resume_refused("pending", &refusal)
        .expect("still parked");
    // A pending latch lifts by pausing the agent and resuming it too, so
    // the refusal says neither that the budget could not pause the agent
    // nor that a resume cannot lift it.
    assert!(
        why.contains("a budget `pause` holds them")
            && why.contains(
                "hekma budget set pending`, or until you pause the agent and then resume it"
            )
            && !why.contains("could not pause")
            && !why.contains("cannot lift"),
        "{why}"
    );
    // The hint is read only while the agent still runs: once it is paused
    // the refusal just read is stale, and says nothing of parking.
    facade.pause("pending").unwrap();
    assert_eq!(facade.parked_when_resume_refused("pending", &refusal), None);
    facade
        .stop("pending", Some(Duration::from_secs(5)))
        .unwrap();
}

// Cites int-j3vt2e#ac2
#[test]
fn a_refused_resume_of_an_agent_whose_calls_cannot_reach_the_proxy_says_nothing_of_parking() {
    // The latch stands, but the agent's only way to the proxy (its launch
    // Run Key) is revoked: nothing it does can be parked, so nothing is
    // claimed, as after a resume that goes through.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let said = Said::default();
    let (engine, _port) = open_saying(&state, &said);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let owner = start_self_reported(&engine, "orphaned", manifest.path(), None);
    let facade = engine.blocking();
    cap(&engine, &owner, 0);
    wait_until("the failed pause is said", || {
        said.text()
            .contains("budget breach pause could not be honored")
    });
    let refusal = refused_resume(&facade, "orphaned");
    assert!(
        facade
            .parked_when_resume_refused("orphaned", &refusal)
            .is_some(),
        "the Run Key reaches the proxy"
    );
    facade.revoke_run_keys(&owner, false).unwrap();
    assert_eq!(facade.parked_after_resume("orphaned"), None);
    let refusal = refused_resume(&facade, "orphaned");
    assert_eq!(
        facade.parked_when_resume_refused("orphaned", &refusal),
        None
    );
    facade
        .stop("orphaned", Some(Duration::from_secs(5)))
        .unwrap();
}

/// A Run opened or claimed beneath a parent, and the Run Key naming it.
struct Beneath {
    run: String,
    key: String,
    refresh: Option<hekma_engine::SecretString>,
}

/// Open a Run under `parent` with its pair, as `hekma run open --print-key`
/// does.
fn opened_under(engine: &Engine, parent: &str) -> Beneath {
    let mut request = hekma_engine::ChildRunRequest::under(hekma_engine::RunParent::Run(
        hekma_engine::RunId::from_wire(parent),
    ));
    request.issue_credentials = true;
    let opened = engine
        .blocking()
        .open_child_run_as(hekma_engine::RunActor::Operator, request)
        .unwrap();
    let pair = opened.credentials.expect("the pair is issued");
    Beneath {
        run: opened.view.record.run_id.as_str().to_string(),
        key: pair.run_key().expose_secret().to_string(),
        refresh: Some(hekma_engine::SecretString::new(
            pair.refresh_credential().expose_secret(),
        )),
    }
}

/// An announced Run on `/openai`, beneath `parent_key`'s Run when one is
/// given and beneath the binding otherwise.
fn announced(engine: &Engine, port: u16, parent: Option<(&str, &str)>, external: &str) -> Beneath {
    let mut headers = vec![("x-hekma-announce", external)];
    if let Some((_, key)) = parent {
        headers.push(("x-hekma-run-key", key));
    }
    let first = post(port, "/openai/chat", &headers);
    assert_eq!(first.status, 200, "{}", first.body);
    let namespace = match parent {
        Some((run, _)) => format!("run:{run}"),
        None => "binding:openai".to_string(),
    };
    Beneath {
        run: wait_for_usage(engine, (&namespace, external), 10)
            .record
            .run_id
            .as_str()
            .to_string(),
        key: first.header("x-hekma-run-key").unwrap().to_string(),
        refresh: Some(hekma_engine::SecretString::new(
            first.header("x-hekma-refresh").unwrap(),
        )),
    }
}

/// The parent-hint child `external` of `parent`, created by one call.
fn hinted(engine: &Engine, port: u16, parent: &Beneath, external: &str) -> String {
    let answer = post(
        port,
        "/openai/chat",
        &[("x-hekma-run-key", &parent.key), ("x-hekma-run", external)],
    );
    assert_eq!(answer.status, 200, "{}", answer.body);
    wait_for_usage(engine, (&format!("run:{}", parent.run), external), 10)
        .record
        .run_id
        .as_str()
        .to_string()
}

fn assert_ended_with(engine: &Engine, run_id: &str, cause: &str) {
    let record = listed(engine, run_id).record;
    assert_eq!(record.status.as_str(), "ended", "{run_id}");
    assert_eq!(record.end_cause.as_deref(), Some(cause), "{run_id}");
}

#[test]
fn removing_a_binding_ends_the_opened_hint_and_announced_runs_beneath_its_runs() {
    // Cites int-rd9ajj#ac2
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(
        &engine,
        "openai",
        "/openai",
        &upstream.base(),
        &[("team", "core")],
    );
    // A second route, to present the keys on once `/openai` is gone.
    bind(&engine, "other", "/other", &upstream.base(), &[]);
    // The binding's own Run and an announced Run, each with Runs beneath.
    assert_eq!(post(port, "/openai/chat", &[]).status, 200);
    let binding_run = wait_for_usage(&engine, ("binding", "openai"), 10)
        .record
        .run_id
        .as_str()
        .to_string();
    let under_binding = opened_under(&engine, &binding_run);
    let review = announced(&engine, port, None, "review");
    let opened = opened_under(&engine, &review.run);
    let grandchild = opened_under(&engine, &opened.run);
    let hint = hinted(&engine, port, &review, "hint");
    let kid = announced(&engine, port, Some((&review.run, &review.key)), "kid");

    let facade = engine.blocking();
    facade.delete_binding("openai").unwrap();

    for run in [&binding_run, &review.run] {
        assert_ended_with(&engine, run, "binding-removed");
    }
    for run in [
        &under_binding.run,
        &opened.run,
        &grandchild.run,
        &hint,
        &kid.run,
    ] {
        assert_ended_with(&engine, run, "parent-ended");
    }
    for child in [&under_binding, &opened, &grandchild, &kid] {
        let refused = post(port, "/other/chat", &[("x-hekma-run-key", &child.key)]);
        assert_eq!(refused.status, 401, "{}: {}", child.run, refused.body);
        assert_eq!(refused.error_type(), "hekma_credential_revoked");
        let refresh = facade
            .refresh_credentials(child.refresh.as_ref().unwrap())
            .unwrap_err();
        assert_eq!(refresh.code(), "credential-revoked", "{}", child.run);
    }
}

#[test]
fn closing_a_parent_answers_the_calls_parked_on_the_runs_beneath_it() {
    // Cites int-rd9ajj#ac1
    // A hold on the parent parks the calls of the Runs beneath it. Closing
    // the parent ends those Runs: each parked call is answered with the
    // revoked-key refusal, none is forwarded and none is left waiting.
    let state = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let review = announced(&engine, port, None, "review");
    let opened = opened_under(&engine, &review.run);
    let grandchild = opened_under(&engine, &opened.run);
    let hint = hinted(&engine, port, &review, "hint");
    let facade = engine.blocking();
    facade
        .set_disposition(&review.run, hekma_engine::DispositionVerb::Hold, "operator")
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let served = upstream.served().len();
    let mut parked = vec![
        call_in_background(port, "/openai/chat".to_string(), Some(opened.key.clone())),
        call_in_background(
            port,
            "/openai/chat".to_string(),
            Some(grandchild.key.clone()),
        ),
    ];
    // The hint child's call presents the parent's key and names the child.
    let (answered, hint_call) = std::sync::mpsc::channel();
    let parent_key = review.key.clone();
    std::thread::spawn(move || {
        let headers = [
            ("x-hekma-run-key", parent_key.as_str()),
            ("x-hekma-run", "hint"),
        ];
        let _ = answered.send(post(port, "/openai/chat", &headers));
    });
    parked.push(hint_call);
    for run in [&opened.run, &grandchild.run, &hint] {
        wait_for_held(&engine, run, 1);
    }

    facade.close_run(&review.run).unwrap();

    assert_ended_with(&engine, &review.run, "closed");
    for run in [&opened.run, &grandchild.run, &hint] {
        assert_ended_with(&engine, run, "parent-ended");
    }
    for call in parked {
        let answer = call.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(answer.status, 401, "{}", answer.body);
        assert_eq!(answer.error_type(), "hekma_credential_revoked");
    }
    assert_eq!(upstream.served().len(), served, "never forwarded");
}

// Cites int-ryzd95#ac1
// Cites int-ryzd95#ac2
#[test]
fn a_run_reached_only_by_its_run_key_is_held_rejected_and_rerouted_by_its_own_verbs() {
    use hekma_engine::{DispositionVerb, RouteSpec};
    // A child of a self-reported agent has no wire path: its calls reach the
    // proxy only through its Run Key. Hold, reject and reroute act on that
    // call all the same, by themselves and with the agent running.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let backup = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let facade = engine.blocking();
    facade
        .put_binding_route(
            "openai",
            RouteSpec {
                name: "backup".to_string(),
                upstream: backup.base(),
                custodied_key: None,
            },
        )
        .unwrap();
    let _owner = start_self_reported(&engine, "keyed", manifest.path(), None);
    let (child, key) = child_with_key(&engine, hekma_engine::RunParent::Instance("keyed".into()));
    assert!(!listed(&engine, &child).record.wire_path);
    let route = "/openai/chat".to_string();

    // Hold: the call with the child's key parks, and nothing is forwarded.
    let held = facade
        .set_disposition(&child, DispositionVerb::Hold, "operator")
        .unwrap();
    assert!(held.changed && held.reasons == vec!["hold".to_string()]);
    assert!(
        held.qualifier
            .as_deref()
            .is_some_and(|said| said.contains("straight to a provider")),
        "{:?}",
        held.qualifier
    );
    let served = upstream.served().len();
    let parked = call_in_background(port, route.clone(), Some(key.clone()));
    wait_for_held(&engine, &child, 1);
    assert_eq!(upstream.served().len(), served, "forwarded while held");
    // Release: the parked call is forwarded and answered.
    facade
        .set_disposition(&child, DispositionVerb::Release, "operator")
        .unwrap();
    let answer = parked.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(upstream.served().len(), served + 1);

    // Reroute: the next call goes to the route's upstream, and back.
    facade
        .set_disposition(
            &child,
            DispositionVerb::Reroute(Some("openai/backup".to_string())),
            "operator",
        )
        .unwrap();
    wait_until("the reroute reaches the proxy", || {
        let answer = post(port, &route, &[("x-hekma-run-key", &key)]);
        answer.status == 200 && !backup.served().is_empty()
    });
    facade
        .set_disposition(&child, DispositionVerb::Reroute(None), "operator")
        .unwrap();
    let before = backup.served().len();
    wait_until("the reroute is lifted", || {
        let served = upstream.served().len();
        let answer = post(port, &route, &[("x-hekma-run-key", &key)]);
        answer.status == 200 && upstream.served().len() == served + 1
    });
    assert_eq!(backup.served().len(), before, "still rerouted");

    // Reject: the next call is refused at the proxy and never forwarded.
    facade
        .set_disposition(&child, DispositionVerb::Reject, "operator")
        .unwrap();
    wait_until("the reject reaches the proxy", || {
        post(port, &route, &[("x-hekma-run-key", &key)]).status == 402
    });
    let served = upstream.served().len();
    let refused = post(port, &route, &[("x-hekma-run-key", &key)]);
    assert_eq!(refused.error_type(), "hekma_run_reject");
    assert_eq!(upstream.served().len(), served, "a rejected call went out");
    facade.stop("keyed", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-ryzd95#ac1
// Cites int-ryzd95#ac4
#[test]
fn a_self_reported_agents_own_run_is_held_by_itself_and_its_release_in_a_pause_says_so() {
    use hekma_engine::DispositionVerb;
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let dump = state.path().join("own.dump");
    let owner = start_self_reported(&engine, "own", manifest.path(), Some(&dump));
    let facade = engine.blocking();
    let read_key = || {
        std::fs::read_to_string(&dump).ok().and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("env=HEKMA_RUN_KEY="))
                .map(str::to_string)
        })
    };
    wait_until("the agent dumps its environment", || read_key().is_some());
    let key = read_key().unwrap();

    // A hold of the agent's own Run parks the calls made with its own key
    // (the agent is running; only the Run is held), and a release frees them.
    facade
        .set_disposition(&owner, DispositionVerb::Hold, "operator")
        .unwrap();
    let parked = call_in_background(port, "/openai/chat".to_string(), Some(key.clone()));
    wait_for_held(&engine, &owner, 1);
    let released = facade
        .set_disposition(&owner, DispositionVerb::Release, "operator")
        .unwrap();
    assert!(released.changed && released.still_parked.is_none());
    let answer = parked.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.status, 200, "{}", answer.body);

    // Paused: the agent's own Run has no hold to release, and the release
    // says its calls stay parked, naming the resume.
    let (child, child_key) =
        child_with_key(&engine, hekma_engine::RunParent::Instance("own".into()));
    facade.pause("own").unwrap();
    let released = facade
        .set_disposition(&owner, DispositionVerb::Release, "operator")
        .unwrap();
    assert!(!released.changed);
    let why = released.still_parked.expect("the pause still parks them");
    assert!(
        why.starts_with("calls it makes through the metering proxy, with its Run Key included,")
            && why.contains("hekma agent resume own"),
        "{why}"
    );
    // A child inside the paused agent, reached only by its Run Key, holds
    // nothing of its own: refused, naming the paused agent.
    let parked = call_in_background(port, "/openai/chat".to_string(), Some(child_key));
    wait_for_held(&engine, &child, 1);
    let err = facade
        .set_disposition(&child, DispositionVerb::Release, "operator")
        .unwrap_err();
    assert_eq!(err.code(), "verb-unavailable", "{err}");
    let text = err.to_string();
    assert!(
        text.contains(&format!("parent Run `{owner}` is paused"))
            && text.contains("hekma agent resume own"),
        "{text}"
    );
    facade.resume("own").unwrap();
    assert_eq!(
        parked.recv_timeout(Duration::from_secs(10)).unwrap().status,
        200
    );
    facade.stop("own", Some(Duration::from_secs(5))).unwrap();
}

// Cites int-ryzd95#ac8
#[test]
fn a_hold_is_released_after_its_run_key_is_revoked() {
    use hekma_engine::DispositionVerb;
    // The key that reached the proxy goes away while the Run stays held: the
    // Operator can still release it, and the Run is `active` again.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let upstream = Upstream::start();
    let (engine, port) = open(&state, true);
    bind(&engine, "openai", "/openai", &upstream.base(), &[]);
    let _owner = start_self_reported(&engine, "revoker", manifest.path(), None);
    let served = upstream.served().len();
    let (child, key) = child_with_key(&engine, hekma_engine::RunParent::Instance("revoker".into()));
    let facade = engine.blocking();
    facade
        .set_disposition(&child, DispositionVerb::Hold, "operator")
        .unwrap();
    let parked = call_in_background(port, "/openai/chat".to_string(), Some(key));
    wait_for_held(&engine, &child, 1);
    facade.revoke_run_keys(&child, false).unwrap();
    // Starting to refuse calls nothing can send is refused; clearing is not.
    let refused = facade
        .set_disposition(&child, DispositionVerb::Reject, "operator")
        .unwrap_err();
    assert!(
        refused.to_string().contains("its Run Key was revoked"),
        "{refused}"
    );
    let released = facade
        .set_disposition(&child, DispositionVerb::Release, "operator")
        .unwrap();
    assert!(released.changed);
    assert!(
        released.qualifier.as_deref().is_some_and(|said| said
            .contains("no wire path, Lease or active Run Key now")
            && said.contains("is refused")),
        "{:?}",
        released.qualifier
    );
    assert_eq!(listed(&engine, &child).record.status.as_str(), "active");
    // The call that waited is answered one way or the other, not left parked.
    let answer = parked.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.status, 401, "{}", answer.body);
    assert_eq!(answer.error_type(), "hekma_credential_revoked");
    assert_eq!(
        upstream.served().len(),
        served,
        "a revoked call was forwarded"
    );
    facade
        .stop("revoker", Some(Duration::from_secs(5)))
        .unwrap();
}
