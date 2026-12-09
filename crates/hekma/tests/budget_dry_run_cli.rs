//! `hekma budget set --dry-run` on a Run with no agent: only a Service Host
//! serves the metering proxy that decides whether such a Run breaches at
//! once, so the dry run asks a host that is ALREADY running for its plan
//! (never starting one) and lists what would fire. With no host it plans on
//! the read-only engine and says on stderr that a breach is not shown.
//!
//! Every OS: the Runs are seeded as rows (no agent process); every HTTP call
//! is the CLI's own, bounded.

mod helpers;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use hekma_conformance::test_support::ManifestFixture;
use helpers::{host_pid, kill_host, run_hekma_agent, seed_usage, stop_host, KtRun, TestContext};

/// A Run with no agent, over its ceiling once the dry run lowers it.
const RUN: &str = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T";
/// A second one, for the Selector.
const RUN_TWO: &str = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2V";
/// One whose write only starts the host (a raise that fires nothing).
const STARTER: &str = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2W";

/// The note a dry run prints when a no-agent Run is planned without a host.
const NO_HOST_NOTE: &str = "no Service Host is running: a Run with no agent is planned without \
     the metering proxy, so a breach it would fire is not shown";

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

/// A state root holding Runs with no agent, each with 300 tokens used and
/// the label `team=dry` (so a Selector matches them all).
fn seeded(runs: &[&str]) -> TestContext {
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let conn = rusqlite::Connection::open(state_dir.join("state.db")).unwrap();
    for run in runs {
        conn.execute(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at) \
             VALUES (?1, 'announced', 0, 'active', '', 0, 't', 't')",
            [run],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO run_labels (run_id, key, value, source) \
             VALUES (?1, 'team', 'dry', 'caller')",
            [run],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO usage_rollup_run (run_id, events, input_tokens, output_tokens, \
             cached_tokens, cached_unknown, cost_micros) VALUES (?1, 1, 300, 0, 0, 0, 0)",
            [run],
        )
        .unwrap();
    }
    state
}

/// Start the state root's host with a write that fires nothing, and return
/// its pid.
fn start_host(ctx: &TestContext, state_dir: &Path) -> u32 {
    let run = run_hekma_agent(
        &["budget", "set", STARTER, "--tokens-per-run", "1000000"],
        &ctx.project_dir,
        state_dir,
    );
    assert!(run.success, "{}", both(&run));
    host_pid(state_dir).unwrap_or_else(|| panic!("no host started: {}", both(&run)))
}

const LOWER: [&str; 6] = [
    "--tokens-per-run",
    "100",
    "--breach-action",
    "warn",
    "--dry-run",
    "--json",
];

fn lower_args(target: &str, human: bool) -> Vec<&str> {
    let mut args = vec!["budget", "set", target];
    args.extend(LOWER.iter().take(if human { 5 } else { 6 }));
    args
}

#[test]
fn with_a_host_running_the_dry_run_lists_what_a_run_with_no_agent_would_breach() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN, STARTER]);
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);
    let pid = start_host(&ctx, state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Cites int-p4x0zk#ac1: the human line lists the breach; stderr has no
    // note.
    let run = hekma(&lower_args(RUN, true));
    assert!(run.success, "{}", both(&run));
    assert!(
        run.stdout
            .contains("would breach: tokens per-run at 300 (ceiling 100, warn)"),
        "{}",
        both(&run)
    );
    assert!(!run.stderr.contains("metering proxy"), "{}", both(&run));

    // Cites int-p4x0zk#ac1: `--json` carries `fired`, in the same shape.
    let run = hekma(&lower_args(RUN, false));
    assert!(run.success, "{}", both(&run));
    let doc = json(&run);
    assert_eq!(doc["dry_run"], true, "{doc}");
    assert_eq!(doc["results"][0]["outcome"], "would-set", "{doc}");
    let fired = &doc["results"][0]["limits"]["fired"];
    assert_eq!(fired[0]["dimension"], "tokens", "{doc}");
    assert_eq!(fired[0]["observed"], 300, "{doc}");
    assert_eq!(fired[0]["limit"], 100, "{doc}");
    assert_eq!(fired[0]["action"], "warn", "{doc}");
    assert!(!run.stderr.contains("metering proxy"), "{}", both(&run));

    // Cites int-p4x0zk#ac1: nothing was written and the host is the same one.
    let run = hekma(&["budget", "show", RUN, "--json"]);
    assert_eq!(
        json(&run)["items"][0]["limits"],
        serde_json::json!({}),
        "{}",
        both(&run)
    );
    assert_eq!(host_pid(state_dir), Some(pid), "the same host still serves");
}

