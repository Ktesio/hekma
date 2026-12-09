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
