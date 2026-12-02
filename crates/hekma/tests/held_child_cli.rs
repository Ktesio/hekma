//! `hekma agent resume <run id>` on a child Run that has a wire path and is
//! held only because its parent is paused: the same refusal a child with no
//! wire path gets (exit 4, naming the parent), never "Resumed Run … releases
//! its model calls" over a Run that stays held.
//!
//! Every OS: the Runs are seeded as rows (no agent process); every HTTP call
//! is the CLI's own, bounded.

mod helpers;

use std::path::Path;

use helpers::{run_hekma_agent, stop_host, KtRun, TestContext};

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

#[test]
fn a_wire_child_held_by_its_paused_parent_is_refused_on_resume_naming_the_parent() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    drop(hekma_engine::Engine::open(Some(state_dir.to_path_buf())).unwrap());
    {
        let conn = rusqlite::Connection::open(state_dir.join("state.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at) \
             VALUES ('run_01JZ6Q9G3S8V2X7K4M1N5P0R2T', 'supervised', 0, 'held', '', 1, 't', 't'); \
             INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             parent_run_id, process_owner, created_at, updated_at) \
             VALUES ('run_01JZ6Q9G3S8V2X7K4M1N5P0R2V', 'announced', 1, 'held', '', 'run_01JZ6Q9G3S8V2X7K4M1N5P0R2T', 0, 't', 't');",
        )
        .unwrap();
    }
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    let run = hekma(&["agent", "resume", "run_01JZ6Q9G3S8V2X7K4M1N5P0R2V"]);
    assert_eq!(run.code, Some(4), "{}", both(&run));
    assert!(
        run.stderr
            .contains("parent Run `run_01JZ6Q9G3S8V2X7K4M1N5P0R2T`")
            && run.stderr.contains("parent-paused"),
        "{}",
        both(&run)
    );
    assert!(
        !both(&run).contains("Resumed") && !both(&run).contains("releases"),
        "{}",
        both(&run)
    );
    // The dry run plans the same refusal.
    let run = hekma(&[
        "agent",
        "resume",
        "run_01JZ6Q9G3S8V2X7K4M1N5P0R2V",
        "--dry-run",
    ]);
    assert!(
        run.stdout.contains("would refuse (verb-unavailable)"),
        "{}",
        both(&run)
    );
    // The Run is untouched.
    let run = hekma(&["run", "show", "run_01JZ6Q9G3S8V2X7K4M1N5P0R2V", "--json"]);
    let shown: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(shown["run"]["status"], "held", "{shown}");
}
