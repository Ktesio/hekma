//! Integration tests for `hekma hold|release|reroute|reject` (story 23-4)
//! against a live auto-started Service Host: one bare call through the
//! shared Metering Proxy creates the binding's wire Run, and each verb acts
//! on its model calls — by run id, through a Selector, dry-run and `--json`
//! — and `hekma agent pause|resume` on that Run answers the qualified note.
//!
//! And `hekma release` on a paused agent's own Run says its calls stay
//! parked.
//!
//! Every OS: the first test starts no agent process, the second the
//! conformance `fake_agent`; every HTTP call is bounded.

mod helpers;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use helpers::{run_hekma_agent, run_hekma_agent_with_env, stop_host, KtRun, TestContext};

/// Stops the state root's auto-started host on drop.
struct HostGuard<'a>(&'a Path);

impl Drop for HostGuard<'_> {
    fn drop(&mut self) {
        stop_host(self.0);
    }
}

/// One bare model call through the proxy at `base` (`http://host:port/prefix`).
/// The upstream is unreachable; the call's Run exists all the same.
fn call_through(base: &str) {
    let _ = call_with_key(base, None);
}

/// One model call through the proxy at `base`, presenting `key` as the Run
/// Key when given; the raw answer (empty when the connection just ends).
fn call_with_key(base: &str, key: Option<&str>) -> String {
    let rest = base.strip_prefix("http://").expect("an http base");
    let (authority, prefix) = rest.split_once('/').expect("a prefix");
    let mut stream = TcpStream::connect(authority).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let body = r#"{"model":"m","messages":[]}"#;
    let key = key
        .map(|key| format!("x-hekma-run-key: {key}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "POST /{prefix}/chat HTTP/1.1\r\nHost: {authority}\r\nContent-Type: application/json\r\n\
         {key}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

fn both(run: &KtRun) -> String {
    format!("{}\n{}", run.stdout, run.stderr)
}

fn json(run: &KtRun) -> serde_json::Value {
    serde_json::from_str(&run.stdout).unwrap_or_else(|err| panic!("{err}: {}", both(run)))
}

#[test]
fn the_hold_family_acts_on_a_wire_runs_calls_by_id_and_through_a_selector() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&[
        "binding",
        "create",
        "openai",
        "--prefix",
        "/openai",
        "--upstream",
        "http://127.0.0.1:9/v1",
        "--label",
        "team=core",
    ]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&[
        "binding",
        "route",
        "add",
        "openai",
        "backup",
        "--upstream",
        "http://127.0.0.1:9/v2",
    ]);
    assert!(run.success, "{}", both(&run));
    let shown = json(&hekma(&["binding", "show", "openai", "--json"]));
    call_through(shown["client_base_url"].as_str().expect("a recorded port"));
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    let run_id = listing["items"][0]["run_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string();
    let id = run_id.as_str();

    // By id: hold, again (unchanged), dry run, --json.
    let run = hekma(&["hold", id]);
    assert!(run.success, "{}", both(&run));
    let out = both(&run);
    assert!(out.contains(&format!("Run {id} held")), "{out}");
    assert!(out.contains("dispositions: hold"), "{out}");
    assert!(out.contains("calls already sent complete"), "{out}");
    let run = hekma(&["hold", id]);
    assert!(run.success, "{}", both(&run));
    assert!(both(&run).contains("already held"), "{}", both(&run));
    let run = hekma(&["hold", id, "--dry-run"]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(&format!("Run {id} would hold")),
        "{}",
        both(&run)
    );
    let document = json(&hekma(&["reroute", id, "--via", "openai/backup", "--json"]));
    let row = &document["results"][0];
    assert_eq!(row["outcome"], "rerouted", "{document}");
    assert_eq!(
        row["reasons"],
        serde_json::json!(["hold", "reroute openai/backup"]),
        "{document}"
    );
    let run = hekma(&["reroute", id, "--off"]);
    assert!(run.success, "{}", both(&run));
    assert!(both(&run).contains("dispositions: hold"), "{}", both(&run));
    let document = json(&hekma(&["release", id, "--json"]));
    assert_eq!(document["results"][0]["outcome"], "released", "{document}");
    assert_eq!(document["results"][0]["reasons"], serde_json::json!([]));
    let run = hekma(&["release", id]);
    assert!(run.success, "{}", both(&run));
    assert!(both(&run).contains("dispositions: none"), "{}", both(&run));

    // Through a Selector: dry run, act, and the set form per verb.
    let run = hekma(&["hold", "--selector", "team=core", "--dry-run"]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(&format!("Run {id} would hold")),
        "{}",
        both(&run)
    );
    // Each set row reads as one Run's answer does, in the past tense.
    // Cites int-gkew53#ac1
    // Cites int-gkew53#ac2
    for (args, says) in [
        (
            vec!["reject", "--selector", "team=core", "--yes"],
            "rejected",
        ),
        (
            vec![
                "reroute",
                "--selector",
                "team=core",
                "--via",
                "openai/backup",
                "--yes",
            ],
            "rerouted",
        ),
        (vec!["hold", "--selector", "team=core", "--yes"], "held"),
        (
            vec!["hold", "--selector", "team=core", "--yes"],
            "unchanged",
        ),
    ] {
        let run = hekma(&args);
        assert!(run.success, "{args:?}: {}", both(&run));
        assert!(
            both(&run).contains(&format!("Run {id} {says}")),
            "{args:?}: {}",
            both(&run)
        );
    }
    let released = json(&hekma(&[
        "release",
        "--selector",
        "team=core",
        "--yes",
        "--json",
    ]));
    assert_eq!(released["results"][0]["run_id"], id, "{released}");
    assert_eq!(released["results"][0]["outcome"], "released", "{released}");
    let run = hekma(&["release", id]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&["reject", id]);
    assert!(run.success, "{}", both(&run));
    assert!(both(&run).contains("rejected"), "{}", both(&run));
    let shown = json(&hekma(&["run", "show", id, "--json"]));
    assert_eq!(
        shown["run"]["dispositions"],
        serde_json::json!(["reject", "reroute openai/backup"]),
        "{shown}"
    );

    // The lifecycle verbs on a wire Run act on its calls, qualified.
    let run = hekma(&["agent", "pause", id]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains("its model calls at the metering proxy"),
        "{}",
        both(&run)
    );
    let document = json(&hekma(&["agent", "resume", id, "--json"]));
    assert_eq!(document["results"][0]["acts_on"], "calls", "{document}");

    // Stop rejects its calls and ends the Run; an ended Run is then
    // refused, dry run and act alike.
    let run = hekma(&["agent", "stop", id]);
    assert!(run.success, "{}", both(&run));
    assert!(both(&run).contains("rejects"), "{}", both(&run));
    let run = hekma(&["hold", id, "--dry-run"]);
    assert!(!run.success, "{}", both(&run));
    assert!(both(&run).contains("has ended"), "{}", both(&run));
    let run = hekma(&["hold", id]);
    assert!(!run.success, "{}", both(&run));
    // The end cause names the verb the Operator used.
    // Cites int-tmzkm9#ac1
    // Cites int-tmzkm9#ac2
    // Cites int-tmzkm9#ac4
    let shown = json(&hekma(&["run", "show", id, "--json"]));
    assert_eq!(shown["run"]["end_cause"], "stopped", "{shown}");

    // The binding's next call opens a new Run: drain that one through the
    // Selector, and close the one after it, which stays a close.
    let base = json(&hekma(&["binding", "show", "openai", "--json"]));
    let base = base["client_base_url"].as_str().expect("a recorded port");
    // The one open Run carrying the binding's label.
    let open_run = || {
        call_through(base);
        let listing = json(&hekma(&[
            "ps",
            "--all",
            "--selector",
            "team=core",
            "--json",
        ]));
        let items = listing["items"].as_array().expect("items");
        let open: Vec<_> = items
            .iter()
            .filter(|item| item["status"] != "ended")
            .collect();
        assert_eq!(open.len(), 1, "{listing}");
        open[0]["run_id"].as_str().expect("an id").to_string()
    };
    let drained = open_run();
    let run = hekma(&["agent", "drain", "--selector", "team=core", "--yes"]);
    assert!(run.success, "{}", both(&run));
    let shown = json(&hekma(&["run", "show", &drained, "--json"]));
    assert_eq!(shown["run"]["end_cause"], "drained", "{shown}");
    let closed = open_run();
    let run = hekma(&["run", "close", &closed]);
    assert!(run.success, "{}", both(&run));
    let shown = json(&hekma(&["run", "show", &closed, "--json"]));
    assert_eq!(shown["run"]["end_cause"], "closed", "{shown}");
}

// Cites int-n2jn9c#ac6
#[test]
fn releasing_a_paused_agents_own_run_says_its_calls_stay_parked() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = ctx.project_dir.join("parked-adapter");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("adapter.toml"),
        format!(
            r#"
contract_version = "1.0.0"

[adapter]
kind = "parkedcli"

[lifecycle.start]
exec = {exec:?}
args = ["--linger-ms", "600000"]

[capabilities.pause]
linux = "guaranteed"
macos = "guaranteed"
windows = "best-effort"

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

[metering]
source = "engine-observed"

[config."metering.base_url"]
env = "OPENAI_BASE_URL"
"#,
            exec = hekma_conformance::fake_agent_bin().to_string_lossy(),
        ),
    )
    .unwrap();
    let _host = HostGuard(state_dir);
    // The auto-started host inherits the first command's environment.
    let hekma = |args: &[&str]| {
        run_hekma_agent_with_env(
            args,
            &ctx.project_dir,
            state_dir,
            &[("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key")],
        )
    };
    for args in [
        vec![
            "agent",
            "register",
            "demo",
            "--manifest",
            manifest.to_str().unwrap(),
        ],
        vec![
            "agent",
            "config",
            "set",
            "demo",
            "metering.upstream_base_url",
            "http://127.0.0.1:9/",
        ],
        vec![
            "agent",
            "config",
            "set",
            "demo",
            "provider.api_key",
            "secret:HEKMA_TEST_PROVIDER_KEY",
        ],
        vec!["agent", "config", "set", "demo", "provider.custody", "off"],
        vec!["agent", "start", "demo"],
        vec!["agent", "pause", "demo"],
    ] {
        let run = hekma(&args);
        assert!(run.success, "{args:?}: {}", both(&run));
    }
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    let owner = listing["items"][0]["run_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string();
    let owner = owner.as_str();

    // No hold of its own: nothing to release, and the calls stay parked.
    let run = hekma(&["release", owner]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains("stay parked") && both(&run).contains("hekma agent resume demo"),
        "{}",
        both(&run)
    );
    assert!(!both(&run).contains("already released"), "{}", both(&run));
    // A real hold releases, and the same warning follows.
    assert!(hekma(&["hold", owner]).success);
    let run = hekma(&["release", owner]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(&format!("Run {owner} released"))
            && both(&run).contains("hekma agent resume demo"),
        "{}",
        both(&run)
    );
    let document = json(&hekma(&["release", owner, "--json"]));
    assert!(
        document["results"][0]["still_parked"]
            .as_str()
            .is_some_and(|why| why.contains("hekma agent resume demo")),
        "{document}"
    );
    let run = hekma(&["agent", "stop", "demo"]);
    assert!(run.success, "{}", both(&run));
}

/// An adapter whose agent the budget cannot pause (no pause capability) but
/// an Operator still can (its own pause and resume commands).
fn write_capped_manifest(project_dir: &Path) -> std::path::PathBuf {
    let exec = hekma_conformance::fake_agent_bin();
    let exec = exec.to_string_lossy();
    let manifest = project_dir.join("capped-adapter");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("adapter.toml"),
        format!(
            r#"
contract_version = "1.1.0"

[adapter]
kind = "cappedcli"

[lifecycle.start]
exec = {exec:?}
args = ["--linger-ms", "600000"]

[lifecycle.pause]
exec = {exec:?}
args = ["--touch", "pause.sentinel"]

[lifecycle.resume]
exec = {exec:?}
args = ["--touch", "resume.sentinel"]

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

[metering]
source = "engine-observed"

[config."metering.base_url"]
env = "OPENAI_BASE_URL"
"#
        ),
    )
    .unwrap();
    manifest
}

