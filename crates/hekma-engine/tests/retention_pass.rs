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
    seed_ended_costing(state, run_id, ended, 100);
}

/// An ended Run with a one-row rollup costing `cost` micro-dollars (and no
/// Policy resolution, so a zero cost is an unpriced Run).
fn seed_ended_costing(state: &Path, run_id: &str, ended: &str, cost: i64) {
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
         cached_tokens, cached_unknown, cost_micros) VALUES (?1, 1, 7, 3, 0, 0, ?2)",
        rusqlite::params![run_id, cost],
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
    wait_for("the old calls file is deleted and recorded", || {
        !calls.join("2020-01-01.db").exists()
            && engine
                .blocking()
                .retention()
                .map(|v| v.compaction.segments_dropped >= 1)
                .unwrap_or(false)
    });
    let view = engine.blocking().retention().unwrap();
    assert!(view.compaction.runs_compacted >= 1, "{view:?}");
    assert!(view.compaction.segments_dropped >= 1, "{view:?}");
}

#[test]
fn a_changed_window_is_picked_up_by_the_next_start() {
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
    // (That nothing acts between passes is pinned deterministically by the
    // unit test `a_changed_window_waits_for_the_next_pass` over a real writer;
    // here the next start's pass picks the new window up.)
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

#[test]
fn a_compacted_unpriced_run_keeps_no_cost_and_a_priced_one_keeps_its_cost() {
    // The live view shows `—` for a Run with no cost and no Rate; its
    // compacted summary must not turn that into a `$0.00`: its cost is
    // null. A Run with a cost keeps it.
    let state = TempDir::new().unwrap();
    drop(Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap());
    seed_ended_costing(state.path(), "run_UNPRICED", "2020-01-01T00:00:00Z", 0);
    seed_ended_costing(state.path(), "run_PRICED", "2020-01-01T00:00:00Z", 2500);

    let engine = Engine::open_with_options(Some(state.path().to_path_buf()), no_proxy()).unwrap();
    let summary = |id: &str| {
        engine
            .blocking()
            .compacted_run(id)
            .unwrap()
            .map(|run| serde_json::to_value(run).unwrap())
    };
    wait_for("both Runs are compacted", || {
        summary("run_UNPRICED").is_some() && summary("run_PRICED").is_some()
    });
    let unpriced = summary("run_UNPRICED").unwrap();
    assert!(unpriced["cost_micros"].is_null(), "{unpriced}");
    assert_eq!(unpriced["pricing_known"], true, "{unpriced}");
    assert_eq!(unpriced["input_tokens"], 7, "{unpriced}");
    let priced = summary("run_PRICED").unwrap();
    assert_eq!(priced["cost_micros"], 2500, "{priced}");
    assert_eq!(priced["pricing_known"], true, "{priced}");
}
