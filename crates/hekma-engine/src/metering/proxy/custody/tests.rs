//! Story 22-2: key custody end to end — a supervised custodied agent's Run
//! Key through the real proxy to a TLS fake provider that records what it
//! receives and echoes the presented key back.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::{AdapterRef, Engine, EngineOptions, MeteringProxyOptions};

/// The custodied key (the agent must never see it; the provider must).
const SENTINEL: &str = "sk-e2e-custody-sentinel-0123456789";
const SECRET: &str = "HEKMA_E2E_CUSTODY_KEY";

/// One request the fake provider received: its request line and headers.
type Seen = Arc<Mutex<Vec<String>>>;

/// A TLS fake provider on `localhost`: accepts `Bearer <SENTINEL>` only
/// (anything else is `401`), records every request, and echoes the
/// presented credential in a header and in the body (the redaction probe).
fn tls_provider() -> (u16, Vec<u8>, Seen) {
    let certified = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = certified.cert.der().to_vec();
    let key = certified.signing_key.serialize_der();
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = Arc::new(
        rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![rustls::pki_types::CertificateDer::from(cert.clone())],
                rustls::pki_types::PrivateKeyDer::Pkcs8(key.into()),
            )
            .unwrap(),
    );
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen: Seen = Arc::default();
    let record = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let config = Arc::clone(&config);
            let record = Arc::clone(&record);
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let Ok(conn) = rustls::ServerConnection::new(config) else {
                    return;
                };
                let mut tls = rustls::StreamOwned::new(conn, stream);
                let mut raw = Vec::new();
                let mut buffer = [0u8; 4096];
                let head_end = loop {
                    match tls.read(&mut buffer) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buffer[..n]),
                    }
                    if let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break at;
                    }
                };
                let head = String::from_utf8_lossy(&raw[..head_end]).to_string();
                let length = head
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                while raw.len() < head_end + 4 + length {
                    match tls.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => raw.extend_from_slice(&buffer[..n]),
                    }
                }
                record.lock().unwrap().push(head.clone());
                let presented = head
                    .lines()
                    .find_map(|l| {
                        let lower = l.to_ascii_lowercase();
                        lower
                            .starts_with("authorization:")
                            .then(|| l["authorization:".len()..].trim().to_string())
                    })
                    .unwrap_or_default();
                let (status, body) = if presented == format!("Bearer {SENTINEL}") {
                    (
                        "200 OK",
                        format!(
                            r#"{{"model":"gpt-demo","usage":{{"prompt_tokens":10,"completion_tokens":5}},"echo":"{presented}"}}"#
                        ),
                    )
                } else {
                    (
                        "401 Unauthorized",
                        r#"{"error":"invalid api key"}"#.to_string(),
                    )
                };
                let _ = tls.write_all(
                    format!(
                        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\nx-echo: {presented}\r\n\
                         content-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                );
                let _ = tls.flush();
                tls.conn.send_close_notify();
                let _ = tls.flush();
            });
        }
    });
    (port, cert, seen)
}

/// A raw HTTP/1.1 request to the proxy; `(status, headers, body)`.
fn send(port: u16, method: &str, path: &str, headers: &[(&str, &str)]) -> (u16, String, String) {
    let body = r#"{"model":"gpt-demo","messages":[]}"#;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\nconnection: close\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str(&format!(
        "content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    ));
    stream.write_all(request.as_bytes()).unwrap();
    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    let status = raw
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    (status, head.to_string(), body.to_string())
}

/// One HTTPS call straight to the fake provider with `Bearer <key>`,
/// trusting `root`; the response status.
fn direct_call(port: u16, root: &[u8], key: &str) -> u16 {
    let config = crate::metering::relay::tls_config_with_root(root);
    let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
    let conn = rustls::ClientConnection::new(config, name).unwrap();
    let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut tls = rustls::StreamOwned::new(conn, tcp);
    tls.write_all(
        format!(
            "POST /v1/chat/completions HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {key}\r\n\
             connection: close\r\ncontent-length: 0\r\n\r\n"
        )
        .as_bytes(),
    )
    .unwrap();
    let mut raw = Vec::new();
    let _ = tls.read_to_end(&mut raw);
    String::from_utf8_lossy(&raw)
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap_or(0)
}

