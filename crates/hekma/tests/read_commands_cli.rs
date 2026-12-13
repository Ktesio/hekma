//! Integration tests for the terminal plan's read commands (C3): `hekma
//! status`, `events`, `why`, `doctor`, `calls summary`, `agent usage
//! --since` and short Run ids. No read starts a Service Host; `events` is
//! driven against a real auto-started host.
//!
//! Every OS: no agent process; Runs are seeded straight into `state.db`.

mod helpers;

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use helpers::{host_pid, run_hekma_agent, stop_host, KtRun, TestContext};

/// Stops the state root's auto-started host on drop.
struct HostGuard<'a>(&'a Path);

impl Drop for HostGuard<'_> {
    fn drop(&mut self) {
        stop_host(self.0);
    }
}

fn both(run: &KtRun) -> String {
    format!("{}\n{}", run.stdout, run.stderr)
}

fn json(run: &KtRun) -> serde_json::Value {
    serde_json::from_str(&run.stdout).unwrap_or_else(|err| panic!("{err}: {}", both(run)))
}

/// A state directory with a database and three announced Runs: one whose id
/// ends in a unique suffix, two that share the end `AAAAAA`.
fn seeded_state(state_dir: &Path) {
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let conn = rusqlite::Connection::open(state_dir.join("state.db")).unwrap();
    conn.execute_batch(
        "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
         process_owner, created_at, updated_at) VALUES \
         ('run_01JZ6Q9G3S8V2X7K4M1N5P0R2T', 'announced', 0, 'active', '', 0, 't', 't'), \
         ('run_01JZ6Q9G3S8V2X7K4M1BAAAAAA', 'announced', 0, 'active', '', 0, 't', 't'), \
         ('run_01JZ6Q9G3S8V2X7K4M1CAAAAAA', 'announced', 0, 'active', '', 0, 't', 't');",
    )
    .unwrap();
}

// Cites int-yca1ct#ac1
// Cites int-yca1ct#ac2
#[test]
fn status_reads_the_state_without_starting_a_host() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    seeded_state(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&["status"]);
    assert!(run.success, "{}", both(&run));
    for row in ["HOST", "PROXY", "FLEET", "RUNS", "UPDATE"] {
        assert!(run.stdout.contains(row), "{row}: {}", run.stdout);
    }
    assert!(run.stdout.contains("not running"), "{}", run.stdout);
    assert!(
        run.stdout.contains("0 need you · 3 healthy open"),
        "{}",
        run.stdout
    );
    // The helpers set KTESIO_NO_UPDATE_CHECK=1.
    assert!(
        run.stdout
            .contains("not checked (KTESIO_NO_UPDATE_CHECK is set)"),
        "{}",
        run.stdout
    );
    assert!(host_pid(state_dir).is_none(), "status started a host");

    let doc = json(&hekma(&["status", "--json"]));
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["host"]["running"], false);
    assert_eq!(doc["state"]["schema"], "current");
    assert_eq!(doc["fleet"]["agents"], 0);
    assert_eq!(doc["runs"]["healthy_open"], 3);
    assert_eq!(doc["update"]["state"], "disabled");
    assert_eq!(doc["update"]["disabled_by"], "KTESIO_NO_UPDATE_CHECK");
    assert!(
        host_pid(state_dir).is_none(),
        "status --json started a host"
    );
}