#[test]
fn with_no_host_the_dry_run_starts_none_and_says_a_breach_is_not_shown() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN]);
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Cites int-p4x0zk#ac2: human.
    let run = hekma(&lower_args(RUN, true));
    assert!(run.success, "{}", both(&run));
    assert!(run.stdout.contains("would be lowered"), "{}", both(&run));
    assert!(!run.stdout.contains("would breach"), "{}", both(&run));
    assert_eq!(
        run.stderr.matches(NO_HOST_NOTE).count(),
        1,
        "one note on stderr: {}",
        both(&run)
    );
    assert!(!run.stdout.contains(NO_HOST_NOTE), "{}", both(&run));

    // Cites int-p4x0zk#ac2: `--json` — the note is on stderr and stdout is
    // the same document, with an empty `fired`.
    let run = hekma(&lower_args(RUN, false));
    assert!(run.success, "{}", both(&run));
    let doc = json(&run);
    assert_eq!(doc["results"][0]["outcome"], "would-set", "{doc}");
    assert!(
        doc["results"][0]["limits"].get("fired").is_none(),
        "no breach is listed: {doc}"
    );
    assert_eq!(
        run.stderr.matches(NO_HOST_NOTE).count(),
        1,
        "{}",
        both(&run)
    );
    assert!(!run.stdout.contains("metering proxy"), "{}", both(&run));

    // Cites int-p4x0zk#ac2: no host started, nothing written.
    assert!(
        !state_dir.join("control.json").exists(),
        "the dry run starts no Service Host"
    );
    assert_eq!(host_pid(state_dir), None);
    let run = hekma(&["budget", "show", RUN, "--json"]);
    assert_eq!(json(&run)["items"][0]["limits"], serde_json::json!({}));
    assert!(!state_dir.join("control.json").exists(), "show starts none");
}

#[test]
fn a_selector_dry_run_asks_the_host_or_says_once_that_it_could_not() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN, RUN_TWO, STARTER]);
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let selector = |json: bool| {
        let mut args = vec!["budget", "set", "--selector", "team=dry"];
        args.extend(LOWER.iter().take(if json { 6 } else { 5 }));
        args
    };

    // Cites int-p4x0zk#ac3: no host — both Runs are planned, the note
    // prints once (not once per Run), and nothing starts.
    let run = hekma(&selector(true));
    assert!(run.success, "{}", both(&run));
    let doc = json(&run);
    assert_eq!(doc["matched"], 3, "{doc}");
    assert_eq!(
        run.stderr.matches(NO_HOST_NOTE).count(),
        1,
        "{}",
        both(&run)
    );
    assert!(!state_dir.join("control.json").exists());
    let run = hekma(&selector(false));
    assert_eq!(
        run.stderr.matches(NO_HOST_NOTE).count(),
        1,
        "{}",
        both(&run)
    );
    assert!(!run.stdout.contains("would breach"), "{}", both(&run));

    // Cites int-p4x0zk#ac3: with a host, every Run lists its breach and
    // there is no note.
    start_host(&ctx, state_dir);
    let run = hekma(&selector(true));
    assert!(run.success, "{}", both(&run));
    let doc = json(&run);
    let rows = doc["results"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{doc}");
    for row in rows {
        assert_eq!(row["limits"]["fired"][0]["observed"], 300, "{row}");
    }
    assert!(!run.stderr.contains("metering proxy"), "{}", both(&run));
    let run = hekma(&selector(false));
    assert_eq!(
        run.stdout.matches("would breach: tokens per-run").count(),
        3,
        "{}",
        both(&run)
    );
}

