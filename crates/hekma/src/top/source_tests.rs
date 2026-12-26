//! The data thread's pure parts, and the state read against a real
//! (empty) state directory.

use std::time::Duration;

use super::*;
use crate::top::fixtures;

#[test]
fn the_stream_asks_for_the_boards_kinds_and_the_selector() {
    assert_eq!(stream_path(None, false), "/v0/events");
    assert_eq!(
        stream_path(None, true),
        "/v0/events?kinds=transition%2Cbudget_breach%2Cusage_update%2Crun"
    );
    assert_eq!(
        stream_path(Some("env=prod"), true),
        "/v0/events?kinds=transition%2Cbudget_breach%2Cusage_update%2Crun&selector=env%3Dprod"
    );
    assert_eq!(stream_path(Some("a=b"), false), "/v0/events?selector=a%3Db");
}

#[test]
fn features_are_read_from_the_version_document() {
    assert_eq!(
        features_of(&serde_json::json!({"hekma_version": "0.12.0"})),
        None
    );
    assert_eq!(
        features_of(&serde_json::json!({"features": ["include-rate", 3, "events-kinds"]})),
        Some(vec!["include-rate".to_string(), "events-kinds".to_string()])
    );
}

#[test]
fn backoff_waits_longer_each_attempt_up_to_15_s() {
    let waits: Vec<u64> = (0..8).map(|n| backoff(n).as_secs()).collect();
    assert_eq!(waits, [1, 1, 2, 4, 8, 15, 15, 15]);
}

#[test]
fn clocks_read_utc_time_of_day() {
    assert_eq!(clock_of("2026-12-13T14:02:07Z"), "14:02:07Z");
    assert_eq!(clock_of("2026-12-13T14:02:07.123456Z"), "14:02:07Z");
    assert_eq!(clock_of("t"), "--:--:--Z");
    assert_eq!(clock_now().len(), 9);
}

#[test]
fn read_failures_sort_into_gone_unauthorized_and_refused() {
    assert_eq!(
        Pull::from(CallError::Unavailable("refused".into())),
        Pull::Gone("refused".into())
    );
    assert_eq!(
        Pull::from(CallError::Coded {
            code: "unauthorized".into(),
            message: "no".into()
        }),
        Pull::Unauthorized
    );
    assert_eq!(
        Pull::from(CallError::Coded {
            code: "invalid-selector".into(),
            message: "bad".into()
        }),
        Pull::Refused("bad".into())
    );
}

#[test]
fn listing_items_keep_their_rate_and_merge_once() {
    let item = |id: &str, rate: Option<serde_json::Value>| {
        let mut value = serde_json::to_value(fixtures::board_rows()[2].summary.clone()).unwrap();
        value["run_id"] = serde_json::json!(id);
        if let Some(rate) = rate {
            value["rate"] = rate;
        }
        value
    };
    let rate = serde_json::to_value(fixtures::rate(840_000)).unwrap();
    let document = serde_json::json!({
        "items": [item("run_a", Some(rate)), item("run_b", None)]
    });
    let rows = rows_of(&document).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].rate.as_ref().unwrap().tokens_per_sec_milli, 840_000);
    assert!(rows[1].rate.is_none());
    let mut kept = rows.clone();
    let mut seen: std::collections::HashSet<String> = kept
        .iter()
        .map(|row| row.summary.record.run_id.as_str().to_string())
        .collect();
    merge(&mut kept, &mut seen, rows);
    assert_eq!(kept.len(), 2);
    assert!(rows_of(&serde_json::json!({"items": [{"run_id": 1}]})).is_err());
}

#[test]
fn calls_list_problems_once() {
    let calls = fixtures::calls();
    let mut recent = calls.recent.clone();
    recent.extend(calls.problems.clone());
    let view = calls_view(calls.problems.clone(), recent);
    assert_eq!(view.problems.len(), 1);
    assert_eq!(view.recent.len(), 1);
    assert_eq!(view.recent[0].call_id, "call_1");
}

#[test]
fn an_empty_state_directory_reads_empty_and_unknown_runs_are_gone() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open_read_only(Some(dir.path().to_path_buf())).unwrap();
    let want = Want {
        pages: 1,
        ..Want::default()
    };
    let snapshot = state_snapshot(&engine, &want, 50).unwrap();
    assert!(snapshot.runs.is_empty() && snapshot.fleet.is_empty());
    assert_eq!(snapshot.rate, RateSupport::Available);
    // The read-only open never creates the database.
    assert!(!dir.path().join("state.db").exists());
    let detail = state_detail(&engine, dir.path(), "run_01NOTHERE", false);
    assert_eq!(detail.data, DetailData::Gone);
    let refused = state_snapshot(
        &engine,
        &Want {
            selector: Some("not a selector".into()),
            ..want
        },
        50,
    );
    assert!(refused.unwrap_err().starts_with("selector:"));
}

