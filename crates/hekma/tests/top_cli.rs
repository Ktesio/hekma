//! `hekma top` against a real Service Host: the data thread finds the host
//! through `control.json`, follows its event stream, shows a paused agent
//! as `‖ paused` within 2 s of the pause, and falls back to the state
//! directory when the host goes away. The frames are drawn without a
//! terminal (the view is a pure function of the model), so the test reads
//! exactly what the screen would show.

#![cfg(feature = "top")]

mod helpers;

use std::time::{Duration, Instant};

use hekma::top::headless::Headless;
use hekma_conformance::test_support::ManifestFixture;
use helpers::{run_hekma_agent, stop_host, TestContext};

/// Stops the agent and the host when dropped, so a failed assertion never
/// leaves a lingering process behind.
struct Cleanup<'a> {
    ctx: &'a std::path::Path,
    state: &'a std::path::Path,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        let _ = run_hekma_agent(
            &["agent", "stop", "watched", "--timeout", "2"],
            self.ctx,
            self.state,
        );
        stop_host(self.state);
    }
}

#[test]
fn top_follows_a_live_host_and_shows_a_pause_within_two_seconds_unix() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        // A detached agent dies with the command's job on Windows.
        return;
    }
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);
    let _cleanup = Cleanup {
        ctx: &ctx.project_dir,
        state: state_dir,
    };

    // Before any host: top reads the state directory, read-only, and
    // starts nothing.
    let mut top = Headless::start(state_dir.to_path_buf(), 120, 32).unwrap();
    let (found, frame) = top.wait_for("No Agent Instances registered yet", Duration::from_secs(10));
    assert!(found, "{frame}");
    assert!(frame.contains("no Service Host"), "{frame}");
    assert!(
        !state_dir.join("control.json").exists(),
        "top never starts a Service Host"
    );

    let manifest = ctx.project_dir.join("watched");
    std::fs::create_dir_all(&manifest).unwrap();
    ManifestFixture::new("watched", &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("pause")
        .guaranteed_on_all_oses("interaction")
        .write(&manifest);
    let run = hekma(&[
        "agent",
        "register",
        "watched",
        "--manifest",
        manifest.to_str().unwrap(),
    ]);
    assert!(run.success, "{}", run.stderr);
    let run = hekma(&["agent", "start", "watched", "--detach"]);
    assert!(run.success, "{}", run.stderr);

    // The host appeared: top moves to it and follows its stream.
    let (found, frame) = top.wait_for("● live", Duration::from_secs(15));
    assert!(found, "{frame}");
    let (found, frame) = top.wait_for("watched", Duration::from_secs(10));
    assert!(found, "the agent's Run is on the board:\n{frame}");

    top.tab(2);
    let (found, frame) = top.wait_for("● running", Duration::from_secs(10));
    assert!(found, "{frame}");

    let run = hekma(&["agent", "pause", "watched"]);
    assert!(run.success, "{}", run.stderr);
    let paused_at = Instant::now();
    let (found, frame) = top.wait_for("‖ paused", Duration::from_secs(2));
    assert!(
        found,
        "a paused agent shows as paused within 2 s (took {:?}):\n{frame}",
        paused_at.elapsed()
    );

    // The host goes away: top says so and reads the state directory again.
    let run = hekma(&["agent", "stop", "watched", "--timeout", "2"]);
    assert!(run.success, "{}", run.stderr);
    stop_host(state_dir);
    let (found, frame) = top.wait_for("no Service Host", Duration::from_secs(15));
    assert!(found, "{frame}");
    let (found, frame) = top.wait_for("■ stopped", Duration::from_secs(10));
    assert!(found, "the state read shows the stopped agent:\n{frame}");
}
