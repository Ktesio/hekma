//! Integration tests for `hekma budget show|set`: the refusals and exit
//! codes on every OS with no agent process, and on Unix the Run-scoped pin
//! — a limit set on an agent's open Run says it is Run-scoped (human line
//! and `--json`), outranks the configuration, and is gone from the fresh
//! Run a stop and start mints. A Selector's `--dry-run` plans each open Run
//! through the read-only engine and writes nothing. A lowering that
//! breaches at once is shown first: with no terminal the warning goes to
//! stderr and the change proceeds.

mod helpers;

use hekma_conformance::test_support::ManifestFixture;
use helpers::{run_hekma_agent, seed_usage, stop_host, TestContext};

const UNKNOWN_RUN: &str = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T";

fn json(stdout: &str) -> serde_json::Value {
    serde_json::from_str(stdout).unwrap_or_else(|err| panic!("{err}: {stdout}"))
}

#[test]
fn budget_refusals_map_to_the_documented_exit_codes() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    // 3 — not found, read before any host starts.
    for args in [
        vec!["budget", "show", UNKNOWN_RUN],
        vec!["budget", "show", "ghost-agent"],
        vec!["budget", "set", UNKNOWN_RUN, "--tokens-per-run", "5"],
        vec![
            "budget",
            "set",
            "ghost-agent",
            "--tokens-per-run",
            "5",
            "--dry-run",
        ],
    ] {
        let run = hekma(&args);
        assert_eq!(run.code, Some(3), "{args:?}: {}", run.stderr);
    }
    // 2 — malformed requests, refused before the state directory is read.
    for args in [
        vec!["budget", "set", "my-agent"],
        vec!["budget", "set", "my-agent", "--breach-action", "explode"],
        vec!["budget", "set", "my-agent", "--clear", "rate"],
        vec!["budget", "set", "my-agent", "--dollars-per-run", "-1"],
        vec![
            "budget",
            "set",
            "my-agent",
            "--tokens-per-run",
            "5",
            "--clear",
            "tokens-per-run",
        ],
        vec![
            "budget",
            "set",
            "--selector",
            "team",
            "--tokens-per-run",
            "5",
        ],
        vec!["budget", "show", "my-agent", "--cursor", "run_x"],
        vec!["budget", "show", "--selector", "team=core", "--limit", "0"],
        vec![
            "budget",
            "show",
            "--selector",
            "team=core",
            "--limit",
            "1001",
        ],
        vec!["budget", "set"],
        vec!["budget", "show", "--cursor", "not-a-cursor"],
    ] {
        let run = hekma(&args);
        assert_eq!(run.code, Some(2), "{args:?}: {}", run.stderr);
    }
    // No match: success with a note.
    let run = hekma(&["budget", "show", "--selector", "team=nobody", "--json"]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(json(&run.stdout)["items"], serde_json::json!([]));
    // No target lists every Run (the listing read): none here, a note.
    let run = hekma(&["budget", "show"]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(run.stderr.contains("No Run to show"), "{}", run.stderr);
    let run = hekma(&[
        "budget",
        "set",
        "--selector",
        "team=nobody",
        "--tokens-per-run",
        "5",
        "--json",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(json(&run.stdout)["verb"], "budget");
    // The help says a limit set here belongs to the Run.
    let run = hekma(&["budget", "--help"]);
    assert!(run.success);
    for needle in [
        "belongs to the Run",
        "budget.* configuration or a Policy",
        "show",
        "set",
    ] {
        assert!(run.stdout.contains(needle), "{needle}: {}", run.stdout);
    }
    assert!(
        !state_dir.join("control.json").exists(),
        "no Service Host started"
    );
}

struct Cleanup<'a> {
    ctx: &'a std::path::Path,
    state: &'a std::path::Path,
    /// The agent whose Run the test opened — the one `agent stop` names.
    agent: &'a str,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        let _ = run_hekma_agent(
            &["agent", "stop", self.agent, "--timeout", "2"],
            self.ctx,
            self.state,
        );
        stop_host(self.state);
    }
}