/// A stand-in for a Service Host: it answers the version probe like the
/// Control API and every `PATCH` with `answer` (status and body), counting
/// the `PATCH`es.
fn stand_in_host(patches: Arc<AtomicUsize>, answer: (u16, &'static str)) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let patches = Arc::clone(&patches);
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
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0u8; length];
                let _ = reader.read_exact(&mut body);
                let (status, body) = if request_line.starts_with("GET /v0/version") {
                    (200, r#"{"api":"hekma-control-api"}"#)
                } else {
                    patches.fetch_add(1, Ordering::SeqCst);
                    answer
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    addr
}

/// A stand-in host whose store has failed: every `PATCH` is a 500.
fn failing_host(patches: Arc<AtomicUsize>) -> std::net::SocketAddr {
    stand_in_host(
        patches,
        (
            500,
            r#"{"error":{"kind":"internal","message":"the store is on fire"}}"#,
        ),
    )
}

/// Point the state root's `control.json` at a stand-in host of this build.
fn discover(state_dir: &Path, addr: std::net::SocketAddr) {
    discover_version(state_dir, addr, env!("CARGO_PKG_VERSION"));
}

/// Point the state root's `control.json` at a stand-in host of `version`.
fn discover_version(state_dir: &Path, addr: std::net::SocketAddr, version: &str) {
    hekma_host::write_discovery(
        state_dir,
        &hekma_host::Discovery {
            schema_version: hekma_host::DISCOVERY_SCHEMA_VERSION,
            pid: 4242,
            addr,
            token: "ab".repeat(32),
            hekma_version: version.to_string(),
            autostarted: true,
            metering_proxy_url: None,
            metering_proxy_public_url: None,
        },
    )
    .unwrap();
}

#[test]
fn a_host_that_cannot_give_a_plan_is_asked_once_and_named_once() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN, RUN_TWO, STARTER]);
    let state_dir = state.project_dir.as_path();
    let patches = Arc::new(AtomicUsize::new(0));
    discover(state_dir, failing_host(Arc::clone(&patches)));
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Cites int-p4x0zk#ac5: one Run — the host answers the probe and fails
    // the plan: the dry run falls back, says why, and still succeeds.
    let run = hekma(&lower_args(RUN, false));
    assert!(run.success, "{}", both(&run));
    assert_eq!(patches.load(Ordering::SeqCst), 1, "the host was asked");
    for needle in [
        "the local Service Host (pid 4242) could not give a plan",
        "the store is on fire",
        "a Run with no agent is planned without the metering proxy",
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", both(&run));
    }
    let doc = json(&run);
    assert_eq!(doc["results"][0]["outcome"], "would-set", "{doc}");
    assert!(
        !run.stdout.contains("metering proxy"),
        "stdout stays the document: {}",
        run.stdout
    );

    // Cites int-p4x0zk#ac5: a Selector over three Runs asks the failing
    // host for the first only (not once per Run, each waiting its bound),
    // and says so once.
    patches.store(0, Ordering::SeqCst);
    let run = hekma(&[
        "budget",
        "set",
        "--selector",
        "team=dry",
        "--tokens-per-run",
        "100",
        "--dry-run",
    ]);
    assert!(run.success, "{}", both(&run));
    assert_eq!(
        run.stdout.matches("would be lowered").count(),
        3,
        "{}",
        both(&run)
    );
    assert_eq!(
        patches.load(Ordering::SeqCst),
        1,
        "asked once: {}",
        both(&run)
    );
    assert_eq!(
        run.stderr.matches("could not give a plan").count(),
        1,
        "one note: {}",
        both(&run)
    );
}

#[test]
fn a_host_without_the_route_falls_back_with_the_note() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN]);
    let state_dir = state.project_dir.as_path();
    let patches = Arc::new(AtomicUsize::new(0));
    // An older host answers the unknown route with a 404 envelope.
    discover(
        state_dir,
        stand_in_host(
            Arc::clone(&patches),
            (
                404,
                r#"{"error":{"kind":"not_found","message":"no such route: /v0/runs/run_01JZ6Q9G3S8V2X7K4M1N5P0R2T/limits"}}"#,
            ),
        ),
    );
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Cites int-p4x0zk#ac5.
    let run = hekma(&lower_args(RUN, true));
    assert!(run.success, "{}", both(&run));
    assert_eq!(patches.load(Ordering::SeqCst), 1);
    for needle in [
        "the local Service Host (pid 4242) could not give a plan (no such route: \
         /v0/runs/<run-id>/limits)",
        "a Run with no agent is planned without the metering proxy",
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", both(&run));
    }
    assert!(run.stdout.contains("would be lowered"), "{}", both(&run));
    assert!(
        !run.stderr.contains(RUN),
        "no Run id in the note: {}",
        both(&run)
    );
}

