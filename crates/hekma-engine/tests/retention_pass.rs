//! The retention pass belongs to the engine, not to the metering proxy: an
//! engine whose proxy is off still compacts the ended Runs past the Run
//! window and deletes the calls files past the calls window, once at start
//! (and then daily). A window changed while an engine runs waits for the
//! next pass: the next start here.

use std::path::Path;
use std::time::{Duration, Instant};

use hekma_engine::{Engine, EngineOptions, MeteringProxyOptions, RetentionChange};
use tempfile::TempDir;

fn no_proxy() -> EngineOptions {
    EngineOptions {
        metering_proxy: MeteringProxyOptions {
            enabled: false,
            ..MeteringProxyOptions::default()
        },
        ..EngineOptions::default()
    }
}

/// An ended Run, `ended` as its end instant, with a one-row rollup.
fn seed_ended(state: &Path, run_id: &str, ended: &str) {
    let conn = rusqlite::Connection::open(state.join("state.db")).unwrap();
    conn.execute(
        "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
         process_owner, end_cause, created_at, updated_at, ended_at) \
         VALUES (?1, 'announced', 0, 'ended', '', 0, 'closed', ?2, ?2, ?2)",
        rusqlite::params![run_id, ended],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO usage_rollup_run (run_id, events, input_tokens, output_tokens, \
         cached_tokens, cached_unknown, cost_micros) VALUES (?1, 1, 7, 3, 0, 0, 100)",
        [run_id],
    )
    .unwrap();
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < deadline, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn an_engine_with_no_proxy_still_compacts_and_deletes_at_start() {
    let state = TempDir::new().unwrap();
    drop(Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap());
    seed_ended(state.path(), "run_OLD", "2020-01-01T00:00:00Z");
    let calls = state.path().join("calls");
    std::fs::create_dir_all(&calls).unwrap();
    drop(rusqlite::Connection::open(calls.join("2020-01-01.db")).unwrap());

    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap();
    assert!(engine.metering_proxy().is_none(), "the proxy is off");
    wait_for("the Run is compacted", || {
        engine
            .blocking()
            .compacted_run("run_OLD")
            .unwrap()
            .is_some()
    });
    wait_for("the old calls file is deleted", || {
        !calls.join("2020-01-01.db").exists()
    });
    let view = engine.blocking().retention().unwrap();
    assert!(view.compaction.runs_compacted >= 1, "{view:?}");
    assert!(view.compaction.segments_dropped >= 1, "{view:?}");
}

#[test]
fn a_changed_window_waits_for_the_next_pass() {
    let state = TempDir::new().unwrap();
    let now = hekma_engine::now_unix_secs();
    let hundred_days_ago = hekma_engine::ended_run_cutoff(now, 100);
    let thirty_days_ago = hekma_engine::ended_run_cutoff(now, 30);
    // A 90-day Run window from the start: the 100-day-old Run is past it,
    // the 30-day-old one is inside it.
    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap();
    engine
        .blocking()
        .set_retention(RetentionChange {
            run_retention_days: Some(90),
            calls_retention_days: None,
        })
        .unwrap();
    drop(engine);
    seed_ended(state.path(), "run_100D", &hundred_days_ago);
    seed_ended(state.path(), "run_30D", &thirty_days_ago);

    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap();
    // The pass records its totals only when it has finished, so once the
    // 100-day-old Run is counted the 30-day-old one has been passed over.
    wait_for("the start's pass finished", || {
        engine
            .blocking()
            .retention()
            .unwrap()
            .compaction
            .runs_compacted
            == 1
    });
    assert!(engine
        .blocking()
        .compacted_run("run_100D")
        .unwrap()
        .is_some());
    assert!(engine
        .blocking()
        .compacted_run("run_30D")
        .unwrap()
        .is_none());

    // Narrow the window to 7 days on the running engine: the 30-day-old Run
    // is now past it, yet nothing compacts it until the next pass.
    engine
        .blocking()
        .set_retention(RetentionChange {
            run_retention_days: Some(7),
            calls_retention_days: None,
        })
        .unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        engine
            .blocking()
            .compacted_run("run_30D")
            .unwrap()
            .is_none(),
        "a changed window waits for the next pass"
    );
    drop(engine);
    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap();
    wait_for("the next pass compacts it", || {
        engine
            .blocking()
            .compacted_run("run_30D")
            .unwrap()
            .is_some()
    });
}
