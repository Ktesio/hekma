//! The action threads against a scripted loopback host: what each plan and
//! act sends, the re-check on `y`, the re-mint of an expired set token,
//! and that a host without dry runs is never sent a verb.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::*;
use crate::top::action::{RunRef, Target};

/// One request the fake host saw: method, path, body.
type Seen = Arc<Mutex<Vec<(String, String, Value)>>>;

type Script = dyn Fn(&str, &str, &Value) -> (u16, Value) + Send + Sync;

/// A loopback "host" answering `/v0/version` with `features` (and
/// `/v0/host`, which the client reads once), and every other request with
/// `script`. Runs until the test process exits.
fn fake(
    features: &[&str],
    script: impl Fn(&str, &str, &Value) -> (u16, Value) + Send + Sync + 'static,
) -> (Connector, Seen) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Seen = Arc::default();
    let script: Arc<Script> = Arc::new(script);
    let version = json!({
        "api": "hekma-control-api",
        "host_version": "0.13.0",
        "features": features,
    });
    {
        let seen = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let (seen, script, version) = (seen.clone(), script.clone(), version.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut request_line = String::new();
                    let _ = reader.read_line(&mut request_line);
                    let mut length = 0usize;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some(value) =
                            line.to_ascii_lowercase().strip_prefix("content-length:")
                        {
                            length = value.trim().parse().unwrap_or(0);
                        }
                    }
                    let mut body = vec![0u8; length];
                    let _ = reader.read_exact(&mut body);
                    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    let mut parts = request_line.split_whitespace();
                    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                    let (status, answer) = if path == "/v0/version" {
                        (200, version)
                    } else if path == "/v0/host" {
                        (200, json!({"hekma_version": "0.13.0"}))
                    } else {
                        seen.lock().unwrap().push((
                            method.to_string(),
                            path.to_string(),
                            body.clone(),
                        ));
                        script(method, path, &body)
                    };
                    let answer = answer.to_string();
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                        answer.len()
                    );
                });
            }
        });
    }
    let connector = Connector::Remote(RemoteHost {
        url: format!("http://{addr}"),
        token: Arc::new(hekma_engine::SecretString::new("t")),
        ca_certs: Vec::new(),
    });
    (connector, seen)
}

const RUN: &str = "run_01M9NG78Z7HVPA9WH9DNQFHXN9";

fn dry_run_answer(verb: &str, from: &str, to: &str) -> Value {
    json!({
        "run_id": RUN,
        "verb": verb,
        "would": verb,
        "acts_on": "process",
        "agent": "pay-triage",
        "from": from,
        "to": to,
        "reasons": [],
        "affected_runs": [RUN],
    })
}

fn action(verb: Verb, payload: Payload) -> Action {
    Action {
        id: 7,
        verb,
        target: Target::Runs(vec![RunRef {
            run_id: RUN.into(),
            name: "pay-triage".into(),
            agent: Some("pay-triage".into()),
        }]),
        payload,
    }
}

fn is_dry(body: &Value) -> bool {
    body["dry_run"].as_bool() == Some(true)
}

/// The acts (not dry runs) the host saw.
fn acts(seen: &Seen) -> Vec<(String, String, Value)> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|(_, _, body)| !is_dry(body))
        .cloned()
        .collect()
}

#[test]
fn a_plan_asks_the_run_for_its_dry_run() {
    let (connector, seen) = fake(&["run-dry-run"], |_, _, _| {
        (200, dry_run_answer("stop", "active", "ended"))
    });
    let stop = action(Verb::Stop, Payload::Stop { window_secs: 30 });
    let feed = run(
        &connector,
        ActionRequest::Plan {
            action: stop,
            start_host: false,
        },
    );
    let ActionFeed::Planned { id: 7, plan } = feed else {
        panic!("{feed:?}")
    };
    assert_eq!(plan.reach(), 1);
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].0, "POST");
    assert_eq!(seen[0].1, format!("/v0/runs/{RUN}/stop"));
    assert!(is_dry(&seen[0].2));
}

