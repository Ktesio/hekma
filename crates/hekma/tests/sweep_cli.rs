//! Integration tests for `hekma run sweep` and the `going-silent` Anomaly in
//! `hekma ps` and `hekma run show`: the read starts nothing and shows the
//! defaults (15 and 60 minutes, scope `wire`); a change routes through the
//! auto-started Service Host and says when it applies; a value that makes no
//! sense is a usage error (exit 2); a silent Run lists its Anomaly and when
//! it ends.
//!
//! Every OS: no agent process; every HTTP call is the CLI's own, bounded.

mod helpers;

use std::path::Path;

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

#[test]
fn the_read_starts_nothing_and_shows_the_defaults() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&["run", "sweep"]);
    assert!(run.success, "{}", both(&run));
    for line in [
        "IDLE WINDOW     900 s (15 minutes)",
        "SILENT WINDOW   3600 s (1 hour)",
        "SCOPE           wire (wire Runs only",
        "SWEEP INTERVAL  5 s",
        "LAST CHANGED    never (these are the defaults)",
    ] {
        assert!(run.stdout.contains(line), "{line}: {}", run.stdout);
    }
    assert!(!run.stdout.contains("applies at the next sweep tick"));
    let shown = json(&hekma(&["run", "sweep", "--json"]));
    assert_eq!(shown["wire_inactivity_secs"], 900, "{shown}");
    assert_eq!(shown["silent_window_secs"], 3600, "{shown}");
    assert_eq!(shown["sweep_scope"], "wire", "{shown}");
    assert!(host_pid(state_dir).is_none(), "a read started a host");

    // Values clap refuses never reach a host.
    for bad in [
        ["--idle-secs", "0"],
        ["--silent-secs", "2592001"],
        ["--idle-secs", "ten"],
        ["--scope", "children"],
    ] {
        let run = hekma(&["run", "sweep", bad[0], bad[1]]);
        assert_eq!(run.code, Some(2), "{bad:?}: {}", both(&run));
    }
    assert!(
        host_pid(state_dir).is_none(),
        "a refused change started a host"
    );
}

#[test]
fn a_change_goes_through_the_host_says_when_it_applies_and_the_engine_refuses_a_window_below_the_interval(
) {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&[
        "run",
        "sweep",
        "--scope",
        "wire-and-children",
        "--idle-secs",
        "1800",
    ]);
    assert!(run.success, "{}", both(&run));
    assert!(
        run.stdout.contains("IDLE WINDOW     1800 s (30 minutes)")
            && run.stdout.contains("SCOPE           wire-and-children")
            && run
                .stdout
                .contains("applies at the next sweep tick (within 5 seconds)"),
        "{}",
        run.stdout
    );
    let shown = json(&hekma(&["run", "sweep", "--json"]));
    assert_eq!(shown["wire_inactivity_secs"], 1800, "{shown}");
    assert_eq!(
        shown["silent_window_secs"], 3600,
        "an unnamed window is kept"
    );
    assert_eq!(shown["sweep_scope"], "wire-and-children", "{shown}");
    assert!(shown["updated_at"].is_string(), "{shown}");

    // Between 1 second (clap) and the 5-second interval: the engine's own
    // refusal, a usage error naming the bound; nothing changed.
    let run = hekma(&["run", "sweep", "--silent-secs", "4"]);
    assert_eq!(run.code, Some(2), "{}", both(&run));
    assert!(both(&run).contains("between 5 seconds"), "{}", both(&run));
    let shown = json(&hekma(&["run", "sweep", "--json"]));
    assert_eq!(shown["silent_window_secs"], 3600, "{shown}");
}

#[test]
fn a_silent_run_shows_its_going_silent_flag_and_when_it_ends() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    {
        let conn = rusqlite::Connection::open(state_dir.join("state.db")).unwrap();
        conn.execute(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at, last_activity_at) \
             VALUES ('run_QUIET', 'wire', 1, 'silent', 'going-silent', 0, \
             '2026-12-01T09:00:00Z', '2026-12-01T10:00:00Z', '2026-12-01T09:40:00Z')",
            [],
        )
        .unwrap();
    }
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Ends at the silent marking plus the 60-minute window.
    let run = hekma(&["ps"]);
    assert!(run.success, "{}", both(&run));
    assert!(run.stdout.contains("going-silent"), "{}", both(&run));
    assert!(
        run.stderr
            .contains("run_QUIET is silent and ends at 2026-12-01T11:00:00Z"),
        "{}",
        both(&run)
    );
    let listed = json(&hekma(&["ps", "--json"]));
    let row = &listed["items"][0];
    assert_eq!(row["silent_ends_at"], "2026-12-01T11:00:00Z", "{listed}");
    assert_eq!(row["anomalies"][0], "going-silent", "{listed}");

    let run = hekma(&["run", "show", "run_QUIET"]);
    assert!(run.success, "{}", both(&run));
    assert!(
        run.stdout.lines().any(|line| line.starts_with("ENDS")
            && line.ends_with("  2026-12-01T11:00:00Z unless it shows activity first")),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("going-silent"), "{}", run.stdout);
    let shown = json(&hekma(&["run", "show", "run_QUIET", "--json"]));
    assert_eq!(
        shown["run"]["silent_ends_at"], "2026-12-01T11:00:00Z",
        "{shown}"
    );
    assert!(host_pid(state_dir).is_none(), "reads started a host");
}