#[test]
fn a_running_hosts_refusal_is_the_dry_runs_answer() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN]);
    let state_dir = state.project_dir.as_path();
    let patches = Arc::new(AtomicUsize::new(0));
    // The Run is active here (the read-only plan would accept the change),
    // so only the host's refusal can produce this answer.
    discover(
        state_dir,
        stand_in_host(
            Arc::clone(&patches),
            (
                409,
                r#"{"error":{"kind":"run","code":"run-ended","message":"the host says the Run has ended"}}"#,
            ),
        ),
    );
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Cites int-p4x0zk#ac7: the host's refusal is the answer, with its exit
    // code, and no note says a breach is left out.
    let run = hekma(&lower_args(RUN, false));
    assert_eq!(run.code, Some(4), "{}", both(&run));
    assert_eq!(patches.load(Ordering::SeqCst), 1, "the host was asked");
    let doc = json(&run);
    assert_eq!(doc["results"][0]["outcome"], "refused", "{doc}");
    assert_eq!(doc["results"][0]["error"]["code"], "run-ended", "{doc}");
    assert!(
        doc["results"][0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("the host says the Run has ended"),
        "{doc}"
    );
    assert!(!run.stderr.contains("metering proxy"), "{}", both(&run));
}

#[test]
fn a_host_of_another_version_is_asked_and_noted_once() {
    let ctx = TestContext::new();
    let state = seeded(&[RUN, RUN_TWO]);
    let state_dir = state.project_dir.as_path();
    let patches = Arc::new(AtomicUsize::new(0));
    discover_version(
        state_dir,
        stand_in_host(Arc::clone(&patches), (404, r#"{"error":{"message":"x"}}"#)),
        "0.0.0-older",
    );
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Cites int-p4x0zk#ac8: asked like the confirmation question asks, with
    // the same one note naming both versions (here it then fails, so the
    // other note follows).
    let run = hekma(&[
        "budget",
        "set",
        "--selector",
        "team=dry",
        "--tokens-per-run",
        "100",
        "--dry-run",
    ]);
    assert!(run.success, "{}", both(&run));
    assert_eq!(patches.load(Ordering::SeqCst), 1, "the host was asked");
    assert_eq!(
        run.stderr
            .matches("is from hekma 0.0.0-older, this command is hekma")
            .count(),
        1,
        "{}",
        both(&run)
    );
}

/// Stops the agent the test opened, then the host, on drop.
struct AgentCleanup<'a> {
    ctx: &'a Path,
    state: &'a Path,
}

impl Drop for AgentCleanup<'_> {
    fn drop(&mut self) {
        let _ = run_hekma_agent(
            &["agent", "stop", "capped", "--timeout", "2"],
            self.ctx,
            self.state,
        );
        stop_host(self.state);
    }
}

#[test]
fn a_run_with_an_agent_is_planned_the_same_with_no_host_and_gets_no_note_unix() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        // A detached agent dies with the command's job on Windows.
        return;
    }
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let _cleanup = AgentCleanup {
        ctx: &ctx.project_dir,
        state: state_dir,
    };
    let manifest = ctx.project_dir.join("manifest");
    std::fs::create_dir_all(&manifest).unwrap();
    ManifestFixture::new("capped", &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("interaction")
        .write(&manifest);
    let run = hekma(&[
        "agent",
        "register",
        "capped",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&["agent", "start", "capped", "--detach"]);
    assert!(run.success, "{}", both(&run));
    seed_usage(state_dir, "capped", 300);

    // Cites int-p4x0zk#ac4: with the host running, the dry run lists the
    // breach and prints no note.
    let with_host = hekma(&lower_args("capped", true));
    assert!(with_host.success, "{}", both(&with_host));
    assert!(
        with_host
            .stdout
            .contains("would breach: tokens per-run at 300 (ceiling 100, warn)"),
        "{}",
        both(&with_host)
    );
    assert!(
        !with_host.stderr.contains("metering proxy"),
        "{}",
        both(&with_host)
    );

    // Cites int-p4x0zk#ac4: with no host (killed; the detached agent
    // survives) the same line, from the read-only plan, and still no note:
    // nothing is left out for a Run with an agent.
    kill_host(state_dir);
    let no_host = hekma(&lower_args("capped", true));
    assert!(no_host.success, "{}", both(&no_host));
    assert_eq!(no_host.stdout, with_host.stdout, "{}", both(&no_host));
    assert!(
        !no_host.stderr.contains("metering proxy"),
        "{}",
        both(&no_host)
    );
    assert!(
        !no_host.stderr.contains("Service Host"),
        "{}",
        both(&no_host)
    );
}