#[test]
fn a_host_without_dry_runs_is_never_sent_a_verb() {
    let (connector, seen) = fake(&[], |_, _, _| (200, json!({})));
    let feed = run(
        &connector,
        ActionRequest::Plan {
            action: action(Verb::Pause, Payload::Plain),
            start_host: false,
        },
    );
    match feed {
        ActionFeed::Failed { refused, .. } => {
            assert_eq!(refused.code, "no-dry-run");
            assert!(refused.message.contains("nothing was done"));
        }
        other => panic!("{other:?}"),
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn y_rechecks_and_comes_back_when_the_run_moved() {
    // The host now says the Run is paused: the plan shown (active) is stale.
    let (connector, seen) = fake(&["run-dry-run"], |_, _, _| {
        (200, dry_run_answer("stop", "held", "ended"))
    });
    let stop = action(Verb::Stop, Payload::Stop { window_secs: 30 });
    let shown = Plan::Runs(vec![RunPlan {
        run: RunRef {
            run_id: RUN.into(),
            name: "pay-triage".into(),
            agent: None,
        },
        plan: Ok(serde_json::from_value(dry_run_answer("stop", "active", "ended")).unwrap()),
    }]);
    let feed = run(
        &connector,
        ActionRequest::Act {
            action: stop,
            shown,
        },
    );
    assert!(
        matches!(feed, ActionFeed::Replanned { id: 7, .. }),
        "{feed:?}"
    );
    assert!(acts(&seen).is_empty(), "nothing was done");
}

#[test]
fn y_acts_when_the_plan_still_holds() {
    let (connector, seen) = fake(&["run-dry-run"], |_, _, body| {
        if is_dry(body) {
            (200, dry_run_answer("stop", "active", "ended"))
        } else {
            (200, json!({"name": "pay-triage", "state": "stopped"}))
        }
    });
    let stop = action(Verb::Stop, Payload::Stop { window_secs: 10 });
    let shown = Plan::Runs(vec![RunPlan {
        run: RunRef {
            run_id: RUN.into(),
            name: "pay-triage".into(),
            agent: None,
        },
        plan: Ok(serde_json::from_value(dry_run_answer("stop", "active", "ended")).unwrap()),
    }]);
    let feed = run(
        &connector,
        ActionRequest::Act {
            action: stop,
            shown,
        },
    );
    match feed {
        ActionFeed::Done { results, .. } => {
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].result.as_deref(), Ok("stopped"));
        }
        other => panic!("{other:?}"),
    }
    let acts = acts(&seen);
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0].1, format!("/v0/runs/{RUN}/stop"));
    assert_eq!(acts[0].2["window_secs"], 10);
}

#[test]
fn a_resume_reaching_one_run_acts_without_coming_back() {
    let (connector, seen) = fake(&["run-dry-run"], |_, _, body| {
        if is_dry(body) {
            (200, dry_run_answer("resume", "held", "active"))
        } else {
            (200, json!({}))
        }
    });
    let feed = run(
        &connector,
        ActionRequest::Plan {
            action: action(Verb::Resume, Payload::Plain),
            start_host: false,
        },
    );
    assert!(matches!(feed, ActionFeed::Done { .. }), "{feed:?}");
    assert_eq!(acts(&seen).len(), 1);
}

fn selector_action(verb: Verb) -> Action {
    Action {
        id: 9,
        verb,
        target: Target::Selector("team=pay".into()),
        payload: Payload::Plain,
    }
}

fn selection() -> Value {
    json!({"token": "set_fresh", "runs": []})
}

#[test]
fn an_expired_set_token_is_minted_again_before_anything_acts() {
    let (connector, seen) = fake(&[], |_, path, _| match path {
        "/v0/runs/select" => (200, selection()),
        _ => (200, json!({"results": []})),
    });
    let shown = Plan::Set {
        token: "set_old".into(),
        rows: Vec::new(),
        minted: Instant::now()
            .checked_sub(Duration::from_secs(590))
            .unwrap(),
    };
    let feed = run(
        &connector,
        ActionRequest::Act {
            action: selector_action(Verb::Pause),
            shown,
        },
    );
    match feed {
        ActionFeed::Replanned { plan, why, .. } => {
            assert!(why.contains("expire"), "{why}");
            assert!(matches!(plan, Plan::Set { ref token, .. } if token == "set_fresh"));
        }
        other => panic!("{other:?}"),
    }
    let paths: Vec<String> = seen.lock().unwrap().iter().map(|s| s.1.clone()).collect();
    assert_eq!(paths, ["/v0/runs/select"]);
}