fn write_manifest(dir: &Path, dump: &Path) {
    let bin = hekma_conformance::fake_agent_bin();
    let body = format!(
        "contract_version = \"1.0.0\"\n\n[adapter]\nkind = \"custody-e2e\"\n\n\
         [lifecycle.start]\nexec = {exec:?}\nargs = [\"--linger-ms\", \"600000\", \"--dump\", {dump:?}]\n\n\
         [capabilities.interaction]\nlinux = \"guaranteed\"\nmacos = \"guaranteed\"\nwindows = \"guaranteed\"\n\n\
         [metering]\nsource = \"engine-observed\"\n\n\
         [config.\"metering.base_url\"]\nenv = \"OPENAI_BASE_URL\"\n\n\
         [config.\"provider.api_key\"]\nenv = \"OPENAI_API_KEY\"\n",
        exec = bin.to_string_lossy(),
        dump = dump.to_string_lossy(),
    );
    std::fs::write(dir.join("adapter.toml"), body).unwrap();
}

fn dumped_env(path: &Path, var: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Some(value) = text
                .lines()
                .find_map(|line| line.strip_prefix(&format!("env={var}=")))
            {
                return value.to_string();
            }
        }
        assert!(
            Instant::now() < deadline,
            "{var} never appeared in {path:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_custodied_call_carries_the_held_key_only_to_its_pinned_origin_and_masks_it_on_the_way_back() {
    let (provider_port, root, seen) = tls_provider();
    let root_copy = root.clone();
    let origin = format!("https://localhost:{provider_port}");
    let state = tempfile::tempdir().unwrap();
    // The key resolves from the environment; its pins sit beside it in
    // the secrets file.
    std::env::set_var(SECRET, SENTINEL);
    let secrets = state.path().join("secrets.toml");
    std::fs::write(
        &secrets,
        format!(
            "[custody.{SECRET}]\norigins = [\"{origin}\"]\npaths = [\"/v1/chat/completions\"]\n"
        ),
    )
    .unwrap();
    crate::backends::restrict_to_owner(&secrets).unwrap();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                test_root_der: Some(root.clone()),
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let proxy_port = engine.metering_proxy().unwrap().port;
    let manifest = tempfile::tempdir().unwrap();
    let dump = manifest.path().join("dump.txt");
    write_manifest(manifest.path(), &dump);
    let facade = engine.blocking();
    facade
        .register_with_adapter("e2e", &AdapterRef::Manifest(manifest.path().to_path_buf()))
        .unwrap();
    facade
        .set_config("e2e", "provider.api_key", &format!("secret:{SECRET}"))
        .unwrap();
    facade
        .set_config("e2e", "metering.upstream_base_url", &format!("{origin}/v1"))
        .unwrap();
    facade.start("e2e").unwrap();
    let run_key = dumped_env(&dump, "OPENAI_API_KEY");
    let base = dumped_env(&dump, "OPENAI_BASE_URL");
    assert!(run_key.starts_with("hk_run_"), "{run_key}");
    let route = base
        .split_once(&format!(":{proxy_port}"))
        .unwrap()
        .1
        .to_string();
    let bearer = format!("Bearer {run_key}");

    // The swap: the provider sees the held key once, in its own scheme,
    // and never a Run Key; the agent's answer has the key masked.
    let (status, head, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/chat/completions"),
        &[("authorization", &bearer)],
    );
    assert_eq!(status, 200, "{head}\n{body}");
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let request = &seen[0];
        assert!(request.contains(&format!("Bearer {SENTINEL}")), "{request}");
        assert!(
            !request.contains("hk_"),
            "a Run Key reached the provider: {request}"
        );
        assert!(
            !request.to_ascii_lowercase().contains("x-hekma-run-key"),
            "{request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("accept-encoding: identity"),
            "{request}"
        );
    }
    assert!(!body.contains(SENTINEL), "the held key came back: {body}");
    assert!(!head.contains(SENTINEL), "the held key came back: {head}");
    assert!(body.contains("hekma_redacted_key"), "{body}");
    assert!(head.contains("hekma_redacted_key"), "{head}");

    // A path outside the key's list: refused, nothing forwarded.
    let (status, _, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/files"),
        &[("authorization", &bearer)],
    );
    assert_eq!(status, 400, "{body}");
    assert!(body.contains("hekma_path_not_allowed"), "{body}");
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "nothing reached the provider"
    );

    // A rebinding-shaped Host: refused before any dial.
    let mut stream = TcpStream::connect(("127.0.0.1", proxy_port)).unwrap();
    stream
        .write_all(
            format!(
                "POST {route}/chat/completions HTTP/1.1\r\nhost: evil.example\r\n\
                 authorization: {bearer}\r\nconnection: close\r\ncontent-length: 0\r\n\r\n"
            )
            .as_bytes(),
        )
        .unwrap();
    let mut raw = String::new();
    let _ = stream.read_to_string(&mut raw);
    assert!(raw.starts_with("HTTP/1.1 403"), "{raw}");
    assert!(raw.contains("hekma_bad_host"), "{raw}");
    assert_eq!(seen.lock().unwrap().len(), 1);

    // A cache miss (a binding's key, or a custodied Run adopted after a
    // restart) resolves once and the call still swaps.
    engine.clear_custody_cache_for_test();
    let (status, _, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/chat/completions"),
        &[("authorization", &bearer)],
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(seen.lock().unwrap().len(), 2);
    // A miss whose key no longer resolves: refused, never forwarded bare.
    engine.clear_custody_cache_for_test();
    std::env::remove_var(SECRET);
    let (status, _, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/chat/completions"),
        &[("authorization", &bearer)],
    );
    assert_eq!(status, 400, "{body}");
    assert!(body.contains("hekma_custody_unavailable"), "{body}");
    // A held value that cannot travel in a header: refused, not mangled.
    engine.clear_custody_cache_for_test();
    std::env::set_var(SECRET, "bad\nkey");
    let (status, _, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/chat/completions"),
        &[("authorization", &bearer)],
    );
    assert_eq!(status, 400, "{body}");
    assert!(body.contains("hekma_bad_target"), "{body}");
    assert_eq!(
        seen.lock().unwrap().len(),
        2,
        "nothing more reached the provider"
    );
    std::env::set_var(SECRET, SENTINEL);

    // Fail closed: the Run Key dialled straight at the provider (around
    // the proxy) is not a provider key — the provider refuses it.
    let status = direct_call(provider_port, &root_copy, &run_key);
    assert_eq!(status, 401, "the provider accepted a Run Key");
    facade.stop("e2e", Some(Duration::from_secs(5))).unwrap();
}

