//! Integration tests for `hekma policy` (story 21-3): the refusals map to
//! the documented exit codes on every OS with no agent process and no
//! stdin read, and a full create → change → dry-run → delete round trip
//! runs through the local Service Host (the 21-9 label harness pattern),
//! including the default Policy's Rate table and its reserved shape. A
//! Policy write that breaches a matched Run at once is shown first: with no
//! terminal the warning goes to stderr and the write proceeds.

mod helpers;

use hekma_conformance::test_support::ManifestFixture;
use helpers::{run_hekma_agent, seed_usage, stop_host, TestContext};

fn json(stdout: &str) -> serde_json::Value {
    serde_json::from_str(stdout).unwrap_or_else(|err| panic!("{err}: {stdout}"))
}

#[test]
fn policy_refusals_map_to_the_documented_exit_codes() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // 3 — no Policy is named (read-only: no Service Host starts).
    let run = hekma(&["policy", "show", "ghost"]);
    assert_eq!(run.code, Some(3), "stderr: {}", run.stderr);
    assert!(run.stderr.contains("ghost"), "{}", run.stderr);
    assert!(
        !state_dir.join("control.json").exists(),
        "a refused read starts no Service Host"
    );

    // 2 — malformed requests, refused before anything is written.
    for args in [
        vec!["policy", "create", "Bad-Name", "--selector", "team=core"],
        vec!["policy", "create", "ok-name"],
        vec!["policy", "create", "ok-name", "--selector", "team"],
        vec![
            "policy",
            "create",
            "ok-name",
            "--selector",
            "team=core",
            "--breach-action",
            "zap",
        ],
        // An unknown --clear field is a typo, not a silent no-op.
        vec!["policy", "change", "default", "--clear", "tokens-per-rn"],
        // A flat Rate belongs to a named Policy; the default's table is
        // edited through --rate-for (a flat rate on it would never apply).
        vec![
            "policy",
            "change",
            "default",
            "--rate-input",
            "1",
            "--rate-output",
            "2",
        ],
    ] {
        let run = hekma(&args);
        assert_eq!(run.code, Some(2), "{args:?} stderr: {}", run.stderr);
    }
    // A routed WRITE to an unknown name still exits 3 (through the host).
    let run = hekma(&["policy", "change", "ghost", "--breach-action", "stop"]);
    assert_eq!(run.code, Some(3), "stderr: {}", run.stderr);
    let run = hekma(&["policy", "delete", "ghost"]);
    assert_eq!(run.code, Some(3), "stderr: {}", run.stderr);

    // --help names the verbs.
    let run = hekma(&["policy", "--help"]);
    assert!(run.success);
    for verb in ["list", "show", "create", "change", "delete"] {
        assert!(run.stdout.contains(verb), "{}", run.stdout);
    }
}