#[test]
fn the_feeder_reads_the_state_directory_and_stops_with_the_screen() {
    let dir = tempfile::tempdir().unwrap();
    let (out, feed) = std::sync::mpsc::channel();
    let (inbox_tx, inbox) = std::sync::mpsc::channel();
    let feeder = Feeder::new(
        dir.path().to_path_buf(),
        false,
        50,
        None,
        out,
        inbox,
        inbox_tx.clone(),
    );
    let thread = std::thread::spawn(move || feeder.run());
    let first = feed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(first, Feed::Source(SourceState::ReadOnly { problem: None }));
    let second = feed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(second, Feed::Snapshot(_)));
    drop(feed);
    drop(inbox_tx);
    thread.join().unwrap();
}

#[test]
fn the_live_stream_hands_on_its_items_then_says_it_ended() {
    let (tx, rx) = std::sync::mpsc::channel();
    let live = AtomicU64::new(7);
    let raw: &'static [u8] = b": keep-alive\n\ndata: {\"kind\":\"lagged\",\"skipped\":3}\n\n";
    forward(raw, 7, &live, tx);
    match rx.recv().unwrap() {
        Inbox::Stream {
            generation: 7,
            item: StreamItem::Lagged(3),
        } => {}
        other => panic!("{other:?}"),
    }
    match rx.recv().unwrap() {
        Inbox::Stream {
            generation: 7,
            item: StreamItem::Down(why),
        } => assert!(why.contains("closed"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_replaced_stream_stops_and_hands_nothing_on() {
    // A newer stream (or none) is live: the old thread drops its
    // connection instead of reading it for ever.
    let (tx, rx) = std::sync::mpsc::channel();
    let live = AtomicU64::new(8);
    let raw: &'static [u8] = b"data: {\"kind\":\"run\",\"run_id\":\"run_x\"}\n\n";
    forward(raw, 7, &live, tx);
    assert!(rx.try_recv().is_err());
}

/// A remote host that cannot be read says why in its own words: a refused
/// bearer names `--bearer-secret`, never a generic line in its place.
#[test]
fn a_remote_host_that_refuses_the_bearer_says_so() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let body = r#"{"error":{"code":"unauthorized","message":"no"}}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 401 X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let (out, feed) = std::sync::mpsc::channel();
    let (inbox_tx, inbox) = std::sync::mpsc::channel();
    let feeder = Feeder::new(
        dir.path().to_path_buf(),
        false,
        50,
        None,
        out,
        inbox,
        inbox_tx.clone(),
    )
    .remote(Some(std::sync::Arc::new(std::sync::Mutex::new(
        RemoteHost {
            url: format!("http://{addr}"),
            token: std::sync::Arc::new(hekma_engine::SecretString::new("t")),
            ca_certs: Vec::new(),
            bearer_secret_ref: None,
        },
    ))));
    std::thread::spawn(move || feeder.run());
    match feed.recv_timeout(Duration::from_secs(10)).unwrap() {
        Feed::Source(SourceState::Lost {
            reason, attempt, ..
        }) => {
            assert_eq!(attempt, 1);
            assert!(reason.contains("--bearer-secret"), "{reason}");
        }
        other => panic!("{other:?}"),
    }
    drop(inbox_tx);
}

#[test]
fn remote_host_connect_with_refresh_re_reads_rotated_secret_on_401() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().take(4) {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
            if req.contains("authorization: bearer rotated-token") {
                let body = r#"{"api":"hekma-control-api","version":"0.2.0","hekma_version":"0.13.0","features":[]}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            } else {
                let body = r#"{"error":{"code":"unauthorized","message":"rotated"}}"#;
                let _ = write!(
                    stream,
                    "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let secrets = dir.path().join("secrets.toml");
    std::fs::write(&secrets, "top_bearer = \"rotated-token\"\n").unwrap();
    let _ = hekma_engine::restrict_to_owner(&secrets);
    let mut remote = RemoteHost {
        url: format!("http://{addr}"),
        token: std::sync::Arc::new(hekma_engine::SecretString::new("stale-token")),
        ca_certs: Vec::new(),
        bearer_secret_ref: Some(("top_bearer".to_string(), secrets)),
    };
    let client = remote
        .connect_with_refresh()
        .expect("should re-read rotated bearer on 401 and connect");
    assert_eq!(client.hekma_version(), "0.13.0");

    // Exercise remote_failure across every CallError variant.
    assert_eq!(remote_failure(CallError::Refused("r".into())), "r");
    assert_eq!(remote_failure(CallError::Unavailable("u".into())), "u");
    assert_eq!(remote_failure(CallError::NotSent("n".into())), "n");
    assert!(
        remote_failure(CallError::Engine(hekma_engine::EngineError::NotFound {
            name: "x".into()
        }))
        .contains("x")
    );
    assert!(
        remote_failure(CallError::Registry(hekma_engine::RegistryError::NotFound {
            name: "y".into()
        }))
        .contains("y")
    );
    assert!(
        remote_failure(CallError::Config(hekma_engine::ConfigError::NotFound {
            name: "z".into()
        }))
        .contains("z")
    );
}