#[test]
fn revealing_a_custodied_key_records_one_event_naming_it_and_never_its_value() {
    // AC (R2.15): the reveal of a custodied key commits a `secret_revealed`
    // event naming the secret — on the bus, never the value — before the
    // value is shown; an opted-out instance custodies nothing and records
    // nothing.
    let state = tempfile::tempdir().unwrap();
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let manifest = tempfile::tempdir().unwrap();
    write_manifest(manifest.path(), &manifest.path().join("unused.txt"));
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            "revealer",
            &AdapterRef::Manifest(manifest.path().to_path_buf()),
        )
        .unwrap();
    std::env::set_var(SECRET, SENTINEL);
    facade
        .set_config("revealer", "provider.api_key", &format!("secret:{SECRET}"))
        .unwrap();
    // A malformed instance name is refused before anything is read.
    assert!(facade.note_secret_revealed("Bad Name").is_err());
    let mut events = facade.subscribe();
    let event = facade
        .note_secret_revealed("revealer")
        .unwrap()
        .expect("a custodied key's reveal is recorded");
    assert_eq!(event.instance, "revealer");
    assert_eq!(event.secrets, vec![SECRET.to_string()]);
    let published = events.try_recv().expect("the event is on the bus");
    let json = serde_json::to_string(&published).unwrap();
    assert!(json.contains("\"kind\":\"secret_revealed\""), "{json}");
    assert!(json.contains(SECRET), "{json}");
    assert!(
        !json.contains(SENTINEL),
        "the value reached the event: {json}"
    );

    facade
        .set_config("revealer", "provider.custody", "off")
        .unwrap();
    assert!(facade.note_secret_revealed("revealer").unwrap().is_none());
    assert!(
        events.try_recv().is_err(),
        "nothing recorded when nothing is custodied"
    );
}

