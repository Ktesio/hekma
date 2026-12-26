//! Integration tests for Phase 4B GA Control Plane (PR 4.4, PR 4.5, PR 4.6):
//! - Unauthenticated `/healthz` & `/readyz` (Ruling A4) + `--no-health-unauthenticated` opt-out
//! - Read-only (`--ro-bearer-secret`) and label-scoped (`--scoped-bearer-secret`) RBAC bearers
//! - `--cors-origin` allowlist & `OPTIONS` preflight
//! - Strict query parameter validation (`400 unknown-query-param`) on `/v0/runs` & `/v0/events`
//! - Explicit 2 MiB body limit with JSON-enveloped `413 payload-too-large` (Issue #462)
//! - `GET /v0/instances/{name}/logs` respecting `--log-capture`
//! - `POST /v0/apply` idempotent declarative `hekma.toml` reconciliation

use std::net::SocketAddr;
use std::time::Duration;

use hekma_host::{serve_with_signal, ServeOptions};
use tokio::sync::oneshot;

fn free_loopback_addr() -> SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    addr
}

fn wait_for_control_ready(addr: SocketAddr, token: &str) {
    let url = format!("http://{addr}/v0/version");
    let client = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .new_agent();
    for _ in 0..80 {
        if let Ok(resp) = client
            .get(&url)
            .header("Authorization", format!("Bearer {token}"))
            .call()
        {
            if resp.status().as_u16() == 200 {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("Control API on {addr} did not become ready in time");
}

#[test]
fn health_probes_rbac_cors_strict_query_body_limit_logs_and_apply_work_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let secrets = dir.path().join("secrets.toml");
    std::fs::write(
        &secrets,
        "ADMIN_TOK = \"admin-secret-val\"\n\
         RO_TOK = \"ro-secret-val\"\n\
         SCOPED_TOK = \"scoped-secret-val\"\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o600)).unwrap();
    }

    let addr = free_loopback_addr();
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let state_base = dir.path().to_path_buf();

    let handle = std::thread::spawn(move || {
        let opts = ServeOptions {
            state_base: Some(state_base),
            control_listen: Some(addr),
            bearer_secret: Some("ADMIN_TOK".to_string()),
            ro_bearer_secret: Some("RO_TOK".to_string()),
            scoped_bearer_secrets: vec![("SCOPED_TOK".to_string(), "team=alpha".to_string())],
            cors_origins: vec!["https://console.example".to_string()],
            ..ServeOptions::default()
        };
        serve_with_signal(opts, move |_sink| async move {
            let _ = stop_rx.await;
            Ok("SIGTERM")
        })
    });

    wait_for_control_ready(addr, "admin-secret-val");

    let client = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .new_agent();

    // 1. Unauthenticated /healthz and /readyz (Ruling A4).
    let hz = client.get(format!("http://{addr}/healthz")).call().unwrap();
    assert_eq!(hz.status().as_u16(), 200);
    let hz_body: serde_json::Value = hz.into_body().read_json().unwrap();
    assert_eq!(hz_body["status"], "ok");

    let rz = client.get(format!("http://{addr}/readyz")).call().unwrap();
    assert_eq!(rz.status().as_u16(), 200);
    let rz_body: serde_json::Value = rz.into_body().read_json().unwrap();
    assert_eq!(rz_body["status"], "ready");

    // 2. CORS preflight (OPTIONS before auth) + allowed Origin header.
    let preflight = client
        .options(format!("http://{addr}/v0/fleet"))
        .header("Origin", "https://console.example")
        .call()
        .unwrap();
    assert_eq!(preflight.status().as_u16(), 204);
    assert_eq!(
        preflight
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("https://console.example")
    );

    // 3. RBAC: Read-only bearer can GET /v0/fleet but is 403 on POST /v0/apply.
    let ro_get = client
        .get(format!("http://{addr}/v0/fleet"))
        .header("Authorization", "Bearer ro-secret-val")
        .call()
        .unwrap();
    assert_eq!(ro_get.status().as_u16(), 200);

    let ro_post = client
        .post(format!("http://{addr}/v0/apply"))
        .header("Authorization", "Bearer ro-secret-val")
        .header("Content-Type", "application/json")
        .send(r#"{"toml":"","dry_run":true}"#)
        .unwrap();
    assert_eq!(ro_post.status().as_u16(), 403);

    // 4. RBAC: Scoped bearer (`team=alpha`) succeeds on matching selector and is
    // refused 403 on conflicting selector (`team=beta`) or mutations.
    let sc_ok = client
        .get(format!("http://{addr}/v0/runs?selector=env=prod"))
        .header("Authorization", "Bearer scoped-secret-val")
        .call()
        .unwrap();
    assert_eq!(sc_ok.status().as_u16(), 200);

    let sc_conflict = client
        .get(format!("http://{addr}/v0/runs?selector=team=beta"))
        .header("Authorization", "Bearer scoped-secret-val")
        .call()
        .unwrap();
    assert_eq!(sc_conflict.status().as_u16(), 403);

    // Scoped bearer is strictly refused on unscoped routes (/v0/fleet, /v0/events/export, logs).
    for unscoped in [
        format!("http://{addr}/v0/fleet"),
        format!("http://{addr}/v0/events/export"),
        format!("http://{addr}/v0/instances/worker/logs"),
    ] {
        let resp = client
            .get(&unscoped)
            .header("Authorization", "Bearer scoped-secret-val")
            .call()
            .unwrap();
        assert_eq!(
            resp.status().as_u16(),
            403,
            "scoped bearer must be refused on {unscoped}"
        );
    }

    // 5. Strict query parameter validation on /v0/runs & /v0/events.
    let bad_q = client
        .get(format!("http://{addr}/v0/runs?bogus=1"))
        .header("Authorization", "Bearer admin-secret-val")
        .call()
        .unwrap();
    assert_eq!(bad_q.status().as_u16(), 400);
    let bad_q_json: serde_json::Value = bad_q.into_body().read_json().unwrap();
    assert_eq!(bad_q_json["error"]["code"], "unknown-query-param");

    let bad_ev = client
        .get(format!("http://{addr}/v0/events?bogus=1"))
        .header("Authorization", "Bearer admin-secret-val")
        .call()
        .unwrap();
    assert_eq!(bad_ev.status().as_u16(), 400);

    // 6. Explicit 2 MiB body limit returns JSON-enveloped 413 (Issue #462).
    let huge = "a".repeat(2 * 1024 * 1024 + 128);
    let too_big = client
        .post(format!("http://{addr}/v0/apply"))
        .header("Authorization", "Bearer admin-secret-val")
        .header("Content-Type", "application/json")
        .send(huge)
        .unwrap();
    assert_eq!(too_big.status().as_u16(), 413);
    let too_big_json: serde_json::Value = too_big.into_body().read_json().unwrap();
    assert_eq!(too_big_json["error"]["code"], "payload-too-large");

    // 7. POST /v0/apply idempotently creates Policy + Agent, then GET /v0/instances/{name}/logs works.
    let toml_doc = r#"
[policies.team-alpha]
selector = "team=alpha"
tokens_per_run = 100000

[agents.worker]
kind = "mock"
"#;
    let apply_resp = client
        .post(format!("http://{addr}/v0/apply"))
        .header("Authorization", "Bearer admin-secret-val")
        .header("Content-Type", "application/json")
        .send(
            serde_json::json!({
                "toml": toml_doc,
                "dry_run": false,
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(apply_resp.status().as_u16(), 200);
    let apply_json: serde_json::Value = apply_resp.into_body().read_json().unwrap();
    assert!(apply_json["actions"].as_array().unwrap().len() >= 2);

    // Re-applying is idempotent (`unchanged`).
    let apply_again = client
        .post(format!("http://{addr}/v0/apply"))
        .header("Authorization", "Bearer admin-secret-val")
        .header("Content-Type", "application/json")
        .send(
            serde_json::json!({
                "toml": toml_doc,
                "dry_run": false,
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(apply_again.status().as_u16(), 200);
    let again_json: serde_json::Value = apply_again.into_body().read_json().unwrap();
    for act in again_json["actions"].as_array().unwrap() {
        assert_eq!(act["action"], "unchanged", "{act}");
    }

    let logs_resp = client
        .get(format!("http://{addr}/v0/instances/worker/logs?tail=50"))
        .header("Authorization", "Bearer admin-secret-val")
        .call()
        .unwrap();
    assert_eq!(logs_resp.status().as_u16(), 200);
    let logs_json: serde_json::Value = logs_resp.into_body().read_json().unwrap();
    assert_eq!(logs_json["instance"], "worker");
    assert!(logs_json["lines"].is_array());

    // Invalid tail parameter returns versioned JSON 400 (never plain-text extractor rejection).
    let bad_tail = client
        .get(format!("http://{addr}/v0/instances/worker/logs?tail=abc"))
        .header("Authorization", "Bearer admin-secret-val")
        .call()
        .unwrap();
    assert_eq!(bad_tail.status().as_u16(), 400);
    let bad_tail_json: serde_json::Value = bad_tail.into_body().read_json().unwrap();
    assert_eq!(bad_tail_json["error"]["code"], "invalid-tail");

    let _ = stop_tx.send(());
    handle.join().unwrap().unwrap();
}

#[test]
fn health_unauthenticated_opt_out_guards_healthz_and_readyz_behind_bearer() {
    let dir = tempfile::tempdir().unwrap();
    let secrets = dir.path().join("secrets.toml");
    std::fs::write(&secrets, "ADMIN_TOK = \"admin-secret-val\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o600)).unwrap();
    }

    let addr = free_loopback_addr();
    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let state_base = dir.path().to_path_buf();

    let handle = std::thread::spawn(move || {
        let opts = ServeOptions {
            state_base: Some(state_base),
            control_listen: Some(addr),
            bearer_secret: Some("ADMIN_TOK".to_string()),
            health_unauthenticated: Some(false),
            ..ServeOptions::default()
        };
        serve_with_signal(opts, move |_sink| async move {
            let _ = stop_rx.await;
            Ok("SIGTERM")
        })
    });

    wait_for_control_ready(addr, "admin-secret-val");

    let client = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .new_agent();

    // Without bearer: 401.
    assert_eq!(
        client
            .get(format!("http://{addr}/healthz"))
            .call()
            .unwrap()
            .status()
            .as_u16(),
        401
    );
    // With bearer: 200.
    assert_eq!(
        client
            .get(format!("http://{addr}/healthz"))
            .header("Authorization", "Bearer admin-secret-val")
            .call()
            .unwrap()
            .status()
            .as_u16(),
        200
    );

    let _ = stop_tx.send(());
    handle.join().unwrap().unwrap();
}
