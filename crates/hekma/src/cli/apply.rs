//! `hekma apply -f <hekma.toml> [--dry-run] [--json]` (Phase 4B / PR 4.4).
//!
//! Validates a declarative `hekma.toml` fleet config locally and reconciles it
//! idempotently against the running Service Host (`POST /v0/apply`), keeping
//! AD-20's single-writer discipline intact.

use std::path::PathBuf;

use crate::cli::host_client::{CallError, HostClient};
use crate::error::ServeOptionsInvalid;

pub fn run(
    file: PathBuf,
    dry_run: bool,
    json: bool,
    state_dir: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Validate TOML locally before contacting or auto-starting a host.
    let raw = std::fs::read_to_string(&file).map_err(|err| ServeOptionsInvalid {
        message: format!("could not read {}: {err}", file.display()),
        ..Default::default()
    })?;
    hekma_host::declarative::DeclarativeConfig::parse_toml(&raw).map_err(|message| {
        ServeOptionsInvalid {
            message,
            ..Default::default()
        }
    })?;

    let root = hekma_engine::paths::EnginePaths::new(state_dir.map(PathBuf::from))
        .map_err(|err| ServeOptionsInvalid {
            message: err.to_string(),
            ..Default::default()
        })?
        .state_base()
        .to_path_buf();
    let host = HostClient::connect(&root).map_err(call_err)?;
    let body = serde_json::json!({
        "toml": raw,
        "dry_run": dry_run,
    });
    let resp = host
        .call("POST", "/v0/apply", Some(&body))
        .map_err(call_err)?
        .unwrap_or_else(|| serde_json::json!({ "dry_run": dry_run, "actions": [] }));

    if json {
        println!("{}", serde_json::to_string_pretty(&resp)?);
        return Ok(());
    }

    let actions = resp["actions"].as_array().cloned().unwrap_or_default();
    if actions.is_empty() {
        println!(
            "{}",
            if dry_run {
                "no declarative changes planned"
            } else {
                "no declarative resources to apply"
            }
        );
        return Ok(());
    }
    let verb = if dry_run { "plan" } else { "apply" };
    for action in &actions {
        let res = action["resource"].as_str().unwrap_or("?");
        let name = action["name"].as_str().unwrap_or("?");
        let kind = action["action"].as_str().unwrap_or("?");
        if let Some(detail) = action["detail"].as_str() {
            println!("[{verb}] {res} {name}: {kind} ({detail})");
        } else {
            println!("[{verb}] {res} {name}: {kind}");
        }
    }
    Ok(())
}

fn call_err(err: CallError) -> Box<dyn std::error::Error> {
    match err {
        CallError::Coded { message, .. }
        | CallError::Refused(message)
        | CallError::Unavailable(message)
        | CallError::NotSent(message) => Box::new(ServeOptionsInvalid {
            message,
            ..Default::default()
        }),
        CallError::Engine(e) => Box::new(e),
        CallError::EngineParked(p) => Box::new(p.0),
        CallError::Registry(e) => Box::new(e),
        CallError::Config(e) => Box::new(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_rejects_missing_or_invalid_toml_before_touching_host() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.toml");
        assert!(run(missing, true, false, Some(dir.path().display().to_string())).is_err());

        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "unknown_section = true\n").unwrap();
        assert!(run(bad, true, false, Some(dir.path().display().to_string())).is_err());

        // Mock Service Host returning empty, populated (with/without detail), and JSON reports.
        use std::io::{Read, Write};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let call_num = Arc::new(AtomicUsize::new(0));
        let call_num_srv = Arc::clone(&call_num);
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let srv = std::thread::spawn(move || {
            let _ = listener.set_nonblocking(true);
            while stop_rx.try_recv().is_err() {
                if let Ok((mut stream, _)) = listener.accept() {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                    let mut raw = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let mut header_end = None;
                    let mut content_len = 0usize;
                    while let Ok(n) = stream.read(&mut chunk) {
                        if n == 0 {
                            break;
                        }
                        raw.extend_from_slice(&chunk[..n]);
                        if header_end.is_none() {
                            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                                header_end = Some(pos + 4);
                                let hdrs = String::from_utf8_lossy(&raw[..pos]);
                                for line in hdrs.lines() {
                                    if let Some((k, v)) = line.split_once(':') {
                                        if k.eq_ignore_ascii_case("content-length") {
                                            content_len = v.trim().parse().unwrap_or(0);
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(end) = header_end {
                            if raw.len() >= end + content_len {
                                break;
                            }
                        }
                    }
                    let req = String::from_utf8_lossy(&raw);
                    let first = req.lines().next().unwrap_or("");
                    let body = if first.starts_with("GET /v0/version ") {
                        r#"{"api":"hekma-control-api","version":"0.2.0","hekma_version":"0.13.0","features":[]}"#.to_string()
                    } else {
                        match call_num_srv.fetch_add(1, Ordering::Relaxed) {
                            0 => r#"{"dry_run":true,"actions":[]}"#.to_string(),
                            1 => r#"{"dry_run":false,"actions":[]}"#.to_string(),
                            2 => r#"{"dry_run":true,"actions":[{"resource":"policy","name":"default","action":"update","detail":"daily=$25"},{"resource":"agent","name":"bot","action":"register"}]}"#.to_string(),
                            _ => r#"{"dry_run":false,"actions":[{"resource":"agent","name":"bot","action":"start"}]}"#.to_string(),
                        }
                    };
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.flush();
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });
        std::fs::write(
            dir.path().join("control.json"),
            serde_json::json!({
                "schema_version": 1,
                "pid": std::process::id(),
                "addr": addr.to_string(),
                "token": "tok",
                "hekma_version": env!("CARGO_PKG_VERSION"),
                "autostarted": false
            })
            .to_string(),
        )
        .unwrap();
        let valid = dir.path().join("hekma.toml");
        std::fs::write(&valid, "[policies.default]\nbreach_action = \"warn\"\n").unwrap();
        let sd = Some(dir.path().display().to_string());
        run(valid.clone(), true, false, sd.clone()).unwrap();
        run(valid.clone(), false, false, sd.clone()).unwrap();
        run(valid.clone(), true, false, sd.clone()).unwrap();
        run(valid, false, true, sd).unwrap();

        // Exercise call_err variants.
        let _ = call_err(CallError::Refused("r".into()));
        let _ = call_err(CallError::Engine(hekma_engine::EngineError::NotFound {
            name: "a".into(),
        }));
        let _ = call_err(CallError::Registry(hekma_engine::RegistryError::NotFound {
            name: "b".into(),
        }));
        let _ = call_err(CallError::Config(hekma_engine::ConfigError::NotFound {
            name: "c".into(),
        }));
        let _ = stop_tx.send(());
        let _ = srv.join();
    }
}
