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
    let rest = base.strip_prefix("http://").expect("an http base");
    let (authority, prefix) = rest.split_once('/').expect("a prefix");
    let mut stream = TcpStream::connect(authority).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let body = r#"{"model":"m","messages":[]}"#;
    write!(
        stream,
        "POST /{prefix}/chat HTTP/1.1\r\nHost: {authority}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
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
    for args in [
        vec!["reject", "--selector", "team=core", "--yes"],
        vec![
            "reroute",
            "--selector",
            "team=core",
            "--via",
            "openai/backup",
            "--yes",
        ],
        vec!["hold", "--selector", "team=core", "--yes"],
        vec!["hold", "--selector", "team=core", "--yes"],
        vec!["release", "--selector", "team=core", "--yes", "--json"],
    ] {
        let run = hekma(&args);
        assert!(run.success, "{args:?}: {}", both(&run));
        assert!(both(&run).contains(id), "{args:?}: {}", both(&run));
    }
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
    let exec = hekma_conformance::fake_agent_bin();
    let exec = exec.to_string_lossy();
    // No pause capability (the budget cannot pause it), but its own pause
    // commands, so an Operator can still pause and resume it.
    let manifest = ctx.project_dir.join("capped-adapter");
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