/// A budget `pause` on an agent that cannot be paused: every resume path
/// says its calls stay parked.
// Cites int-n2jn9c#ac3
// Cites int-n2jn9c#ac6
#[test]
fn resuming_an_agent_its_budget_could_not_pause_says_the_calls_stay_parked() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = write_capped_manifest(&ctx.project_dir);
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| {
        let run = run_hekma_agent_with_env(
            args,
            &ctx.project_dir,
            state_dir,
            &[("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key")],
        );
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    hekma(&[
        "agent",
        "register",
        "capped",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    for (key, value) in [
        ("metering.upstream_base_url", "http://127.0.0.1:9/"),
        ("provider.api_key", "secret:HEKMA_TEST_PROVIDER_KEY"),
        ("provider.custody", "off"),
        ("labels.team", "capped"),
    ] {
        hekma(&["agent", "config", "set", "capped", key, value]);
    }
    hekma(&["agent", "start", "capped"]);
    // A ceiling of zero breaches at once; the pause cannot be honored.
    hekma(&[
        "budget",
        "set",
        "capped",
        "--tokens-per-run",
        "0",
        "--breach-action",
        "pause",
    ]);
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    let owner = listing["items"][0]["run_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string();
    let says = |run: &KtRun| {
        let out = both(run);
        assert!(
            out.contains("stay parked") && out.contains("hekma budget set capped"),
            "{out}"
        );
    };
    hekma(&["agent", "pause", "capped"]);
    says(&hekma(&["agent", "resume", "capped"]));
    hekma(&["agent", "pause", "capped"]);
    says(&hekma(&["agent", "resume", &owner]));
    hekma(&["agent", "pause", "capped"]);
    says(&hekma(&[
        "agent",
        "resume",
        "--selector",
        "team=capped",
        "--yes",
    ]));
    hekma(&["agent", "pause", "capped"]);
    let document = json(&hekma(&[
        "agent",
        "resume",
        "--selector",
        "team=capped",
        "--yes",
        "--json",
    ]));
    assert!(
        document["results"][0]["still_parked"]
            .as_str()
            .is_some_and(|why| why.contains("stay parked")),
        "{document}"
    );
    hekma(&["agent", "stop", "capped"]);
}

/// An Operator hold on a self-reported agent's own Run survives its resume:
/// every resume path says so, in the note and under `--json`.
// Cites int-fm79jv#ac1
// Cites int-fm79jv#ac2
// Cites int-fm79jv#ac3
#[test]
fn resuming_an_agent_whose_own_run_an_operator_hold_parks_says_the_hold_stays() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = write_capped_manifest(&ctx.project_dir);
    // Self-reported: its own Run has no wire path, only its Run Key.
    let path = manifest.join("adapter.toml");
    let body = std::fs::read_to_string(&path)
        .unwrap()
        .replace("engine-observed", "self-reported")
        .replace(
            "[config.\"metering.base_url\"]\nenv = \"OPENAI_BASE_URL\"\n",
            "",
        );
    std::fs::write(&path, body).unwrap();
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| {
        let run = run_hekma_agent(args, &ctx.project_dir, state_dir);
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    hekma(&[
        "agent",
        "register",
        "keeper",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    hekma(&["agent", "config", "set", "keeper", "labels.team", "keeper"]);
    hekma(&["agent", "start", "keeper"]);
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    let owner = listing["items"][0]["run_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string();
    let says = |out: &str| {
        assert!(
            out.contains(
                "calls it makes through the metering proxy, with its Run Key included, stay parked"
            ) && out.contains(&format!("an Operator hold on its Run `{owner}` holds them"))
                && out.contains(&format!("hekma release {owner}")),
            "{out}"
        );
    };
    // No hold: nothing is said.
    hekma(&["agent", "pause", "keeper"]);
    let plain = both(&hekma(&["agent", "resume", "keeper"]));
    assert!(!plain.contains("stay parked"), "{plain}");
    hekma(&["hold", &owner]);
    hekma(&["agent", "pause", "keeper"]);
    says(&both(&hekma(&["agent", "resume", "keeper"])));
    hekma(&["agent", "pause", "keeper"]);
    says(&both(&hekma(&["agent", "resume", &owner])));
    hekma(&["agent", "pause", "keeper"]);
    says(&both(&hekma(&[
        "agent",
        "resume",
        "--selector",
        "team=keeper",
        "--yes",
    ])));
    hekma(&["agent", "pause", "keeper"]);
    let document = json(&hekma(&[
        "agent",
        "resume",
        "--selector",
        "team=keeper",
        "--yes",
        "--json",
    ]));
    says(
        document["results"][0]["still_parked"]
            .as_str()
            .unwrap_or_else(|| panic!("{document}")),
    );
    // The release lifts it; a later resume says nothing.
    hekma(&["release", &owner]);
    hekma(&["agent", "pause", "keeper"]);
    let after = both(&hekma(&["agent", "resume", "keeper"]));
    assert!(!after.contains("stay parked"), "{after}");
    hekma(&["agent", "stop", "keeper"]);
}

/// The first open Run in `hekma ps --all --json`, and the state root's host.
fn first_run(hekma: &dyn Fn(&[&str]) -> KtRun) -> String {
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    listing["items"][0]["run_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string()
}

/// A Run reached only by its Run Key: no wire path, no Lease. `hekma hold`
/// parks the call made with that key at the proxy, `release` lets it
/// through, `reject` refuses it; a Run with no key reaches nothing and each
/// verb is refused, the dry run too.
// Cites int-ryzd95#ac1
// Cites int-ryzd95#ac2
// Cites int-ryzd95#ac3
#[test]
fn a_run_reached_only_by_its_run_key_is_held_released_and_rejected_by_the_cli() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    {
        let conn = rusqlite::Connection::open(state_dir.join("state.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at) \
             VALUES ('run_01JZ6Q9G3S8V2X7K4M1N5P0R2T', 'announced', 0, 'active', '', 0, 't', 't');",
        )
        .unwrap();
    }
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let run = hekma(&[
        "binding",
        "create",
        "openai",
        "--prefix",
        "/openai",
        "--upstream",
        "http://127.0.0.1:9/v1",
    ]);
    assert!(run.success, "{}", both(&run));
    let shown = json(&hekma(&["binding", "show", "openai", "--json"]));
    let base = shown["client_base_url"]
        .as_str()
        .expect("a recorded port")
        .to_string();
    let opened = json(&hekma(&[
        "run",
        "open",
        "--parent",
        "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
        "--print-key",
        "--label",
        "grp=keyed",
        "--json",
    ]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    let key = opened["credentials"]["run_key"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(opened["run"]["wire_path"], false, "{opened}");
    let id = child.as_str();

    // Held: the call with the Run Key waits at the proxy.
    let dry = hekma(&["hold", id, "--dry-run"]);
    assert!(dry.success, "{}", both(&dry));
    assert!(
        both(&dry).contains(&format!("Run {id} would hold"))
            && both(&dry).contains("straight to a provider"),
        "{}",
        both(&dry)
    );
    let planned = json(&hekma(&["hold", id, "--dry-run", "--json"]));
    assert!(
        planned["results"][0]["qualifier"]
            .as_str()
            .is_some_and(|said| said.contains("straight to a provider")),
        "{planned}"
    );
    let run = hekma(&["hold", id]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(&format!("Run {id} held")),
        "{}",
        both(&run)
    );
    // Only the calls made through the proxy with its key are held.
    assert!(
        both(&run).contains("calls made through the metering proxy with its Run Key")
            && both(&run).contains("straight to a provider"),
        "{}",
        both(&run)
    );
    let (call_base, call_key) = (base.clone(), key.clone());
    let parked = std::thread::spawn(move || call_with_key(&call_base, Some(&call_key)));
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let listing = json(&hekma(&["ps", "--all", "--json"]));
        let held = listing["items"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["run_id"] == id))
            .and_then(|item| item["held_calls"].as_u64());
        if held == Some(1) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "never parked: {listing}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!parked.is_finished(), "the call with its Run Key is parked");
    // Released: the parked call goes on (its upstream is unreachable, so it
    // is answered with a gateway error rather than waiting).
    let run = hekma(&["release", id]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(&format!("Run {id} released")),
        "{}",
        both(&run)
    );
    let answer = parked.join().unwrap();
    assert!(answer.starts_with("HTTP/1.1 502"), "{answer}");
    // Rejected: the next call is refused at the proxy.
    let run = hekma(&["reject", id]);
    assert!(run.success, "{}", both(&run));
    let answer = call_with_key(&base, Some(&key));
    assert!(
        answer.starts_with("HTTP/1.1 402") && answer.contains("hekma_run_reject"),
        "{answer}"
    );

    // Through a Selector and `--json`, the qualifier travels with each row.
    let document = json(&hekma(&[
        "hold",
        "--selector",
        "grp=keyed",
        "--yes",
        "--json",
    ]));
    assert!(
        document["results"][0]["qualifier"]
            .as_str()
            .is_some_and(|said| said.contains("straight to a provider")),
        "{document}"
    );
    let document = json(&hekma(&["release", id, "--json"]));
    assert!(
        document["results"][0]["qualifier"]
            .as_str()
            .is_some_and(|said| said.contains("straight to a provider")),
        "{document}"
    );
    // A Run with no key, no Lease and no wire path reaches nothing.
    let bare = json(&hekma(&[
        "run",
        "open",
        "--parent",
        "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
        "--json",
    ]));
    let bare = bare["run"]["run_id"].as_str().unwrap().to_string();
    for verb in ["hold", "reject"] {
        let run = hekma(&[verb, &bare]);
        assert_eq!(run.code, Some(4), "{verb}: {}", both(&run));
        assert!(
            both(&run).contains("no active Run Key")
                && both(&run).contains("no wire path")
                && both(&run).contains("opened without a Run Key"),
            "{verb}: {}",
            both(&run)
        );
        assert!(run.stdout.is_empty(), "{verb}: {}", both(&run));
        // A refusal under --json is a row of the results document, with the
        // same exit code.
        // Cites int-58936x#ac1
        // Cites int-58936x#ac2
        let refused = hekma(&[verb, &bare, "--json"]);
        assert_eq!(refused.code, Some(4), "{verb} json: {}", both(&refused));
        let document: serde_json::Value = serde_json::from_str(&refused.stdout)
            .unwrap_or_else(|err| panic!("{verb} json: {err}: {}", both(&refused)));
        assert_eq!(document["verb"], verb, "{document}");
        assert_eq!(document["dry_run"], false, "{document}");
        assert_eq!(
            document["results"][0]["run_id"],
            bare.as_str(),
            "{document}"
        );
        assert_eq!(document["results"][0]["outcome"], "refused", "{document}");
        assert_eq!(
            document["results"][0]["error"]["code"], "verb-unavailable",
            "{document}"
        );
        let dry = hekma(&[verb, &bare, "--dry-run"]);
        assert_eq!(dry.code, Some(4), "{verb} dry: {}", both(&dry));
        assert!(
            both(&dry).contains("would refuse (verb-unavailable)"),
            "{verb} dry: {}",
            both(&dry)
        );
    }
    // A reroute to a route that does not exist is refused by the dry run as
    // the act refuses it.
    let dry = hekma(&["reroute", id, "--via", "openai/nope", "--dry-run"]);
    assert!(
        both(&dry).contains("would refuse") && both(&dry).contains("no route"),
        "{}",
        both(&dry)
    );
    // Releasing clears what is stored, so it is never refused for that: it
    // says nothing reaches the proxy now.
    let run = hekma(&["release", &bare]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains("reaches the metering proxy by no wire path"),
        "{}",
        both(&run)
    );
    let dry = hekma(&["release", &bare, "--dry-run"]);
    assert!(
        both(&dry).contains(&format!("Run {bare} would release")),
        "{}",
        both(&dry)
    );
    // A Run Key revoked while the Run is held: the hold still releases.
    assert!(hekma(&["hold", id]).success);
    let run = hekma(&["run", "revoke-keys", id]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&["hold", id, "--dry-run"]);
    assert_eq!(run.code, Some(4), "{}", both(&run));
    assert!(
        both(&run).contains("its Run Key was revoked"),
        "{}",
        both(&run)
    );
    let run = hekma(&["release", id]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(&format!("Run {id} released")),
        "{}",
        both(&run)
    );
}

/// A self-reported agent's own Run reaches the proxy through its Run Key:
/// while the agent is paused `release` on it says the calls stay parked, and
/// on a child inside it (reached only by its Run Key) it is refused, naming
/// the paused agent.
// Cites int-ryzd95#ac4
#[test]
fn releasing_a_self_reported_agents_runs_while_it_is_paused_says_so_or_names_the_agent() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = ctx.project_dir.join("reporter-adapter");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("adapter.toml"),
        format!(
            r#"
contract_version = "1.0.0"

[adapter]
kind = "reportercli"

[lifecycle.start]
exec = {exec:?}
args = ["--linger-ms", "600000"]

[capabilities.pause]
linux = "guaranteed"
macos = "guaranteed"
windows = "best-effort"

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

[metering]
source = "self-reported"
"#,
            exec = hekma_conformance::fake_agent_bin().to_string_lossy(),
        ),
    )
    .unwrap();
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    for args in [
        vec![
            "agent",
            "register",
            "scribe",
            "--manifest",
            manifest.to_str().unwrap(),
        ],
        vec!["agent", "start", "scribe"],
    ] {
        let run = hekma(&args);
        assert!(run.success, "{args:?}: {}", both(&run));
    }
    let owner = first_run(&hekma);
    let owner = owner.as_str();
    let listing = json(&hekma(&["run", "show", owner, "--json"]));
    assert_eq!(listing["run"]["wire_path"], false, "{listing}");
    let opened = json(&hekma(&[
        "run",
        "open",
        "--parent",
        owner,
        "--print-key",
        "--json",
    ]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    let run = hekma(&["agent", "pause", "scribe"]);
    assert!(run.success, "{}", both(&run));

    // The agent's own Run: no hold of its own, and the calls stay parked.
    let run = hekma(&["release", owner]);
    assert!(run.success, "{}", both(&run));
    assert!(
        both(&run).contains(
            "calls it makes through the metering proxy, with its Run Key included, stay parked"
        ) && both(&run).contains("hekma agent resume scribe"),
        "{}",
        both(&run)
    );
    // The child inside it: held by the pause, nothing of its own to release.
    let run = hekma(&["release", &child]);
    assert_eq!(run.code, Some(4), "{}", both(&run));
    assert!(
        both(&run).contains(&format!("parent Run `{owner}` is paused"))
            && both(&run).contains("hekma agent resume scribe"),
        "{}",
        both(&run)
    );
    let dry = hekma(&["release", &child, "--dry-run"]);
    assert!(
        dry.stdout.contains("would refuse (verb-unavailable)"),
        "{}",
        both(&dry)
    );
    // A single Run's planned refusal is said once, on stdout: the exit code
    // stays the refusal's, and no error block repeats it on stderr.
    assert_eq!(dry.code, Some(4), "{}", both(&dry));
    assert!(!dry.stderr.contains("error:"), "{}", dry.stderr);
    // Its own hold, though, is the Operator's to place and release; the
    // pause above still holds it, so a second release is refused again.
    let run = hekma(&["hold", &child]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&["release", &child]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&["release", &child]);
    assert_eq!(run.code, Some(4), "{}", both(&run));
    let run = hekma(&["agent", "stop", "scribe"]);
    assert!(run.success, "{}", both(&run));
}

/// `hekma agent pause|resume|stop|drain <run>` on a Run with no wire path
/// is refused (exit 4). When the Run's calls reach the proxy through its Run
/// Key, the refusal names the hold-family command that acts on them; where
/// they reach it by no way, it says there is nothing to hold or refuse.
// Cites int-q6gcv0#ac1
// Cites int-q6gcv0#ac2
#[test]
fn a_lifecycle_verb_on_a_keyed_run_with_no_wire_path_names_the_hold_family() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    {
        let conn = rusqlite::Connection::open(state_dir.join("state.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at) \
             VALUES ('run_01JZ6Q9G3S8V2X7K4M1N5P0R2T', 'announced', 0, 'active', '', 0, 't', 't'), \
             ('run_01JZ6Q9G3S8V2X7K4M1N5P0R9X', 'observed', 0, 'active', '', 0, 't', 't');",
        )
        .unwrap();
    }
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let open = |extra: &[&str]| {
        let mut args = vec![
            "run",
            "open",
            "--parent",
            "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
            "--label",
            "grp=lifecycle",
            "--json",
        ];
        args.extend_from_slice(extra);
        let opened = json(&hekma(&args));
        assert_eq!(opened["run"]["wire_path"], false, "{opened}");
        opened["run"]["run_id"].as_str().unwrap().to_string()
    };
    let keyed = open(&["--print-key"]);
    let bare = open(&[]);
    let revoked = open(&["--print-key"]);
    assert!(hekma(&["run", "revoke-keys", &revoked]).success);
    let counterpart = |verb: &str| match verb {
        "pause" => "hekma hold",
        "resume" => "hekma release",
        _ => "hekma reject",
    };

    for verb in ["pause", "resume", "stop", "drain"] {
        // The keyed Run: refused, and the refusal names what acts on its calls.
        let want = format!("{} {keyed}", counterpart(verb));
        for args in [
            vec!["agent", verb, keyed.as_str()],
            vec!["agent", verb, keyed.as_str(), "--dry-run"],
        ] {
            let run = hekma(&args);
            assert_eq!(run.code, Some(4), "{args:?}: {}", both(&run));
            let said = both(&run);
            assert!(said.contains(&want), "{args:?}: {said}");
            assert!(
                said.contains("a wire path") && said.contains(&format!("hekma run close {keyed}")),
                "{args:?}: {said}"
            );
            assert!(
                !said.contains("none of its model calls") && !said.contains("nothing to hold"),
                "{args:?}: {said}"
            );
        }
        // Under --json the refusal is a row with the same exit code.
        let refused = hekma(&["agent", verb, keyed.as_str(), "--json"]);
        assert_eq!(refused.code, Some(4), "{verb}: {}", both(&refused));
        assert!(both(&refused).contains(&want), "{verb}: {}", both(&refused));
        // Through a Selector too: the keyed and the revoked Run are refused
        // in the set, each with its own reason.
        let set = hekma(&["agent", verb, "--selector", "grp=lifecycle", "--yes"]);
        let said = both(&set);
        assert!(said.contains(&want), "{verb} set: {said}");
        assert!(
            said.contains("nothing to hold or refuse"),
            "{verb} set: {said}"
        );
        // A Run with no key, a revoked key, or only telemetry reaches nothing.
        for run_id in [
            bare.as_str(),
            revoked.as_str(),
            "run_01JZ6Q9G3S8V2X7K4M1N5P0R9X",
        ] {
            for extra in [&[][..], &["--dry-run"][..]] {
                let mut args = vec!["agent", verb, run_id];
                args.extend_from_slice(extra);
                let run = hekma(&args);
                assert_eq!(run.code, Some(4), "{args:?}: {}", both(&run));
                assert!(
                    both(&run).contains("nothing to hold or refuse")
                        && !both(&run).contains("hekma hold")
                        && !both(&run).contains("hekma reject"),
                    "{args:?}: {}",
                    both(&run)
                );
            }
        }
    }

    // Held by `hekma hold`, a keyed Run is not "held by its parent": the
    // parent is active, and `hekma release` frees it. The same for `--dry-run`.
    let held = hekma(&["hold", &keyed]);
    assert!(held.success, "{}", both(&held));
    for args in [
        vec!["agent", "resume", keyed.as_str()],
        vec!["agent", "resume", keyed.as_str(), "--dry-run"],
    ] {
        let run = hekma(&args);
        assert_eq!(run.code, Some(4), "{args:?}: {}", both(&run));
        let said = both(&run);
        assert!(
            said.contains(&format!("hekma release {keyed}")),
            "{args:?}: {said}"
        );
        assert!(
            !said.contains("parent-paused") && !said.contains("resume its parent"),
            "{args:?}: {said}"
        );
    }
    // Its key revoked while held, nothing reaches the proxy, but the hold is
    // its own and `release` still frees it: never "held by its parent".
    let revoked_held = hekma(&["run", "revoke-keys", &keyed]);
    assert!(revoked_held.success, "{}", both(&revoked_held));
    for args in [
        vec!["agent", "resume", keyed.as_str()],
        vec!["agent", "resume", keyed.as_str(), "--dry-run"],
    ] {
        let run = hekma(&args);
        assert_eq!(run.code, Some(4), "{args:?}: {}", both(&run));
        let said = both(&run);
        assert!(
            said.contains(&format!("hekma release {keyed}"))
                && !said.contains("parent-paused")
                && !said.contains("resume its parent"),
            "{args:?}: {said}"
        );
    }
    let dry = hekma(&["release", &keyed, "--dry-run"]);
    assert!(both(&dry).contains("would release"), "{}", both(&dry));
    assert!(hekma(&["release", &keyed]).success);

    // A keyless Run with a keyed Run beneath it is held for that Run's calls,
    // so it is told to use `hekma hold`.
    let group = json(&hekma(&[
        "run",
        "open",
        "--parent",
        "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
        "--json",
    ]))["run"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();
    let beneath = hekma(&["run", "open", "--parent", &group, "--print-key", "--json"]);
    assert!(beneath.success, "{}", both(&beneath));
    for verb in ["pause", "stop"] {
        let run = hekma(&["agent", verb, &group]);
        assert_eq!(run.code, Some(4), "{verb}: {}", both(&run));
        let said = both(&run);
        assert!(
            said.contains(&format!(
                "hekma {} {group}",
                if verb == "pause" { "hold" } else { "reject" }
            )) && said.contains("Run Key of a Run beneath it")
                && !said.contains("nothing to hold"),
            "{verb}: {said}"
        );
    }
    // Held for the keyed Run beneath it, whose key is then revoked: nothing
    // reaches the proxy now, the hold is the Run's own, `release` frees it.
    assert!(hekma(&["hold", &group]).success);
    let child = json(&beneath)["run"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(hekma(&["run", "revoke-keys", &child]).success);
    let run = hekma(&["agent", "resume", &group]);
    assert_eq!(run.code, Some(4), "{}", both(&run));
    assert!(
        both(&run).contains(&format!("hekma release {group}"))
            && !both(&run).contains("parent-paused"),
        "{}",
        both(&run)
    );
}

/// A Selector verb over Runs with no process says it acted on their model
/// calls: a binding's Run and the Run opened inside it, one of them ended by
/// the other's stop.
// Cites int-0fwpsp#ac1
// Cites int-0fwpsp#ac2
// Cites int-0fwpsp#ac5
#[test]
fn a_selector_verb_over_runs_with_no_process_says_it_acted_on_their_model_calls() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| {
        let run = run_hekma_agent(args, &ctx.project_dir, state_dir);
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    hekma(&[
        "binding",
        "create",
        "openai",
        "--prefix",
        "/openai",
        "--upstream",
        "http://127.0.0.1:9/v1",
        "--label",
        "team=core",
    ]);
    let shown = json(&hekma(&["binding", "show", "openai", "--json"]));
    let base = shown["client_base_url"]
        .as_str()
        .expect("a recorded port")
        .to_string();
    call_through(&base);
    let parent = first_run(&|args| hekma(args));
    hekma(&["run", "open", "--parent", &parent, "--label", "team=core"]);
    let set = |verb: &str, extra: &[&str]| {
        let mut args = vec!["agent", verb, "--selector", "team=core", "--yes"];
        args.extend_from_slice(extra);
        hekma(&args)
    };
    // One summary, then one aligned row per Run.
    let rows = |run: &KtRun, summary: &str, said: &str| {
        let out = both(run);
        assert!(
            out.contains(&format!("\u{2713} {summary} 2 Runs matching team=core")),
            "{out}"
        );
        let lines: Vec<&str> = out
            .lines()
            .filter(|line| line.starts_with("  run_"))
            .collect();
        assert_eq!(lines.len(), 2, "{out}");
        for line in lines {
            // A set's members act at once, so a child's `resume` may still
            // add that the Run above is held; what was acted on comes first.
            let said_first = line.split(" \u{2014} but ").next().unwrap_or(line);
            assert!(said_first.ends_with(said), "{out}");
        }
        assert!(!out.contains('?'), "{out}");
    };
    let json_rows = |run: &KtRun| {
        let document = json(run);
        let results = document["results"].as_array().unwrap().clone();
        assert_eq!(results.len(), 2, "{document}");
        for row in results {
            assert_eq!(row["acts_on"], "calls", "{document}");
        }
    };
    let kept = "its model calls; the process keeps running";
    let dry = set("stop", &["--dry-run"]);
    assert_eq!(
        both(&dry).matches("would stop (its model calls)").count(),
        2,
        "{}",
        both(&dry)
    );
    json_rows(&set("stop", &["--dry-run", "--json"]));
    rows(&set("pause", &[]), "Paused", kept);
    rows(&set("resume", &[]), "Resumed", "its model calls");
    json_rows(&set("pause", &["--json"]));
    json_rows(&set("resume", &["--json"]));
    rows(&set("stop", &[]), "Stopped", kept);
    // The next call under the binding opens a fresh Run.
    call_through(&base);
    let parent = first_open_run(&|args| hekma(args));
    hekma(&["run", "open", "--parent", &parent, "--label", "team=core"]);
    rows(&set("drain", &[]), "Drained", kept);
}

/// A set `resume` or `release` over a held Run and a child held only by it
/// lifts the child too (exit 0, `resumed` / `released`, the child `active`
/// after), the dry run plans it so, and a child whose holder is not in the set
/// is still refused (exit 4).
// Cites int-2278v7#ac1
// Cites int-2278v7#ac2
// Cites int-2278v7#ac3
// Cites int-2278v7#ac4
#[test]
fn a_set_resume_or_release_lifts_a_child_whose_holder_the_same_set_lifts() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let ok = |args: &[&str]| {
        let run = hekma(args);
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    ok(&[
        "binding",
        "create",
        "openai",
        "--prefix",
        "/openai",
        "--upstream",
        "http://127.0.0.1:9/v1",
        "--label",
        "team=core",
    ]);
    let shown = json(&ok(&["binding", "show", "openai", "--json"]));
    let base = shown["client_base_url"]
        .as_str()
        .expect("a recorded port")
        .to_string();
    call_through(&base);
    let parent = first_run(&|args| hekma(args));
    let opened = json(&ok(&[
        "run",
        "open",
        "--parent",
        &parent,
        "--label",
        "team=core",
        "--label",
        "grp=kid",
        "--json",
    ]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    let status = |run_id: &str| {
        let shown = json(&ok(&["run", "show", run_id, "--json"]));
        shown["run"]["status"].as_str().unwrap().to_string()
    };
    // Holding the parent holds the child beneath it, which has no hold of its
    // own.
    let hold_parent = || {
        ok(&["hold", &parent]);
        assert_eq!(status(&child), "held");
    };
    let outcomes = |run: &KtRun| -> Vec<(String, String)> {
        json(run)["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row["run_id"].as_str().unwrap().to_string(),
                    row["outcome"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    for (verb, past) in [("resume", "resumed"), ("release", "released")] {
        let set = |extra: &[&str]| {
            let mut args = if verb == "resume" {
                vec!["agent", "resume"]
            } else {
                vec!["release"]
            };
            args.extend_from_slice(&["--selector", "team=core"]);
            args.extend_from_slice(extra);
            hekma(&args)
        };
        hold_parent();
        // The dry run plans both Runs as acting, as the act does.
        let dry = set(&["--dry-run", "--json"]);
        assert!(dry.success, "{verb}: {}", both(&dry));
        for (run_id, outcome) in outcomes(&dry) {
            assert_eq!(outcome, format!("would-{verb}"), "{run_id}: {}", both(&dry));
        }
        assert_eq!(status(&child), "held", "a dry run changes nothing");
        // The act lifts both, and the child reads `active` after.
        let run = set(&["--yes", "--json"]);
        assert!(run.success && run.code == Some(0), "{verb}: {}", both(&run));
        let mut rows = outcomes(&run);
        rows.sort();
        let mut want = vec![
            (parent.clone(), past.to_string()),
            (child.clone(), past.to_string()),
        ];
        want.sort();
        assert_eq!(rows, want, "{verb}: {}", both(&run));
        assert_eq!(status(&child), "active", "{verb}");
        // Only the child in the set: its holder is outside it, so it is
        // refused as ever (exit 4), the dry run says so, and it stays held.
        hold_parent();
        let kid = |extra: &[&str]| {
            let mut args = if verb == "resume" {
                vec!["agent", "resume"]
            } else {
                vec!["release"]
            };
            args.extend_from_slice(&["--selector", "grp=kid"]);
            args.extend_from_slice(extra);
            hekma(&args)
        };
        let dry = kid(&["--dry-run"]);
        assert!(
            both(&dry).contains("would refuse (verb-unavailable)"),
            "{verb}: {}",
            both(&dry)
        );
        let run = kid(&["--yes"]);
        assert_eq!(run.code, Some(4), "{verb}: {}", both(&run));
        assert!(
            run.stderr.contains(&format!("parent Run `{parent}`")),
            "{verb}: {}",
            both(&run)
        );
        assert_eq!(status(&child), "held", "{verb}");
        ok(&["release", &parent]);
        assert_eq!(status(&child), "active", "{verb}");
    }
}

/// The first Run `hekma ps --all` lists that has not ended.
fn first_open_run(hekma: &dyn Fn(&[&str]) -> KtRun) -> String {
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    listing["items"]
        .as_array()
        .and_then(|items| items.iter().find(|item| item["status"] != "ended"))
        .and_then(|item| item["run_id"].as_str())
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string()
}

/// A Run inside an agent is named with the agent, and the row claims the
/// process keeps running only where the set does not hold the agent's own
/// Run too.
// Cites int-0fwpsp#ac3
#[test]
fn a_selector_row_for_a_run_inside_an_agent_names_the_agent() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = write_capped_manifest(&ctx.project_dir);
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| {
        let run = run_hekma_agent_with_env(
            args,
            &ctx.project_dir,
            state_dir,
            &[("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key")],
        );
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    hekma(&[
        "agent",
        "register",
        "capped",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    for (key, value) in [
        ("metering.upstream_base_url", "http://127.0.0.1:9/"),
        ("provider.api_key", "secret:HEKMA_TEST_PROVIDER_KEY"),
        ("provider.custody", "off"),
        ("labels.team", "capped"),
    ] {
        hekma(&["agent", "config", "set", "capped", key, value]);
    }
    hekma(&["agent", "start", "capped"]);
    let owner = first_run(&|args| hekma(args));
    let opened = json(&hekma(&[
        "run",
        "open",
        "--parent",
        &owner,
        "--label",
        "team=capped",
        "--label",
        "grp=kid",
        "--json",
    ]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    let says = |run: &KtRun, line: String| {
        let out = both(run);
        assert!(
            out.lines().any(|said| said.ends_with(&line)),
            "{line}: {out}"
        );
        assert!(!out.contains('?'), "{out}");
    };
    let kid = |verb: &str, extra: &[&str]| {
        let mut args = vec!["agent", verb, "--selector", "grp=kid", "--yes"];
        args.extend_from_slice(extra);
        hekma(&args)
    };
    says(
        &kid("pause", &[]),
        format!("{child}   capped   its model calls; the process keeps running"),
    );
    says(
        &kid("resume", &[]),
        format!("{child}   capped   its model calls"),
    );
    let document = json(&kid("pause", &["--json"]));
    assert_eq!(document["results"][0]["acts_on"], "calls", "{document}");
    assert_eq!(document["results"][0]["agent"], "capped", "{document}");
    kid("resume", &[]);
    // By run id, --json names the agent too.
    let document = json(&hekma(&["agent", "pause", &child, "--json"]));
    assert_eq!(document["results"][0]["agent"], "capped", "{document}");
    hekma(&["agent", "resume", &child]);
    // The set holds the agent's own Run too: it acts on the process, so the
    // child's row claims nothing about it.
    let both_runs = ["agent", "pause", "--selector", "team=capped", "--yes"];
    let paused = hekma(&both_runs);
    says(&paused, format!("{child}   capped   its model calls"));
    says(
        &paused,
        format!("{owner}   capped   \u{25cf} running \u{2192} \u{2016} paused"),
    );
    let stopped = hekma(&["agent", "stop", "--selector", "team=capped", "--yes"]);
    says(&stopped, format!("{child}   capped   its model calls"));
    says(
        &stopped,
        format!("{owner}   capped   \u{2016} paused \u{2192} \u{25a0} stopped"),
    );
}

/// A Run inside an agent that is already paused: neither a set row nor the
/// single-Run note says the process keeps running. Once the agent runs
/// again they do.
// Cites int-0fwpsp#ac3
#[test]
fn a_run_inside_a_paused_agent_is_never_told_the_process_keeps_running() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = write_capped_manifest(&ctx.project_dir);
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| {
        let run = run_hekma_agent_with_env(
            args,
            &ctx.project_dir,
            state_dir,
            &[("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key")],
        );
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    hekma(&[
        "agent",
        "register",
        "capped",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    for (key, value) in [
        ("metering.upstream_base_url", "http://127.0.0.1:9/"),
        ("provider.api_key", "secret:HEKMA_TEST_PROVIDER_KEY"),
        ("provider.custody", "off"),
    ] {
        hekma(&["agent", "config", "set", "capped", key, value]);
    }
    hekma(&["agent", "start", "capped"]);
    let owner = first_run(&|args| hekma(args));
    let opened = json(&hekma(&[
        "run", "open", "--parent", &owner, "--label", "grp=kid", "--json",
    ]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    hekma(&["agent", "pause", "capped"]);
    let set_says_nothing = |verb: &str| {
        let set = both(&hekma(&["agent", verb, "--selector", "grp=kid", "--yes"]));
        assert!(
            set.contains("capped   its model calls") && !set.contains("keeps running"),
            "{verb}: {set}"
        );
    };
    let note_says_nothing = |verb: &str| {
        let single = both(&hekma(&["agent", verb, &child]));
        assert!(
            single.contains("its model calls at the metering proxy")
                && single.contains("calls already sent complete")
                && !single.contains("keeps running"),
            "{verb}: {single}"
        );
    };
    set_says_nothing("pause");
    note_says_nothing("pause");
    // A resume under the paused agent releases only a hold of its own.
    note_says_nothing("resume");
    // A drain ends the Run, so it comes last.
    set_says_nothing("drain");
    hekma(&["agent", "resume", "capped"]);
    let opened = json(&hekma(&["run", "open", "--parent", &owner, "--json"]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    let single = both(&hekma(&["agent", "pause", &child]));
    assert!(single.contains("the process keeps running"), "{single}");
    hekma(&["agent", "stop", "capped"]);
}

/// A `POST` to the state root's own Control API, answered whatever its status.
fn post_api(state_dir: &Path, path: &str, body: &serde_json::Value) -> (u16, serde_json::Value) {
    let discovery = hekma_host::read_discovery(state_dir).expect("the host's control.json");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut answer = agent
        .post(format!("http://{}{path}", discovery.addr))
        .header("Authorization", format!("Bearer {}", discovery.token))
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .unwrap_or_else(|err| panic!("POST {path}: {err}"));
    let status = answer.status().as_u16();
    let text = answer.body_mut().read_to_string().unwrap();
    (
        status,
        serde_json::from_str(&text).unwrap_or_else(|err| panic!("{err}: {text}")),
    )
}

/// An agent the budget could not pause is `running`, so its resume is
/// refused at the transition gate: on every route the refusal still exits 4
/// (409 on the API) and now says what parks its calls, and that `hekma
/// budget set` lifts it and `hekma agent resume` cannot. With no budget
/// `pause` parking them, the refusal is as it always was.
// Cites int-j3vt2e#ac3
// Cites int-j3vt2e#ac4
// Cites int-j3vt2e#ac2
#[test]
fn a_refused_resume_of_a_running_agent_its_budget_could_not_pause_says_what_parks_its_calls() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let manifest = write_capped_manifest(&ctx.project_dir);
    let _host = HostGuard(state_dir);
    let any = |args: &[&str]| {
        run_hekma_agent_with_env(
            args,
            &ctx.project_dir,
            state_dir,
            &[("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key")],
        )
    };
    let hekma = |args: &[&str]| {
        let run = any(args);
        assert!(run.success, "{args:?}: {}", both(&run));
        run
    };
    hekma(&[
        "agent",
        "register",
        "capped",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    for (key, value) in [
        ("metering.upstream_base_url", "http://127.0.0.1:9/"),
        ("provider.api_key", "secret:HEKMA_TEST_PROVIDER_KEY"),
        ("provider.custody", "off"),
        ("labels.team", "capped"),
    ] {
        hekma(&["agent", "config", "set", "capped", key, value]);
    }
    hekma(&["agent", "start", "capped"]);
    let listing = json(&hekma(&["ps", "--all", "--json"]));
    let owner = listing["items"][0]["run_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{listing}"))
        .to_string();
    let gate = "cannot resume an Agent Instance while it is 'running'";
    let refused = |args: &[&str], parks: bool| {
        let run = any(args);
        assert_eq!(run.code, Some(4), "{args:?}: {}", both(&run));
        let out = both(&run);
        assert!(out.contains(gate), "{args:?}: {out}");
        assert_eq!(
            out.contains("stay parked")
                && out.contains("hekma budget set capped")
                && out.contains("`hekma agent resume` cannot lift"),
            parks,
            "{args:?}: {out}"
        );
        assert!(!parks || !out.contains("Resumed"), "{args:?}: {out}");
        run
    };
    let by_name = ["agent", "resume", "capped"];
    let by_run = ["agent", "resume", owner.as_str()];
    let by_selector = ["agent", "resume", "--selector", "team=capped", "--yes"];
    let by_run_json = ["agent", "resume", owner.as_str(), "--json"];
    let by_selector_json = [
        "agent",
        "resume",
        "--selector",
        "team=capped",
        "--yes",
        "--json",
    ];
    // No ceiling, nothing parked: the refusal is what it always was.
    for args in [&by_name[..], &by_run, &by_selector] {
        refused(args, false);
    }
    // A ceiling of zero breaches at once; the pause cannot be honored.
    hekma(&[
        "budget",
        "set",
        "capped",
        "--tokens-per-run",
        "0",
        "--breach-action",
        "pause",
    ]);
    for args in [&by_name[..], &by_run, &by_selector] {
        refused(args, true);
    }
    // `--json`: the row carries the refusal, with the sentence in its message.
    for args in [&by_run_json[..], &by_selector_json] {
        let run = refused(args, true);
        let document = json(&run);
        let row = &document["results"][0];
        assert_eq!(row["outcome"], "refused", "{document}");
        assert!(
            row["error"]["message"]
                .as_str()
                .is_some_and(|text| text.contains("hekma budget set capped")),
            "{document}"
        );
    }
    // The Control API: still 409 `conflict` with its engine error, and the
    // sentence in `error.still_parked` and the message, on all three routes.
    let sentence = |error: &serde_json::Value| {
        let why = error["still_parked"]
            .as_str()
            .unwrap_or_else(|| panic!("{error}"))
            .to_string();
        assert!(why.contains("hekma budget set capped"), "{why}");
        assert!(
            error["message"].as_str().unwrap().ends_with(&why),
            "{error}"
        );
        assert_eq!(error["kind"], "conflict", "{error}");
        assert_eq!(error["engine_error"]["variant"], "InvalidTransition");
    };
    for path in [
        "/v0/instances/capped/resume".to_string(),
        format!("/v0/runs/{owner}/resume"),
    ] {
        let (status, body) = post_api(state_dir, &path, &serde_json::json!({}));
        assert_eq!(status, 409, "{path}: {body}");
        sentence(&body["error"]);
    }
    let (status, selected) = post_api(
        state_dir,
        "/v0/runs/select",
        &serde_json::json!({"selector": "team=capped"}),
    );
    assert_eq!(status, 200, "{selected}");
    let (status, acted) = post_api(
        state_dir,
        "/v0/runs/resume",
        &serde_json::json!({"set_token": selected["token"]}),
    );
    assert_eq!(status, 200, "{acted}");
    assert_eq!(acted["results"][0]["outcome"], "refused", "{acted}");
    sentence(&acted["results"][0]["error"]);
    // Raising the ceiling lifts the latch: the refusal is bare again, and the
    // API's answer carries no `still_parked`.
    hekma(&["budget", "set", "capped", "--tokens-per-run", "1000000"]);
    for args in [&by_name[..], &by_run, &by_selector] {
        refused(args, false);
    }
    let (status, body) = post_api(
        state_dir,
        "/v0/instances/capped/resume",
        &serde_json::json!({}),
    );
    assert_eq!(status, 409, "{body}");
    assert!(body["error"].get("still_parked").is_none(), "{body}");
    assert_eq!(body["error"]["message"], gate, "{body}");
    hekma(&["agent", "stop", "capped"]);
}

// Cites int-jf9y6t#ac2
#[test]
fn reroute_off_says_the_reroute_was_cleared_or_that_there_was_none() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    for args in [
        vec![
            "binding",
            "create",
            "openai",
            "--prefix",
            "/openai",
            "--upstream",
            "http://127.0.0.1:9/v1",
            "--label",
            "team=core",
        ],
        vec![
            "binding",
            "route",
            "add",
            "openai",
            "backup",
            "--upstream",
            "http://127.0.0.1:9/v2",
        ],
    ] {
        let run = hekma(&args);
        assert!(run.success, "{}", both(&run));
    }
    let shown = json(&hekma(&["binding", "show", "openai", "--json"]));
    call_through(shown["client_base_url"].as_str().expect("a recorded port"));
    let first = first_run(&hekma);
    let id = first.as_str();
    // Never "rerouted", nor "already rerouted", for `--off`.
    let says = |args: &[&str], wants: &str| {
        let run = hekma(args);
        assert!(run.success, "{args:?}: {}", both(&run));
        let out = both(&run);
        assert!(out.contains(wants), "{args:?}: {out}");
        assert!(!out.contains("rerouted"), "{args:?}: {out}");
    };

    // One Run: no reroute stored, then one stored and cleared, then none.
    says(
        &["reroute", id, "--off"],
        &format!("Run {id} had no reroute of its own; nothing changed"),
    );
    let run = hekma(&["reroute", id, "--via", "openai/backup"]);
    assert!(run.success, "{}", both(&run));
    says(
        &["reroute", id, "--off", "--dry-run"],
        &format!("Run {id} would clear its own reroute, if one is stored"),
    );
    says(
        &["reroute", id, "--off"],
        &format!("Run {id} cleared its own reroute"),
    );
    says(
        &["reroute", id, "--off"],
        &format!("Run {id} had no reroute of its own; nothing changed"),
    );

    // A set reads the same, and `--json` keeps its wire tokens.
    let run = hekma(&["reroute", id, "--via", "openai/backup"]);
    assert!(run.success, "{}", both(&run));
    let set = ["reroute", "--selector", "team=core", "--off", "--yes"];
    says(&set, &format!("Run {id} cleared its own reroute"));
    says(
        &set,
        &format!("Run {id} had no reroute of its own; nothing changed"),
    );
    says(
        &["reroute", "--selector", "team=core", "--off", "--dry-run"],
        &format!("Run {id} would clear its own reroute, if one is stored"),
    );
    let run = hekma(&["reroute", id, "--via", "openai/backup"]);
    assert!(run.success, "{}", both(&run));
    // A Run above that reroutes it: `--off` clears only the Run's own
    // reroute, and says which Run above still steers its calls.
    let run = hekma(&["reroute", id, "--off"]);
    assert!(run.success, "{}", both(&run));
    let opened = json(&hekma(&["run", "open", "--parent", id, "--json"]));
    let child = opened["run"]["run_id"].as_str().unwrap().to_string();
    let child = child.as_str();
    let run = hekma(&["reroute", id, "--via", "openai/backup"]);
    assert!(run.success, "{}", both(&run));
    let above = format!(
        "Run `{id}` is set to send them to `openai/backup` (`hekma reroute {id} --off` clears that)"
    );
    for (args, says) in [
        (
            vec!["reroute", child, "--off"],
            format!("Run {child} had no reroute of its own; nothing changed"),
        ),
        (
            vec!["reroute", child, "--off", "--dry-run"],
            format!("Run {child} would clear its own reroute, if one is stored"),
        ),
    ] {
        let run = hekma(&args);
        assert!(run.success, "{args:?}: {}", both(&run));
        let out = both(&run);
        assert!(!out.contains("rerouted"), "{args:?}: {out}");
        assert!(
            out.contains(&says) && out.contains(&above),
            "{args:?}: {out}"
        );
    }
    let run = hekma(&["reroute", id, "--off"]);
    assert!(run.success, "{}", both(&run));
    let run = hekma(&["reroute", child, "--off"]);
    assert!(!both(&run).contains("is set to send"), "{}", both(&run));
    let run = hekma(&["reroute", id, "--via", "openai/backup"]);
    assert!(run.success, "{}", both(&run));
    let document = json(&hekma(&["reroute", id, "--off", "--json"]));
    assert_eq!(document["results"][0]["outcome"], "rerouted", "{document}");
    let document = json(&hekma(&["reroute", id, "--off", "--json"]));
    assert_eq!(document["results"][0]["outcome"], "unchanged", "{document}");
    let document = json(&hekma(&["reroute", id, "--off", "--dry-run", "--json"]));
    assert_eq!(
        document["results"][0]["outcome"], "would-reroute",
        "{document}"
    );
}
