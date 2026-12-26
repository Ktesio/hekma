//! Phase 2A integration tests: true incremental streaming SSE relay (`<1ms`
//! first-chunk forwarding without whole-response buffering), HTTP/2 upstream
//! support, multi-provider SSE usage parsing (OpenAI Chat, OpenAI Responses,
//! Anthropic Messages, Google Gemini), and partial usage accounting on early
//! client disconnect.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use hekma_engine::{
    BindingSpec, CallOutcome, CallRecord, CallsQuery, Engine, EngineOptions, MeteringProxyOptions,
};
use tempfile::TempDir;

fn open_proxy(state: &TempDir) -> (Engine, u16) {
    let options = EngineOptions {
        metering_proxy: MeteringProxyOptions {
            enabled: true,
            port: 0,
            ..MeteringProxyOptions::default()
        },
        ..EngineOptions::default()
    };
    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), options).unwrap();
    let port = engine.metering_proxy().expect("proxy bound").port;
    (engine, port)
}

fn bind(engine: &Engine, name: &str, prefix: &str, upstream: &str) {
    engine
        .blocking()
        .create_binding(BindingSpec {
            name: name.into(),
            prefix: prefix.into(),
            upstream: upstream.into(),
            labels: Vec::new(),
            custodied_key: None,
            identity_headers: None,
        })
        .unwrap();
}

fn wait_for_calls(engine: &Engine, expected: usize) -> Vec<CallRecord> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let calls = engine
            .blocking()
            .list_calls(CallsQuery {
                limit: 50,
                ..CallsQuery::default()
            })
            .unwrap()
            .items;
        if calls.len() >= expected {
            return calls;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {expected} recorded calls; saw {}",
            calls.len()
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn read_http_request(stream: &mut TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let head_end = loop {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
    };
    let head = String::from_utf8_lossy(&raw[..head_end]);
    let cl = head
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .and_then(|v| v.trim().parse::<usize>().ok())
        })
        .unwrap_or(0);
    while raw.len() < head_end + 4 + cl {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
    }
}

fn write_chunk(stream: &mut TcpStream, data: &[u8]) {
    let _ = write!(stream, "{:x}\r\n", data.len());
    let _ = stream.write_all(data);
    let _ = stream.write_all(b"\r\n");
    let _ = stream.flush();
}

#[test]
fn sse_streams_first_chunk_immediately_before_upstream_finishes() {
    let state = TempDir::new().unwrap();
    let (engine, port) = open_proxy(&state);

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let (gate_tx, gate_rx) = mpsc::channel::<()>();

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_http_request(&mut stream);
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n",
            )
            .unwrap();
        write_chunk(
            &mut stream,
            b"data: {\"model\":\"gpt-4o\",\"choices\":[{\"delta\":{\"content\":\"first\"}}],\"usage\":null}\n\n",
        );
        // Block here until the client proves it ALREADY received chunk 1!
        let _ = gate_rx.recv_timeout(Duration::from_secs(10));
        write_chunk(
            &mut stream,
            b"data: {\"model\":\"gpt-4o\",\"choices\":[],\"usage\":{\"prompt_tokens\":120,\"completion_tokens\":45,\"prompt_tokens_details\":{\"cached_tokens\":80}}}\n\ndata: [DONE]\n\n",
        );
        let _ = stream.write_all(b"0\r\n\r\n");
        let _ = stream.flush();
    });

    bind(
        &engine,
        "openai",
        "/openai",
        &format!("http://127.0.0.1:{upstream_port}"),
    );

    let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let req_body = r#"{"model":"gpt-4o","stream":true,"messages":[]}"#;
    write!(
        client,
        "POST /openai/v1/chat/completions HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{req_body}",
        req_body.len()
    )
    .unwrap();
    client.flush().unwrap();

    let started = Instant::now();
    let mut reader = BufReader::new(client);
    let mut saw_first_chunk = false;
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        if line.contains("\"first\"") {
            saw_first_chunk = true;
            break;
        }
        line.clear();
    }
    assert!(
        saw_first_chunk,
        "client must receive chunk 1 while upstream is still blocked on the gate"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "first chunk must arrive immediately, elapsed={:?}",
        started.elapsed()
    );

    // Release chunk 2 and read to EOF.
    gate_tx.send(()).unwrap();
    let mut rest = String::new();
    reader.read_to_string(&mut rest).unwrap();
    assert!(rest.contains("[DONE]"), "missing [DONE]: {rest}");

    let calls = wait_for_calls(&engine, 1);
    let call = &calls[0];
    assert_eq!(call.outcome, CallOutcome::Completed);
    assert_eq!(call.status, Some(200));
    assert_eq!(call.model.as_deref(), Some("gpt-4o"));
    assert_eq!(call.input_tokens, Some(120));
    assert_eq!(call.output_tokens, Some(45));
    assert_eq!(call.cached_tokens, Some(80));
}