#[test]
fn a_policy_round_trip_through_the_service_host() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // The seeded default Policy: warn, off, no ceilings, an empty Rate
    // table — readable read-only, before any host exists.
    let run = hekma(&["policy", "show", "default", "--json"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let document = json(&run.stdout);
    assert_eq!(document["policy"]["limits"]["breach_action"], "warn");
    assert!(
        !state_dir.join("control.json").exists(),
        "a read starts no host"
    );

    // Create (routed through the auto-started host): the dry run first.
    let run = hekma(&[
        "policy",
        "create",
        "nightly",
        "--selector",
        "team=research,env=prod",
        "--tokens-per-run",
        "2000000",
        "--dollars-per-run",
        "25",
        "--breach-action",
        "pause",
        "--dry-run",
        "--json",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    let document = json(&run.stdout);
    assert_eq!(document["dry_run"], true);
    assert_eq!(document["matched"], 0);
    // Nothing was written.
    let run = hekma(&["policy", "show", "nightly"]);
    assert_eq!(run.code, Some(3), "the dry run wrote nothing");

    // The real create.
    let run = hekma(&[
        "policy",
        "create",
        "nightly",
        "--selector",
        "team=research,env=prod",
        "--tokens-per-run",
        "2000000",
        "--dollars-per-run",
        "25",
        "--breach-action",
        "pause",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    assert!(run.stdout.contains("created"), "{}", run.stdout);
    let run = hekma(&["policy", "show", "nightly", "--json"]);
    let document = json(&run.stdout);
    assert_eq!(document["policy"]["selector"], "team=research,env=prod");
    assert_eq!(document["policy"]["limits"]["tokens_per_run"], 2_000_000);
    assert_eq!(
        document["policy"]["limits"]["dollars_per_run_micros"],
        25_000_000
    );
    assert_eq!(document["policy"]["limits"]["breach_action"], "pause");

    // list names both.
    let run = hekma(&["policy", "list", "--json"]);
    let document = json(&run.stdout);
    let names: Vec<&str> = document["policies"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["name"].as_str())
        .collect();
    assert!(
        names.contains(&"default") && names.contains(&"nightly"),
        "{names:?}"
    );

    // Duplicate create: 2 with the policy-exists code.
    let run = hekma(&["policy", "create", "nightly", "--selector", "team=research"]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stderr.contains("already exists"), "{}", run.stderr);

    // Change: raise the ceiling, clear the dollar cap.
    let run = hekma(&[
        "policy",
        "change",
        "nightly",
        "--tokens-per-run",
        "5000000",
        "--clear",
        "dollars-per-run",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    let run = hekma(&["policy", "show", "nightly", "--json"]);
    let document = json(&run.stdout);
    assert_eq!(document["policy"]["limits"]["tokens_per_run"], 5_000_000);
    assert_eq!(
        document["policy"]["limits"]["dollars_per_run_micros"],
        serde_json::Value::Null
    );

    // The default Policy's reserved shape.
    let run = hekma(&["policy", "delete", "default"]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stderr.contains("cannot be deleted"), "{}", run.stderr);
    let run = hekma(&["policy", "change", "default", "--selector", "team=core"]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(
        run.stderr.contains("cannot carry a Selector"),
        "{}",
        run.stderr
    );

    // The default's Rate table: add, read, clear.
    let run = hekma(&[
        "policy",
        "change",
        "default",
        "--rate-for",
        "gpt-demo",
        "--rate-input",
        "2.00",
        "--rate-output",
        "8.00",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    let run = hekma(&["policy", "show", "default", "--json"]);
    let document = json(&run.stdout);
    assert_eq!(
        document["policy"]["rates"]["gpt-demo"]["input_micros_per_1m"],
        2_000_000
    );
    assert_eq!(
        document["policy"]["rates"]["gpt-demo"]["output_micros_per_1m"],
        8_000_000
    );
    let run = hekma(&["policy", "change", "default", "--clear", "rate:gpt-demo"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let run = hekma(&["policy", "show", "default", "--json"]);
    let document = json(&run.stdout);
    let rates = document["policy"]["rates"].as_object();
    assert!(
        rates.is_none_or(|table| table.is_empty()),
        "the entry was removed: {rates:?}"
    );

    // Delete the named Policy; the default stays.
    let run = hekma(&["policy", "delete", "nightly"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let run = hekma(&["policy", "show", "nightly"]);
    assert_eq!(run.code, Some(3), "deleted");
    let run = hekma(&["policy", "show", "default"]);
    assert!(run.success, "the default survives every delete");
}

#[test]
fn the_human_list_and_show_render_the_table_and_its_rates() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&[
        "policy",
        "create",
        "nightly",
        "--selector",
        "team=research,env=prod",
        "--tokens-per-run",
        "2000000",
        "--dollars-cumulative",
        "40",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);

    // The human list prints one line per Policy, the default included —
    // not only the --json document.
    let run = hekma(&["policy", "list"]);
    assert!(run.success, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains("default  (every Run)"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("nightly  team=research,env=prod"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("tokens/run 2000000"), "{}", run.stdout);
    assert!(
        run.stdout.contains("est. $40.00 cumulative"),
        "{}",
        run.stdout
    );

    // The default's Rate table, cached column included, round-trips; the
    // human show names each model's rate on its own card line.
    let run = hekma(&[
        "policy",
        "change",
        "default",
        "--rate-for",
        "gpt-demo",
        "--rate-input",
        "2.00",
        "--rate-output",
        "8.00",
        "--rate-cached",
        "1.00",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    let run = hekma(&["policy", "show", "default", "--json"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let document = json(&run.stdout);
    assert_eq!(
        document["policy"]["rates"]["gpt-demo"]["cached_micros_per_1m"],
        1_000_000
    );
    let run = hekma(&["policy", "show", "default"]);
    assert!(run.success, "stderr: {}", run.stderr);
    assert!(
        run.stdout
            .lines()
            .any(|line| line.starts_with("RATE gpt-demo")
                && line
                    .ends_with("  $2.00 in / $8.00 out / $1.00 cached per 1M tokens (estimated)")),
        "{}",
        run.stdout
    );

    // The named Policy's human show carries its limits, no rates section.
    let run = hekma(&["policy", "show", "nightly"]);
    assert!(run.success, "stderr: {}", run.stderr);
    assert!(
        run.stdout
            .lines()
            .any(|line| line.starts_with("TOKENS PER RUN") && line.ends_with("  2000000")),
        "{}",
        run.stdout
    );
    assert!(!run.stdout.contains("RATE"), "{}", run.stdout);
}

#[test]
fn change_and_delete_dry_runs_write_nothing_and_say_so() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&[
        "policy",
        "create",
        "nightly",
        "--selector",
        "team=research",
        "--tokens-per-run",
        "2000000",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);

    // A change dry run resolves read-only and reports what it WOULD do.
    let run = hekma(&[
        "policy",
        "change",
        "nightly",
        "--tokens-per-run",
        "9000000",
        "--breach-action",
        "stop",
        "--dry-run",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains("would change Policy `nightly`"),
        "{}",
        run.stdout
    );
    let run = hekma(&["policy", "show", "nightly", "--json"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let document = json(&run.stdout);
    assert_eq!(document["policy"]["limits"]["tokens_per_run"], 2_000_000);
    assert_eq!(
        document["policy"]["limits"]["breach_action"],
        serde_json::Value::Null
    );

    // A delete dry run re-resolves without deleting.
    let run = hekma(&["policy", "delete", "nightly", "--dry-run"]);
    assert!(run.success, "stderr: {}", run.stderr);
    assert!(
        run.stdout.contains("would delete Policy `nightly`"),
        "{}",
        run.stdout
    );
    let run = hekma(&["policy", "show", "nightly"]);
    assert!(run.success, "the dry run deleted nothing");

    // The real delete still works after both dry runs.
    let run = hekma(&["policy", "delete", "nightly"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let run = hekma(&["policy", "show", "nightly"]);
    assert_eq!(run.code, Some(3), "deleted for real");
}

#[test]
fn a_policy_takes_every_scent_check_mode_and_refuses_an_unknown_one() {
    // Story 22-3: `--scent-check off|shadow|enforce` on create and change
    // (no more scent-unavailable); an unknown mode is a usage error (2)
    // before any host starts; `--clear scent-check` removes it.
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&[
        "policy",
        "create",
        "scenty",
        "--selector",
        "team=core",
        "--scent-check",
        "loud",
    ]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stderr.contains("--scent-check"), "{}", run.stderr);

    let run = hekma(&[
        "policy",
        "create",
        "scenty",
        "--selector",
        "team=core",
        "--scent-check",
        "shadow",
    ]);
    assert!(run.success, "stderr: {}", run.stderr);
    for mode in ["enforce", "off", "shadow"] {
        let run = hekma(&["policy", "change", "scenty", "--scent-check", mode]);
        assert!(run.success, "{mode}: {}", run.stderr);
        let show = hekma(&["policy", "show", "scenty", "--json"]);
        assert!(show.success, "stderr: {}", show.stderr);
        assert_eq!(
            json(&show.stdout)["policy"]["limits"]["scent_check"],
            mode,
            "{}",
            show.stdout
        );
    }
    let run = hekma(&["policy", "change", "scenty", "--clear", "scent-check"]);
    assert!(run.success, "stderr: {}", run.stderr);
    let show = hekma(&["policy", "show", "scenty", "--json"]);
    assert!(json(&show.stdout)["policy"]["limits"]
        .get("scent_check")
        .is_none());
}

struct Cleanup<'a> {
    ctx: &'a std::path::Path,
    state: &'a std::path::Path,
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
fn a_policy_that_breaches_at_once_is_shown_first_and_a_script_proceeds_unix() {
    if hekma_conformance::test_support::current_os_key() == "windows" {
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
        agent: "governed",
    };
    let manifest = ctx.project_dir.join("manifest");
    std::fs::create_dir_all(&manifest).unwrap();
    ManifestFixture::new("governed", &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("interaction")
        .write(&manifest);
    let run = hekma(&[
        "agent",
        "register",
        "governed",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "config", "set", "governed", "labels.team", "gov"]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "start", "governed", "--detach"]);
    assert!(run.success, "{}", run.stderr);
    let run_id = seed_usage(state_dir, "governed", 300);

    // Cites int-9er2nz#ac4: the dry run asks and warns nothing.
    let create = [
        "policy",
        "create",
        "tight",
        "--selector",
        "team=gov",
        "--tokens-per-run",
        "100",
        "--breach-action",
        "warn",
    ];
    let mut dry = create.to_vec();
    dry.push("--dry-run");
    let run = hekma(&dry);
    assert!(run.success, "{}", run.stderr);
    assert!(run.stdout.contains("would create"), "{}", run.stdout);
    assert!(
        run.stdout.contains(&format!(
            "Run {run_id} (agent governed) would breach at once: tokens per-run at 300 \
             (ceiling 100, warn)"
        )),
        "{}",
        run.stdout
    );
    assert!(!run.stderr.contains("breaches at once"), "{}", run.stderr);
    dry.push("--json");
    let run = hekma(&dry);
    assert!(run.success, "{}", run.stderr);
    let breaches = &json(&run.stdout)["breaches"];
    assert_eq!(breaches[0]["run_id"], run_id.as_str(), "{breaches}");
    assert_eq!(breaches[0]["fired"][0]["observed"], 300, "{breaches}");
    assert!(!run.stderr.contains("Continue?"), "{}", run.stderr);

    // Cites int-9er2nz#ac5, int-9er2nz#ac1: the create breaches the matched
    // Run at once — shown on stderr, and with no terminal it goes ahead.
    let run = hekma(&create);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for needle in [
        "This change breaches at once",
        run_id.as_str(),
        "(agent governed)",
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
        run.stdout.contains("created Policy `tight`"),
        "{}",
        run.stdout
    );
    let run = hekma(&["policy", "show", "tight", "--json"]);
    assert_eq!(json(&run.stdout)["policy"]["limits"]["tokens_per_run"], 100);
    // The write breached as the warning said: the Run carries the latch.
    let run = hekma(&["budget", "show", "governed", "--json"]);
    let latched = &json(&run.stdout)["items"][0]["latched"];
    assert_eq!(latched[0]["action"], "warn", "{latched}");

    // Cites int-9er2nz#ac3: a raise warns nothing.
    let run = hekma(&["policy", "change", "tight", "--tokens-per-run", "1000000"]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(!run.stderr.contains("breaches at once"), "{}", run.stderr);

    // Cites int-9er2nz#ac2, int-9er2nz#ac5: a change with --yes warns on
    // stderr and asks nothing.
    let run = hekma(&[
        "policy",
        "change",
        "tight",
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
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", run.stderr);
    }
    assert!(!run.stderr.contains("Continue?"), "{}", run.stderr);
    assert!(!run.stderr.contains("no terminal"), "{}", run.stderr);

    // Cites int-9er2nz#ac5: a delete can breach at once too — the Run
    // falls to the default Policy's lower ceiling. Its dry run names it;
    // the delete itself is shown first and, with no terminal, goes ahead.
    let run = hekma(&[
        "policy",
        "change",
        "default",
        "--tokens-per-run",
        "100",
        "--yes",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(
        !run.stderr.contains("breaches at once"),
        "the Run still resolves the tighter Policy: {}",
        run.stderr
    );
    let run = hekma(&["policy", "delete", "tight", "--dry-run"]);
    assert!(run.success, "{}", run.stderr);
    assert!(
        run.stdout.contains(&format!(
            "Run {run_id} (agent governed) would breach at once: tokens per-run at 300 \
             (ceiling 100, warn)"
        )),
        "{}",
        run.stdout
    );
    assert!(!run.stderr.contains("breaches at once"), "{}", run.stderr);
    let run = hekma(&["policy", "delete", "tight"]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    for needle in [
        "This change breaches at once",
        "300 used against the new ceiling 100",
        "Breach Action warn",
        "no terminal to confirm on",
    ] {
        assert!(run.stderr.contains(needle), "{needle}: {}", run.stderr);
    }
    assert!(
        run.stdout.contains("deleted Policy `tight`"),
        "{}",
        run.stdout
    );
}