// Cites int-yca1ct#ac6
#[test]
fn doctor_checks_without_starting_a_host_and_fails_on_a_readable_secrets_file() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    seeded_state(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&["doctor"]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    assert!(run.stdout.contains("state-dir"), "{}", run.stdout);
    assert!(
        run.stdout
            .contains("host-only: no host is running, and doctor never starts one"),
        "{}",
        run.stdout
    );
    let doc = json(&hekma(&["doctor", "--json"]));
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["ok"], true);
    let ids: Vec<&str> = doc["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["id"].as_str().unwrap())
        .collect();
    for id in [
        "state-dir",
        "secrets-file",
        "control-file",
        "host-build",
        "schema",
        "rate",
        "handoff",
        "tls",
        "terminal-colour",
        "terminal-utf8",
        "terminal-width",
    ] {
        assert!(ids.contains(&id), "{id} missing from {ids:?}");
    }
    assert!(host_pid(state_dir).is_none(), "doctor started a host");

    // A stale control.json is a warning, not a failure.
    std::fs::write(
        hekma_host::control_file(state_dir),
        serde_json::json!({
            "schema_version": hekma_host::DISCOVERY_SCHEMA_VERSION,
            "pid": 999_999,
            "addr": "127.0.0.1:9",
            "token": "0".repeat(64),
            "hekma_version": "0.0.1",
            "autostarted": true,
        })
        .to_string(),
    )
    .unwrap();
    let doc = json(&hekma(&["doctor", "--json"]));
    let control = doc["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["id"] == "control-file")
        .unwrap()
        .clone();
    assert_eq!(control["status"], "warn", "{control}");
    let status = json(&hekma(&["status", "--json"]));
    assert_eq!(status["host"]["stale_control_file"], true);
    assert_eq!(status["host"]["pid"], 999_999);
    std::fs::remove_file(hekma_host::control_file(state_dir)).unwrap();

    if !hekma_engine::owner_only_file_check_applies() {
        return;
    }
    let secrets = state_dir.join("secrets.toml");
    std::fs::write(&secrets, "A = \"b\"\n").unwrap();
    assert!(Command::new("chmod")
        .arg("644")
        .arg(&secrets)
        .status()
        .unwrap()
        .success());
    let run = hekma(&["doctor"]);
    assert_eq!(run.code, Some(1), "{}", both(&run));
    assert!(run.stdout.contains("fix: chmod 600"), "{}", run.stdout);
    assert!(run.stderr.contains("1 check failed"), "{}", run.stderr);
    let run = hekma(&["doctor", "--json"]);
    assert_eq!(run.code, Some(1), "{}", both(&run));
    assert_eq!(json(&run)["ok"], false);
}

// Cites int-yca1ct#ac9
// Cites int-yca1ct#ac5
#[test]
fn a_run_id_suffix_resolves_when_unique_and_is_refused_listing_candidates_when_not() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    seeded_state(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let shown = json(&hekma(&["run", "show", "5p0r2t", "--json"]));
    assert_eq!(
        shown["run"]["run_id"], "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
        "{shown}"
    );
    // A copied `…` cell works as typed.
    let run = hekma(&["run", "show", "…M1N5P0R2T"]);
    assert!(run.success, "{}", both(&run));

    let run = hekma(&["run", "show", "aaaaaa"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    assert!(
        run.stderr.contains("is the end of 2 Run ids"),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains("run_01JZ6Q9G3S8V2X7K4M1BAAAAAA"),
        "{}",
        run.stderr
    );
    assert!(
        run.stderr.contains("run_01JZ6Q9G3S8V2X7K4M1CAAAAAA"),
        "{}",
        run.stderr
    );

    let run = hekma(&["run", "show", "zzzzzz"]);
    assert_eq!(run.code, Some(3), "{}", both(&run));
    assert!(
        run.stderr.contains("no Run id ends in `zzzzzz`"),
        "{}",
        run.stderr
    );

    // why narrates the engine's explanation of the resolved Run.
    let why = json(&hekma(&["why", "5P0R2T", "--json"]));
    assert_eq!(why["schema_version"], 1);
    assert_eq!(why["subject"], "run");
    assert_eq!(why["run_id"], "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T");
    assert_eq!(why["state"], "active");
    let run = hekma(&["why", "5P0R2T"]);
    assert!(run.success, "{}", both(&run));
    assert!(
        run.stdout
            .starts_with("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T is active"),
        "{}",
        run.stdout
    );
    let run = hekma(&["why", "nobody"]);
    assert_eq!(run.code, Some(3), "{}", both(&run));
    let run = hekma(&["why", "ZZZZZZ"]);
    assert_eq!(run.code, Some(3), "{}", both(&run));
    assert!(
        run.stderr
            .contains("no agent is named `ZZZZZZ` and no Run id ends in it"),
        "{}",
        run.stderr
    );
    let run = hekma(&["why", "aaaaaa"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));

    // The calls filters and summary take a suffix too.
    let run = hekma(&["calls", "list", "--run", "5p0r2t", "--json"]);
    assert!(run.success, "{}", both(&run));
    assert_eq!(
        json(&run)["filters"]["run"],
        "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T"
    );
    assert!(host_pid(state_dir).is_none(), "a read started a host");
}

// Cites int-yca1ct#ac7
// Cites int-yca1ct#ac8
#[test]
fn calls_summary_and_usage_since_read_the_engine() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    seeded_state(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&["calls", "summary"]);
    assert!(run.success, "{}", both(&run));
    assert!(run.stderr.contains("no calls match"), "{}", run.stderr);
    let doc = json(&hekma(&[
        "calls", "summary", "--by", "day", "--run", "5p0r2t", "--json",
    ]));
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["by"], "day");
    assert_eq!(doc["groups"], serde_json::json!([]));
    assert_eq!(doc["totals"]["calls"], 0);
    let run = hekma(&["calls", "summary", "--by", "week"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    let run = hekma(&["calls", "summary", "--from", "yesterday"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));

    let run = hekma(&["agent", "usage", "ghost", "--since", "24h"]);
    assert_eq!(run.code, Some(3), "{}", both(&run));
    let run = hekma(&["agent", "usage", "ghost", "--since", "soon"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    let run = hekma(&["agent", "usage", "--since", "24h"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    assert!(host_pid(state_dir).is_none(), "a read started a host");
}

/// Spawn `hekma events <args>` and hand its stdout lines over a channel.
fn spawn_events(
    args: &[&str],
    ctx: &Path,
    state_dir: &Path,
) -> (std::process::Child, mpsc::Receiver<String>) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hekma"))
        .arg("events")
        .args(args)
        .current_dir(ctx)
        .env("KTESIO_NO_UPDATE_CHECK", "1")
        .env("KTESIO_STATE_DIR", state_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    (child, rx)
}

/// The next NDJSON record of `kind`, within 30 s.
fn next_of_kind(rx: &mpsc::Receiver<String>, kind: &str) -> serde_json::Value {
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let line = rx
            .recv_timeout(left)
            .unwrap_or_else(|err| panic!("no {kind} record: {err}"));
        let record: serde_json::Value =
            serde_json::from_str(&line).unwrap_or_else(|err| panic!("{err}: {line}"));
        assert_eq!(record["schema_version"], 1, "{record}");
        if record["event"]["kind"] == kind {
            return record;
        }
    }
}

/// Wait for a child to exit, within 60 s; its exit code.
fn wait_exit(child: &mut std::process::Child) -> Option<i32> {
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code();
        }
        assert!(
            std::time::Instant::now() < deadline,
            "hekma events did not exit after the host stopped"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Wait until the host counts `open` event streams (its `GET /v0/host`).
fn wait_streams(state_dir: &Path, ctx: &Path, open: u64) {
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let doc = json(&run_hekma_agent(&["status", "--json"], ctx, state_dir));
        if doc["host"]["event_streams"]["open"].as_u64() == Some(open) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the host never counted {open} open streams: {doc}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

// Cites int-yca1ct#ac4
#[test]
fn events_tails_a_real_host_resumes_after_a_seq_and_exits_zero_when_it_stops() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // No host: refused, and none is started.
    let run = hekma(&["events"]);
    assert_eq!(run.code, Some(1), "{}", both(&run));
    assert!(run.stderr.contains("never starts one"), "{}", run.stderr);
    assert!(host_pid(state_dir).is_none(), "events started a host");
    let run = hekma(&["events", "--kinds", "nope"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    let run = hekma(&["events", "--selector", "no-equals"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));

    // A write auto-starts the host.
    let _host = HostGuard(state_dir);
    let run = hekma(&["proxy", "set", "identity-headers", "off"]);
    assert!(run.success, "{}", both(&run));
    let status = json(&hekma(&["status", "--json"]));
    assert_eq!(status["host"]["running"], true, "{status}");
    assert_eq!(status["host"]["autostarted"], true, "{status}");

    let (mut all, all_rx) = spawn_events(&["--json"], &ctx.project_dir, state_dir);
    let (mut runs_only, runs_rx) =
        spawn_events(&["--json", "--kinds", "run"], &ctx.project_dir, state_dir);
    wait_streams(state_dir, &ctx.project_dir, 2);
    let run = hekma(&["proxy", "set", "identity-headers", "on"]);
    assert!(run.success, "{}", both(&run));
    let record = next_of_kind(&all_rx, "proxy_setting");
    assert_eq!(record["event"]["value"], "on", "{record}");
    let seq = record["seq"].as_u64().expect("an event carries its seq");

    // --since replays what came after a seq.
    let since = (seq - 1).to_string();
    let (mut replay, replay_rx) =
        spawn_events(&["--json", "--since", &since], &ctx.project_dir, state_dir);
    let replayed = next_of_kind(&replay_rx, "proxy_setting");
    assert_eq!(replayed["seq"], seq, "{replayed}");

    // A seq past the outbox's tail is a usage error.
    let run = hekma(&["events", "--since", "999999999"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    assert!(
        run.stderr.contains("no event has that position yet"),
        "{}",
        run.stderr
    );

    // The host stops: every stream ends and the command exits 0. The
    // --kinds run stream printed no proxy_setting record.
    stop_host(state_dir);
    assert_eq!(wait_exit(&mut all), Some(0));
    assert_eq!(wait_exit(&mut replay), Some(0));
    assert_eq!(wait_exit(&mut runs_only), Some(0));
    for line in runs_rx.try_iter() {
        let record: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(record["event"]["kind"], "run", "{record}");
    }
}