#[test]
fn acp_agent_under_custody_receives_run_key_in_openai_api_key_and_proxy_swaps_it() {
    // dec-p693rr: BuiltinAcp maps `provider.api_key` to `OPENAI_API_KEY`.
    // Under key custody (default on), an observed `acp` agent gets its launch
    // Run Key in `OPENAI_API_KEY` (never the real provider key), and the proxy
    // swaps in the real key on its way to the pinned TLS origin.
    let (provider_port, root, seen) = tls_provider();
    let origin = format!("https://localhost:{provider_port}");
    let state = tempfile::tempdir().unwrap();
    let secret = "HEKMA_ACP_CUSTODY_KEY";
    std::env::set_var(secret, SENTINEL);
    let secrets = state.path().join("secrets.toml");
    std::fs::write(
        &secrets,
        format!(
            "[custody.{secret}]\norigins = [\"{origin}\"]\npaths = [\"/v1/chat/completions\"]\n"
        ),
    )
    .unwrap();
    crate::backends::restrict_to_owner(&secrets).unwrap();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: MeteringProxyOptions {
                test_root_der: Some(root),
                ..MeteringProxyOptions::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let proxy_port = engine.metering_proxy().unwrap().port;
    let dump_dir = tempfile::tempdir().unwrap();
    let dump = dump_dir.path().join("acp-env.txt");
    let fake_acp = hekma_conformance::fake_acp_agent_bin();
    let facade = engine.blocking();
    facade.register("acp-custody", "acp").unwrap();
    facade
        .set_config("acp-custody", "acp.command", &fake_acp.to_string_lossy())
        .unwrap();
    facade
        .set_config("acp-custody", "acp.args", "--mode chunky")
        .unwrap();
    facade
        .set_config(
            "acp-custody",
            "agent.FAKE_ACP_DUMP_ENV",
            &dump.to_string_lossy(),
        )
        .unwrap();
    facade
        .set_config(
            "acp-custody",
            "provider.api_key",
            &format!("secret:{secret}"),
        )
        .unwrap();
    facade
        .set_config(
            "acp-custody",
            "metering.upstream_base_url",
            &format!("{origin}/v1"),
        )
        .unwrap();

    // Second-delivery refusal holds under custody: adding
    // `agent.OPENAI_API_KEY` must be refused before any state change.
    facade.register("acp-dup", "acp").unwrap();
    facade
        .set_config("acp-dup", "acp.command", &fake_acp.to_string_lossy())
        .unwrap();
    facade
        .set_config("acp-dup", "acp.args", "--mode chunky")
        .unwrap();
    facade
        .set_config("acp-dup", "provider.api_key", &format!("secret:{secret}"))
        .unwrap();
    facade
        .set_config(
            "acp-dup",
            "metering.upstream_base_url",
            &format!("{origin}/v1"),
        )
        .unwrap();
    facade
        .set_config(
            "acp-dup",
            "agent.OPENAI_API_KEY",
            &format!("secret:{secret}"),
        )
        .unwrap();
    let err = facade.start("acp-dup").unwrap_err();
    assert!(
        matches!(err, crate::EngineError::Custody { .. }),
        "expected Custody refusal, got {err:?}"
    );

    facade.start("acp-custody").unwrap();
    let run_key = dumped_env(&dump, "OPENAI_API_KEY");
    let base = dumped_env(&dump, "OPENAI_BASE_URL");
    assert!(
        run_key.starts_with("hk_run_"),
        "custodied acp agent must get a Run Key in OPENAI_API_KEY, got {run_key}"
    );
    assert_ne!(run_key, SENTINEL, "the real key must never reach the agent");
    let route = base
        .split_once(&format!(":{proxy_port}"))
        .unwrap()
        .1
        .to_string();
    let bearer = format!("Bearer {run_key}");
    let (status, head, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/chat/completions"),
        &[("authorization", &bearer)],
    );
    assert_eq!(status, 200, "head={head} body={body}");
    {
        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0].contains(&format!("Bearer {SENTINEL}")),
            "provider must see the swapped held key: {}",
            requests[0]
        );
    }
    assert!(!body.contains(SENTINEL), "held key leaked in body: {body}");
    facade
        .stop("acp-custody", Some(Duration::from_secs(5)))
        .unwrap();
}