#[test]
fn a_run_limit_says_it_is_run_scoped_and_a_fresh_run_carries_none_unix() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        // A detached agent dies with the command's job on Windows; the
        // refusals test above covers the exit codes there.
        return;
    }
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let _cleanup = Cleanup {
        ctx: &ctx.project_dir,
        state: state_dir,
        agent: "budgeted",
    };
    let manifest = ctx.project_dir.join("manifest");
    std::fs::create_dir_all(&manifest).unwrap();
    ManifestFixture::new("budgeted", &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("interaction")
        .write(&manifest);
    let run = hekma(&[
        "agent",
        "register",
        "budgeted",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "config", "set", "budgeted", "labels.team", "core"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&[
        "agent",
        "config",
        "set",
        "budgeted",
        "budget.tokens.cumulative",
        "7000000",
    ]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "start", "budgeted", "--detach"]);
    assert!(run.success, "{}", run.stderr);

    // A dry run plans and writes nothing.
    let run = hekma(&[
        "budget",
        "set",
        "budgeted",
        "--tokens-cumulative",
        "1000000",
        "--dry-run",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let doc = json(&run.stdout);
    assert_eq!(doc["dry_run"], true);
    assert_eq!(doc["results"][0]["outcome"], "would-set");
    let run = hekma(&["budget", "show", "budgeted", "--json"]);
    assert_eq!(
        json(&run.stdout)["items"][0]["resolution"]["sources"]["tokens_cumulative"],
        "instance"
    );

    // The human line says the limit is Run-scoped …
    let run = hekma(&[
        "budget",
        "set",
        "budgeted",
        "--tokens-cumulative",
        "1000000",
    ]);
    assert!(run.success, "{}", run.stderr);
    assert!(
        run.stdout.contains("tokens cumulative 1000000"),
        "{}",
        run.stdout
    );
    assert_eq!(
        run.stdout.matches("set on this Run only").count(),
        1,
        "the note is said once, after the rows: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("budget.* configuration or a Policy"),
        "{}",
        run.stdout
    );
    // … and so does --json.
    let run = hekma(&[
        "budget",
        "set",
        "budgeted",
        "--tokens-per-run",
        "900000",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let doc = json(&run.stdout);
    let result = &doc["results"][0];
    assert_eq!(result["run_scoped"], true);
    assert!(result["note"]
        .as_str()
        .unwrap()
        .contains("ends with the Run"));
    assert_eq!(
        result["limits"]["resolution"]["sources"]["tokens_cumulative"],
        "run"
    );
    let owner = result["run_id"].as_str().unwrap().to_string();
    // The Run-level limit outranks the configuration in the read.
    let run = hekma(&["budget", "show", &owner]);
    assert!(run.success, "{}", run.stderr);
    let row = run
        .stdout
        .lines()
        .find(|line| line.starts_with("tokens cumulative"))
        .unwrap_or_else(|| panic!("a tokens cumulative row: {}", run.stdout));
    assert!(
        row.contains("/ 1000000") && row.ends_with("run"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("SET ON THIS RUN"), "{}", run.stdout);
    // A child's cumulative ceiling is refused; a Selector set reaches both.
    let run = hekma(&[
        "run",
        "open",
        "--parent",
        "budgeted",
        "--label",
        "team=core",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let child = json(&run.stdout)["run"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();
    let run = hekma(&["budget", "set", &child, "--tokens-cumulative", "5"]);
    assert_eq!(run.code, Some(2), "{}", run.stderr);
    assert!(run.stderr.contains("child Run"), "{}", run.stderr);
    let run = hekma(&[
        "budget",
        "set",
        "--selector",
        "team=core",
        "--tokens-per-run",
        "800000",
        "--yes",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let doc = json(&run.stdout);
    assert_eq!(doc["matched"], 2);
    assert!(doc["results"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["run_scoped"] == true));
    let run = hekma(&[
        "budget",
        "show",
        "--selector",
        "team=core",
        "--limit",
        "1",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let page = json(&run.stdout);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    let cursor = page["next_cursor"].as_str().unwrap().to_string();
    let run = hekma(&[
        "budget",
        "show",
        "--selector",
        "team=core",
        "--cursor",
        &cursor,
        "--json",
    ]);
    let page = json(&run.stdout);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert!(page.get("next_cursor").is_none(), "{page}");
    // The label verb rides the same fan-out: one set act, `verb: label`.
    let run = hekma(&[
        "label",
        "set",
        "--selector",
        "team=core",
        "tier=gold",
        "--yes",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let doc = json(&run.stdout);
    assert_eq!(doc["verb"], "label");
    assert_eq!(doc["matched"], 2);

    // Stop and start: the fresh Run carries no Run-level limit; the
    // configuration's ceiling applies again.
    let run = hekma(&["agent", "stop", "budgeted", "--timeout", "5"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "start", "budgeted", "--detach"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["budget", "show", "budgeted", "--json"]);
    assert!(run.success, "{}", run.stderr);
    let item = &json(&run.stdout)["items"][0];
    assert_ne!(item["run"]["run_id"], owner.as_str(), "a new Run");
    assert_eq!(
        item["limits"],
        serde_json::json!({}),
        "no run_limits row survives"
    );
    assert_eq!(
        item["resolution"]["sources"]["tokens_cumulative"],
        "instance"
    );
    assert_eq!(item["resolution"]["tokens"]["cumulative"], 7_000_000);
    let run = hekma(&["budget", "show", "budgeted"]);
    assert!(
        run.stdout
            .lines()
            .any(|line| line.starts_with("SET ON THIS RUN") && line.ends_with("no Run-level limit")),
        "{}",
        run.stdout
    );
}

#[test]
fn a_selector_dry_run_plans_each_open_run_and_writes_nothing_unix() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        // A detached agent dies with the command's job on Windows; the
        // refusals test above covers the exit codes there.
        return;
    }
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let _cleanup = Cleanup {
        ctx: &ctx.project_dir,
        state: state_dir,
        agent: "planned",
    };
    let manifest = ctx.project_dir.join("manifest");
    std::fs::create_dir_all(&manifest).unwrap();
    ManifestFixture::new("planned", &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("interaction")
        .write(&manifest);
    let run = hekma(&[
        "agent",
        "register",
        "planned",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "config", "set", "planned", "labels.team", "core"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&[
        "agent",
        "config",
        "set",
        "planned",
        "budget.tokens.cumulative",
        "7000000",
    ]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "start", "planned", "--detach"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["budget", "show", "planned", "--json"]);
    assert!(run.success, "{}", run.stderr);
    let parent = json(&run.stdout)["items"][0]["run"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();

    // A second open Run under the same label: the dry run plans EACH open
    // Run through its own per-Run plan, not only the first.
    let run = hekma(&[
        "run",
        "open",
        "--parent",
        "planned",
        "--label",
        "team=core",
        "--json",
    ]);
    assert!(run.success, "{}", run.stderr);
    let child = json(&run.stdout)["run"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();

    // A Selector's dry run plans both open Runs on the read-only engine
    // (the per-Run plan closure): the parent's row plans, and the child's
    // cumulative ceiling is refused in its own row.
    let run = hekma(&[
        "budget",
        "set",
        "--selector",
        "team=core",
        "--tokens-cumulative",
        "1000000",
        "--dry-run",
        "--json",
    ]);
    assert_eq!(run.code, Some(2), "{}", run.stderr);
    let doc = json(&run.stdout);
    assert_eq!(doc["dry_run"], true);
    assert_eq!(doc["matched"], 2, "exactly the two open Runs: {doc}");
    let rows = doc["results"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "one row per matched Run: {doc}");
    let planned: std::collections::BTreeSet<&str> = rows
        .iter()
        .map(|row| row["run_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        planned,
        std::collections::BTreeSet::from([parent.as_str(), child.as_str()]),
        "each open Run has its own row: {doc}"
    );
    let row_of = |run_id: &str| {
        rows.iter()
            .find(|row| row["run_id"] == run_id)
            .unwrap_or_else(|| panic!("no row for {run_id}: {doc}"))
    };
    let result = row_of(&parent);
    assert_eq!(result["outcome"], "would-set", "{result}");
    assert_eq!(result["run_scoped"], true);
    assert!(result["note"]
        .as_str()
        .unwrap()
        .contains("ends with the Run"));
    assert_eq!(
        result["limits"]["resolution"]["sources"]["tokens_cumulative"], "run",
        "the planned row resolves from the Run: {result}"
    );
    let refused = row_of(&child);
    assert_eq!(refused["outcome"], "refused", "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("child Run"),
        "{refused}"
    );

    // Nothing was written: both Runs' ceilings still resolve from the
    // instance's own configuration and no run_limits row exists.
    let run = hekma(&["budget", "show", "--selector", "team=core", "--json"]);
    assert!(run.success, "{}", run.stderr);
    let shown = json(&run.stdout);
    let items = shown["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "both open Runs: {items:?}");
    for item in items {
        assert_eq!(
            item["limits"],
            serde_json::json!({}),
            "no run_limits row was written by the dry run: {item}"
        );
        assert_eq!(
            item["resolution"]["sources"]["tokens_cumulative"],
            "instance"
        );
    }
}

#[test]
fn a_lowering_below_the_usage_is_shown_first_and_a_script_proceeds_unix() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        // A detached agent dies with the command's job on Windows; the
        // decision and the message are unit-tested in the CLI.
        return;
    }
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let _cleanup = Cleanup {
        ctx: &ctx.project_dir,
        state: state_dir,
        agent: "capped",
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
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "config", "set", "capped", "labels.team", "capped"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "start", "capped", "--detach"]);
    assert!(run.success, "{}", run.stderr);
    let run_id = seed_usage(state_dir, "capped", 300);

    // Cites int-9er2nz#ac4: a dry run of the lowering asks nothing and
    // warns nothing; its own line says what would breach.
    let run = hekma(&[
        "budget",
        "set",
        "capped",
        "--tokens-per-run",
        "100",
        "--breach-action",
        "warn",
        "--dry-run",
    ]);
    assert!(run.success, "{}", run.stderr);
    assert!(run.stdout.contains("would breach"), "{}", run.stdout);
    assert!(!run.stderr.contains("breaches at once"), "{}", run.stderr);
    assert!(!run.stderr.contains("Continue?"), "{}", run.stderr);

    // Cites int-9er2nz#ac1, int-9er2nz#ac7: no terminal (the test's stdin
    // is not one) — the warning names the Run, its agent, the dimension
    // and scope, the usage against the new ceiling and the Breach Action's
    // effect on the next call, then the change goes ahead.
    let run = hekma(&[
        "budget",
        "set",
        "capped",
        "--tokens-per-run",
        "100",
        "--breach-action",
        "warn",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for needle in [
        "This change breaches at once",
        run_id.as_str(),
        "(agent capped)",
        "tokens per-run",
        "300 used against the new ceiling 100",
        "Breach Action warn",
        "the next call is served, with a warning",
        "no terminal to confirm on",
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", run.stderr);
    }
    assert!(!run.stderr.contains("Continue?"), "{}", run.stderr);
    assert!(
        run.stdout.contains("breach: tokens per-run"),
        "{}",
        run.stdout
    );
    let run = hekma(&["budget", "show", "capped", "--json"]);
    let item = &json(&run.stdout)["items"][0];
    assert_eq!(
        item["limits"]["token_per_run"], 100,
        "the change was written: {item}"
    );
    assert_eq!(item["latched"][0]["action"], "warn", "it breached: {item}");

    // Cites int-9er2nz#ac2: --yes still warns on stderr, asks nothing and
    // says nothing about a terminal.
    let run = hekma(&[
        "budget",
        "set",
        &run_id,
        "--tokens-per-run",
        "50",
        "--breach-action",
        "pause",
        "--yes",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for needle in [
        "This change breaches at once",
        "300 used against the new ceiling 50",
        "Breach Action pause",
        "the next call is parked",
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", run.stderr);
    }
    assert!(!run.stderr.contains("Continue?"), "{}", run.stderr);
    assert!(!run.stderr.contains("no terminal"), "{}", run.stderr);

    // Cites int-9er2nz#ac3: a raise above the usage and a lowering that
    // stays above it warn nothing.
    for tokens in ["1000000", "500000"] {
        let run = hekma(&["budget", "set", "capped", "--tokens-per-run", tokens]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        assert!(!run.stderr.contains("breaches at once"), "{}", run.stderr);
        assert!(!run.stderr.contains("Continue?"), "{}", run.stderr);
    }
    let run = hekma(&["budget", "set", "capped", "--clear", "tokens-per-run"]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(!run.stderr.contains("breaches at once"), "{}", run.stderr);

    // Cites int-9er2nz#ac1: over a Selector the same — the one matched Run
    // that would breach is shown, and with no terminal the change goes
    // ahead.
    let run = hekma(&[
        "budget",
        "set",
        "--selector",
        "team=capped",
        "--tokens-per-run",
        "200",
        "--breach-action",
        "warn",
        "--json",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for needle in [
        "This change breaches at once",
        run_id.as_str(),
        "300 used against the new ceiling 200",
        "no terminal to confirm on",
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", run.stderr);
    }
    let doc = json(&run.stdout);
    assert_eq!(doc["matched"], 1, "{doc}");
    assert_eq!(doc["results"][0]["limits"]["limits"]["token_per_run"], 200);
}