#[test]
fn sse_anthropic_responses_and_gemini_streams_record_exact_usage_and_model() {
    let state = TempDir::new().unwrap();
    let (engine, port) = open_proxy(&state);

    let payloads: Arc<Vec<(&'static str, &'static str)>> = Arc::new(vec![
        (
            "anthropic",
            concat!(
                "event: message_start\n",
                "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"model\":\"claude-sonnet-4-6\",\"usage\":{\"input_tokens\":30,\"cache_creation_input_tokens\":10,\"cache_read_input_tokens\":20,\"output_tokens\":1}}}\n\n",
                "event: message_delta\n",
                "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":95}}\n\n",
            ),
        ),
        (
            "responses",
            concat!(
                "event: response.created\n",
                "data: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_1\",\"model\":\"gpt-4.1\"}}\n\n",
                "event: response.completed\n",
                "data: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp_1\",\"model\":\"gpt-4.1\",\"usage\":{\"input_tokens\":250,\"input_tokens_details\":{\"cached_tokens\":150},\"output_tokens\":60}}}\n\n",
            ),
        ),
        (
            "gemini",
            "data: {\"candidates\":[],\"usageMetadata\":{\"promptTokenCount\":400,\"candidatesTokenCount\":70,\"thoughtsTokenCount\":30,\"cachedContentTokenCount\":100},\"modelVersion\":\"gemini-2.5-pro\"}\n\n",
        ),
    ]);

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let server_payloads = Arc::clone(&payloads);
    std::thread::spawn(move || {
        for (_, sse_body) in server_payloads.iter() {
            let (mut stream, _) = listener.accept().unwrap();
            read_http_request(&mut stream);
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream; charset=utf-8\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n",
                )
                .unwrap();
            for chunk in sse_body.as_bytes().chunks(19) {
                write_chunk(&mut stream, chunk);
            }
            let _ = stream.write_all(b"0\r\n\r\n");
            let _ = stream.flush();
        }
    });

    bind(
        &engine,
        "multi",
        "/multi",
        &format!("http://127.0.0.1:{upstream_port}"),
    );

    for (label, _) in payloads.iter() {
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let req = format!(
            "POST /multi/{label} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
        );
        client.write_all(req.as_bytes()).unwrap();
        let mut raw = String::new();
        client.read_to_string(&mut raw).unwrap();
        assert!(raw.starts_with("HTTP/1.1 200"), "{label}: {raw}");
    }

    let calls = wait_for_calls(&engine, 3);
    let find = |model: &str| {
        calls
            .iter()
            .find(|c| c.model.as_deref() == Some(model))
            .unwrap_or_else(|| panic!("missing call for model {model}: {calls:?}"))
    };
    let ant = find("claude-sonnet-4-6");
    assert_eq!(
        (ant.input_tokens, ant.output_tokens, ant.cached_tokens),
        (Some(60), Some(95), Some(20))
    );
    let resp = find("gpt-4.1");
    assert_eq!(
        (resp.input_tokens, resp.output_tokens, resp.cached_tokens),
        (Some(250), Some(60), Some(150))
    );
    let gem = find("gemini-2.5-pro");
    assert_eq!(
        (gem.input_tokens, gem.output_tokens, gem.cached_tokens),
        (Some(400), Some(100), Some(100))
    );
}

#[test]
fn sse_early_client_disconnect_records_client_disconnect_and_partial_usage() {
    let state = TempDir::new().unwrap();
    let (engine, port) = open_proxy(&state);

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let (done_tx, done_rx) = mpsc::channel::<()>();

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_http_request(&mut stream);
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n",
            )
            .unwrap();
        // Anthropic message_start carries input+cache tokens upfront.
        write_chunk(
            &mut stream,
            b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"model\":\"claude-opus-4-6\",\"usage\":{\"input_tokens\":100,\"cache_read_input_tokens\":40,\"output_tokens\":2}}}\n\n",
        );
        // Keep upstream open so the client disconnects mid-stream.
        let _ = done_rx.recv_timeout(Duration::from_secs(5));
        // Send one more chunk after client disconnect so hyper detects the closed socket promptly.
        write_chunk(&mut stream, b"data: {\"delta\":\"tail\"}\n\n");
        let _ = stream.write_all(b"0\r\n\r\n");
    });

    bind(
        &engine,
        "disc",
        "/disc",
        &format!("http://127.0.0.1:{upstream_port}"),
    );

    {
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            client,
            "POST /disc/v1/messages HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
        )
        .unwrap();
        let mut reader = BufReader::new(client);
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap() > 0 {
            if line.contains("message_start") {
                break;
            }
            line.clear();
        }
        // Drop `reader` / TCP connection immediately before upstream EOF.
    }
    let _ = done_tx.send(());

    let calls = wait_for_calls(&engine, 1);
    let call = &calls[0];
    assert_eq!(call.outcome, CallOutcome::ClientDisconnect);
    assert_eq!(call.model.as_deref(), Some("claude-opus-4-6"));
    assert_eq!(call.input_tokens, Some(140));
    assert_eq!(call.output_tokens, Some(2));
    assert_eq!(call.cached_tokens, Some(40));
}

#[test]
fn head_and_204_with_sse_content_type_record_completed_not_client_disconnect() {
    let state = TempDir::new().unwrap();
    let (engine, port) = open_proxy(&state);

    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        // Request 1: HEAD -> 200 text/event-stream (no body).
        let (mut s1, _) = listener.accept().unwrap();
        read_http_request(&mut s1);
        let _ = s1.write_all(
            b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
        );
        // Request 2: POST -> 204 text/event-stream (no body).
        let (mut s2, _) = listener.accept().unwrap();
        read_http_request(&mut s2);
        let _ = s2.write_all(
            b"HTTP/1.1 204 No Content\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
        );
    });

    bind(
        &engine,
        "bodyless",
        "/bodyless",
        &format!("http://127.0.0.1:{upstream_port}"),
    );

    for req in [
        format!("HEAD /bodyless/events HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\nconnection: close\r\n\r\n"),
        format!("POST /bodyless/events HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"),
    ] {
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        client.write_all(req.as_bytes()).unwrap();
        let mut raw = String::new();
        let _ = client.read_to_string(&mut raw);
        assert!(raw.starts_with("HTTP/1.1 200") || raw.starts_with("HTTP/1.1 204"), "{raw}");
    }

    let calls = wait_for_calls(&engine, 2);
    assert!(
        calls.iter().all(|c| c.outcome == CallOutcome::Completed),
        "HEAD/204 must record Completed, not ClientDisconnect: {calls:?}"
    );
}