#[test]
fn acp_agent_with_custody_off_receives_real_provider_key_in_openai_api_key() {
    // dec-p693rr: with `provider.custody = off`, `provider.api_key`
    // delivers the real resolved key into `OPENAI_API_KEY` with no
    // `agent.OPENAI_API_KEY` workaround, and when `provider.api_key` is unset
    // the mapping is a no-op.
    let state = tempfile::tempdir().unwrap();
    let secret_name = "HEKMA_ACP_OPT_OUT_KEY";
    let real_key = "sk-acp-opt-out-real-key-9876543210";
    std::env::set_var(secret_name, real_key);
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let dump_dir = tempfile::tempdir().unwrap();
    let dump = dump_dir.path().join("acp-optout-env.txt");
    let fake_acp = hekma_conformance::fake_acp_agent_bin();
    let facade = engine.blocking();

    facade.register("acp-optout", "acp").unwrap();
    facade
        .set_config("acp-optout", "acp.command", &fake_acp.to_string_lossy())
        .unwrap();
    facade
        .set_config("acp-optout", "acp.args", "--mode chunky")
        .unwrap();
    facade
        .set_config(
            "acp-optout",
            "agent.FAKE_ACP_DUMP_ENV",
            &dump.to_string_lossy(),
        )
        .unwrap();
    facade
        .set_config(
            "acp-optout",
            "metering.upstream_base_url",
            "http://127.0.0.1:1/v1",
        )
        .unwrap();
    facade
        .set_config(
            "acp-optout",
            "provider.api_key",
            &format!("secret:{secret_name}"),
        )
        .unwrap();
    facade
        .set_config("acp-optout", "provider.custody", "off")
        .unwrap();

    facade.start("acp-optout").unwrap();
    assert_eq!(dumped_env(&dump, "OPENAI_API_KEY"), real_key);
    assert!(
        dumped_env(&dump, "OPENAI_BASE_URL").contains("/_hekma/runs/"),
        "observed acp agent must also receive its Run route in OPENAI_BASE_URL"
    );
    facade
        .stop("acp-optout", Some(Duration::from_secs(5)))
        .unwrap();

    // Unmetered / unset `provider.api_key`: mapping is a no-op (nothing
    // injected into launch.env).
    let mapping = crate::adapter::native_config_mapping("acp").unwrap();
    let effective = facade
        .effective_config("acp-optout", crate::domain::ConfigLayer::empty())
        .unwrap();
    let mut without_key = effective;
    without_key.remove("provider.api_key");
    let mut launch = crate::adapter::StartLaunch {
        exec: "opencode".into(),
        args: vec!["acp".into()],
        env: std::collections::BTreeMap::new(),
    };
    crate::adapter::apply_config_mapping(
        &mut launch,
        &mapping,
        &without_key,
        &std::collections::BTreeMap::new(),
        state.path(),
    )
    .unwrap();
    assert!(
        !launch.env.contains_key("OPENAI_API_KEY"),
        "unset provider.api_key must not inject OPENAI_API_KEY: {:?}",
        launch.env
    );
}