#[test]
fn a_set_token_the_host_refuses_is_minted_again() {
    let (connector, _) = fake(&[], |_, path, _| match path {
        "/v0/runs/select" => (200, selection()),
        _ => (
            409,
            json!({"error": {"code": "set-token-used", "message": "used"}}),
        ),
    });
    let shown = Plan::Set {
        token: "set_used".into(),
        rows: Vec::new(),
        minted: Instant::now(),
    };
    let feed = run(
        &connector,
        ActionRequest::Act {
            action: selector_action(Verb::Pause),
            shown,
        },
    );
    match feed {
        ActionFeed::Replanned { why, .. } => assert!(why.contains("set-token-used"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn y_on_a_set_whose_runs_changed_comes_back_and_acts_on_nothing() {
    let (connector, seen) = fake(&[], |_, path, _| match path {
        "/v0/runs/select" => (200, selection()),
        _ => (200, json!({"results": []})),
    });
    // The table shown listed one active Run; the fresh mint lists none.
    let shown = Plan::Set {
        token: "set_shown".into(),
        rows: vec![crate::cli::fanout::PlanRow {
            run_id: RUN.into(),
            control: "supervised".into(),
            status: "active".into(),
            agent: "pay-triage".into(),
        }],
        minted: Instant::now(),
    };
    let feed = run(
        &connector,
        ActionRequest::Act {
            action: selector_action(Verb::Stop),
            shown,
        },
    );
    match feed {
        ActionFeed::Replanned { why, plan, .. } => {
            assert!(why.contains("Selector matches changed"), "{why}");
            assert!(matches!(plan, Plan::Set { ref token, .. } if token == "set_fresh"));
        }
        other => panic!("{other:?}"),
    }
    let paths: Vec<String> = seen.lock().unwrap().iter().map(|s| s.1.clone()).collect();
    assert_eq!(paths, ["/v0/runs/select"], "nothing acted");
}

#[test]
fn y_on_an_unchanged_set_acts_with_the_fresh_token() {
    let (connector, seen) = fake(&[], |_, path, _| match path {
        "/v0/runs/select" => (200, selection()),
        _ => (200, json!({"results": []})),
    });
    let shown = Plan::Set {
        token: "set_shown".into(),
        rows: Vec::new(),
        minted: Instant::now(),
    };
    let feed = run(
        &connector,
        ActionRequest::Act {
            action: selector_action(Verb::Pause),
            shown,
        },
    );
    assert!(matches!(feed, ActionFeed::Done { .. }), "{feed:?}");
    let acted = acts(&seen);
    let pause = acted
        .iter()
        .find(|(_, path, _)| path == "/v0/runs/pause")
        .expect("the set act");
    assert_eq!(pause.2["set_token"], "set_fresh");
}

#[test]
fn more_than_a_thousand_matches_is_refused_never_cut() {
    let (connector, _) = fake(&[], |_, _, _| {
        (
            400,
            json!({"error": {"code": "too-many-runs", "message": "1204 Runs match"}}),
        )
    });
    let feed = run(
        &connector,
        ActionRequest::Plan {
            action: selector_action(Verb::Stop),
            start_host: false,
        },
    );
    match feed {
        ActionFeed::Failed { refused, .. } => assert_eq!(refused.code, "too-many-runs"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_label_edit_comes_back_with_its_undo() {
    let (connector, seen) = fake(&[], |_, _, _| {
        (
            200,
            json!({
                "labels": [{"key": "env", "value": "prod", "source": "bound"}],
                "prior_labels": [{"key": "env", "value": "staging", "source": "bound"}],
                "changed": true,
            }),
        )
    });
    let (set, remove) = crate::top::action::parse_labels("env=prod").unwrap();
    let feed = run(
        &connector,
        ActionRequest::Plan {
            action: action(Verb::Labels, Payload::Labels { set, remove }),
            start_host: false,
        },
    );
    match feed {
        ActionFeed::Done { undo, .. } => assert_eq!(undo.as_deref(), Some("env=staging")),
        other => panic!("{other:?}"),
    }
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen[0].0, "PATCH");
    assert_eq!(seen[0].1, format!("/v0/runs/{RUN}/labels"));
    assert_eq!(seen[0].2["set"]["env"], "prod");
}

#[test]
fn the_find_box_asks_the_host_to_resolve_an_id_end() {
    let (connector, seen) = fake(&["runs-resolve"], |_, _, _| {
        (
            200,
            json!({"suffix": "HFXN9", "matches": [RUN], "unique": true, "truncated": false}),
        )
    });
    let feed = run(
        &connector,
        ActionRequest::Resolve {
            suffix: "7HVPA9".into(),
        },
    );
    match feed {
        ActionFeed::Resolved { found, .. } => assert_eq!(found, Ok((vec![RUN.to_string()], false))),
        other => panic!("{other:?}"),
    }
    assert_eq!(seen.lock().unwrap()[0].1, "/v0/runs/resolve?suffix=7HVPA9");
}

#[test]
fn no_host_is_started_unless_the_screen_was_answered_yes() {
    let root = tempfile::tempdir().unwrap();
    let feed = run(
        &Connector::Local(root.path().to_path_buf()),
        ActionRequest::Plan {
            action: action(Verb::Pause, Payload::Plain),
            start_host: false,
        },
    );
    match feed {
        ActionFeed::Failed { refused, .. } => assert_eq!(refused.code, "no-host"),
        other => panic!("{other:?}"),
    }
    assert!(!root.path().join("control.json").exists());
}