#[test]
fn custodied_sse_stream_redacts_split_secret_and_refuses_compressed_response() {
    // Phase 2A: (1) a custodied SSE response echoing the held key split across
    // multiple chunk boundaries is redacted through the sliding window while
    // usage is still recorded; (2) a misbehaving upstream returning a
    // compressed Content-Encoding under custody is refused with 502 rather
    // than relaying uninspectable bytes.
    let certified = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = certified.cert.der().to_vec();
    let key = certified.signing_key.serialize_der();
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = Arc::new(
        rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![rustls::pki_types::CertificateDer::from(cert.clone())],
                rustls::pki_types::PrivateKeyDer::Pkcs8(key.into()),
            )
            .unwrap(),
    );
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let upstream_port = listener.local_addr().unwrap().port();
    let secret_str = "sk-split+stream\"key/999";
    let secret_env = "HEKMA_STREAM_CUSTODY_TEST_KEY";
    std::env::set_var(secret_env, secret_str);

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let config = Arc::clone(&config);
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let Ok(conn) = rustls::ServerConnection::new(config) else {
                    return;
                };
                let mut tls = rustls::StreamOwned::new(conn, stream);
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let head_end = loop {
                    match tls.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    if let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break at;
                    }
                };
                let head = String::from_utf8_lossy(&raw[..head_end]).to_string();
                let first_line = head.lines().next().unwrap_or("");
                if first_line.contains("/compressed") {
                    let body = b"fake-gzip-bytes";
                    let _ = tls.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-encoding: gzip\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                    let _ = tls.write_all(body);
                } else {
                    let payload = format!(
                        "data: {{\"model\":\"gpt-stream\",\"echo_raw\":\"{secret_str}\",\"echo_json\":\"sk-split+stream\\\"key/999\",\"echo_url\":\"sk-split%2Bstream%22key%2F999\"}}\n\n\
                         data: {{\"model\":\"gpt-stream\",\"usage\":{{\"prompt_tokens\":33,\"completion_tokens\":12}}}}\n\ndata: [DONE]\n\n"
                    );
                    let _ = tls.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nx-echo: {secret_str}\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n"
                        )
                        .as_bytes(),
                    );
                    // Drip 5 bytes per chunk to split every needle across chunk boundaries.
                    for chunk in payload.as_bytes().chunks(5) {
                        let _ = write!(tls, "{:x}\r\n", chunk.len());
                        let _ = tls.write_all(chunk);
                        let _ = tls.write_all(b"\r\n");
                        let _ = tls.flush();
                    }
                    let _ = tls.write_all(b"0\r\n\r\n");
                }
                let _ = tls.flush();
                tls.conn.send_close_notify();
                let _ = tls.flush();
            });
        }
    });

    let state = tempfile::tempdir().unwrap();
    let origin = format!("https://localhost:{upstream_port}");
    let secrets = state.path().join("secrets.toml");
    std::fs::write(
        &secrets,
        format!("[custody.{secret_env}]\norigins = [\"{origin}\"]\npaths = [\"/v1/chat/completions\", \"/v1/compressed\"]\n"),
    )
    .unwrap();
    crate::backends::restrict_to_owner(&secrets).unwrap();

    let options = EngineOptions {
        metering_proxy: MeteringProxyOptions {
            enabled: true,
            port: 0,
            test_root_der: Some(cert),
            ..MeteringProxyOptions::default()
        },
        ..EngineOptions::default()
    };
    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), options).unwrap();
    let proxy_port = engine.metering_proxy().unwrap().port;
    let facade = engine.blocking();
    let dump_dir = tempfile::tempdir().unwrap();
    let dump = dump_dir.path().join("stream-custody-env.txt");
    let fake_acp = hekma_conformance::fake_acp_agent_bin();
    facade.register("stream-custody-agent", "acp").unwrap();
    facade
        .set_config(
            "stream-custody-agent",
            "acp.command",
            &fake_acp.to_string_lossy(),
        )
        .unwrap();
    facade
        .set_config("stream-custody-agent", "acp.args", "--mode chunky")
        .unwrap();
    facade
        .set_config(
            "stream-custody-agent",
            "agent.FAKE_ACP_DUMP_ENV",
            &dump.to_string_lossy(),
        )
        .unwrap();
    facade
        .set_config(
            "stream-custody-agent",
            "provider.api_key",
            &format!("secret:{secret_env}"),
        )
        .unwrap();
    facade
        .set_config(
            "stream-custody-agent",
            "metering.upstream_base_url",
            &format!("{origin}/v1"),
        )
        .unwrap();
    facade.start("stream-custody-agent").unwrap();
    let run_key = dumped_env(&dump, "OPENAI_API_KEY");
    let base = dumped_env(&dump, "OPENAI_BASE_URL");
    let route = base
        .split_once(&format!(":{proxy_port}"))
        .unwrap()
        .1
        .to_string();
    let auth = format!("Bearer {run_key}");

    // 1. Streaming SSE with split raw + JSON-escaped + percent-encoded secret:
    let (status, head, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/chat/completions"),
        &[("authorization", &auth)],
    );
    assert_eq!(status, 200, "head={head} body={body}");
    assert!(!head.contains(secret_str), "header leaked secret: {head}");
    assert!(!body.contains(secret_str), "raw secret leaked: {body}");
    assert!(
        !body.contains("sk-split+stream\\\"key/999"),
        "json secret leaked: {body}"
    );
    assert!(
        !body.contains("sk-split%2Bstream%22key%2F999"),
        "url secret leaked: {body}"
    );
    assert_eq!(
        body.matches(crate::metering::proxy::wire::REDACTION_MASK)
            .count(),
        3,
        "all 3 encoded occurrences must be redacted: {body}"
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let calls = facade
            .list_calls(crate::CallsQuery {
                limit: 10,
                ..crate::CallsQuery::default()
            })
            .unwrap()
            .items;
        if calls
            .iter()
            .any(|c| c.input_tokens == Some(33) && c.output_tokens == Some(12))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "streaming usage not recorded: {calls:?}"
        );
        std::thread::sleep(Duration::from_millis(25));
    }

    // 2. Compressed upstream response under custody must be refused with 502:
    let (status, _head, body) = send(
        proxy_port,
        "POST",
        &format!("{route}/compressed"),
        &[("authorization", &auth)],
    );
    assert_eq!(
        status, 502,
        "compressed custodied response must be refused: {body}"
    );
    assert!(!body.contains("fake-gzip-bytes"), "{body}");
    facade
        .stop("stream-custody-agent", Some(Duration::from_secs(5)))
        .unwrap();
}
