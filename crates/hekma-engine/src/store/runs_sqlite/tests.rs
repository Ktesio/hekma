use super::*;
use crate::domain::{Anomaly, RunEventKind, RunLimits, RunStatus};
use crate::ports::RunStore;
use crate::store::run_store_sqlite::{migrate_v12, NoLegacy};
use crate::store::tokens_sqlite::migrate_v17;
use tempfile::TempDir;

fn name(raw: &str) -> InstanceName {
    InstanceName::new(raw).unwrap()
}

/// A migrated store with instances `a` (and `b`) registered.
fn store() -> (TempDir, SqliteStore) {
    let tmp = TempDir::new().unwrap();
    let store = SqliteStore::open(&tmp.path().join("state.db")).unwrap();
    for instance in ["a", "b"] {
        store
            .conn()
            .execute(
                "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (?1, 'mock', 'running', '/h', 't', 't')",
                [instance],
            )
            .unwrap();
    }
    (tmp, store)
}

fn record(id: &str, parent: Option<&str>, instance: &str, owner: bool) -> RunRecord {
    RunRecord {
        run_id: RunId::from_wire(id),
        control_depth: if owner {
            ControlDepth::Supervised
        } else {
            ControlDepth::Announced
        },
        wire_path: true,
        status: RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: parent.map(RunId::from_wire),
        instance: Some(instance.to_string()),
        process_owner: owner,
        end_cause: None,
        created_at: "2026-11-02T00:00:00Z".to_string(),
        updated_at: "2026-11-02T00:00:00Z".to_string(),
        ended_at: None,
    }
}

fn insert(store: &SqliteStore, record: RunRecord, labels: Vec<Label>, limits: RunLimits) {
    store
        .insert_run(&NewRun {
            record,
            labels,
            limits,
            identity: None,
        })
        .unwrap();
}

#[test]
fn a_run_round_trips_with_its_labels_limits_and_identity() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_P", None, "a", true),
        vec![Label::bound("team", "x")],
        RunLimits::default(),
    );
    store
        .insert_run(&NewRun {
            record: record("run_C", Some("run_P"), "a", false),
            labels: vec![Label::caller("task", "t1")],
            limits: RunLimits {
                token_per_run: Some(100),
                dollar_per_run_micros: Some(Micros(5)),
                breach_action: Some(BreachAction::Warn),
                ..RunLimits::default()
            },
            identity: Some(("host".to_string(), "job-1".to_string())),
        })
        .unwrap();
    let child = store
        .run_record(&RunId::from_wire("run_C"))
        .unwrap()
        .unwrap();
    assert_eq!(child.parent_run_id, Some(RunId::from_wire("run_P")));
    assert_eq!(child.instance.as_deref(), Some("a"));
    assert!(!child.process_owner);
    assert_eq!(
        store.run_labels(&RunId::from_wire("run_C")).unwrap(),
        vec![Label::caller("task", "t1")]
    );
    let limits = store.run_limits(&RunId::from_wire("run_C")).unwrap();
    assert_eq!(limits.token_per_run, Some(100));
    assert_eq!(limits.dollar_per_run_micros, Some(Micros(5)));
    assert_eq!(limits.action(), BreachAction::Warn);
    assert_eq!(
        store.identity_run("host", "job-1").unwrap(),
        Some(RunId::from_wire("run_C"))
    );
    assert_eq!(store.identity_run("host", "nope").unwrap(), None);
    assert_eq!(store.open_children(&RunId::from_wire("run_P")).unwrap(), 1);
    let chain: Vec<String> = store
        .run_chain(&RunId::from_wire("run_C"))
        .unwrap()
        .into_iter()
        .map(|r| r.run_id.as_str().to_string())
        .collect();
    assert_eq!(chain, vec!["run_C", "run_P"]);
    assert_eq!(
        store
            .open_process_run(&name("a"))
            .unwrap()
            .unwrap()
            .run_id
            .as_str(),
        "run_P"
    );
    assert!(store.open_process_run(&name("b")).unwrap().is_none());
    assert_eq!(store.open_runs().unwrap().len(), 2);
    assert!(store
        .run_record(&RunId::from_wire("missing"))
        .unwrap()
        .is_none());
}

#[test]
fn one_open_process_owning_run_per_instance() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_1", None, "a", true),
        vec![],
        RunLimits::default(),
    );
    let second = store.insert_run(&NewRun {
        record: record("run_2", None, "a", true),
        labels: vec![],
        limits: RunLimits::default(),
        identity: None,
    });
    assert!(
        second.is_err(),
        "the partial unique index refuses a second owner"
    );
    // Once the first ends, a new one opens.
    let mut first = store
        .run_record(&RunId::from_wire("run_1"))
        .unwrap()
        .unwrap();
    first.status = RunStatus::Ended;
    store.save_run(&first).unwrap();
    insert(
        &store,
        record("run_2", None, "a", true),
        vec![],
        RunLimits::default(),
    );
}

#[test]
fn descendants_in_the_process_skip_ended_and_other_instances() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_P", None, "a", true),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_C1", Some("run_P"), "a", false),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_G1", Some("run_C1"), "a", false),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_C2", Some("run_P"), "a", false),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_X", Some("run_P"), "b", false),
        vec![],
        RunLimits::default(),
    );
    let mut ended = store
        .run_record(&RunId::from_wire("run_C2"))
        .unwrap()
        .unwrap();
    ended.status = RunStatus::Ended;
    store.save_run(&ended).unwrap();
    let ids: Vec<String> = store
        .open_in_process_descendants(&RunId::from_wire("run_P"))
        .unwrap()
        .into_iter()
        .map(|r| r.run_id.as_str().to_string())
        .collect();
    assert_eq!(ids, vec!["run_C1", "run_G1"]);
}

#[test]
fn replacing_bound_labels_keeps_caller_labels_and_a_bound_key_wins() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_P", None, "a", true),
        vec![Label::caller("task", "t"), Label::caller("team", "mine")],
        RunLimits::default(),
    );
    let id = RunId::from_wire("run_P");
    store
        .replace_labels(&id, LabelSource::Bound, &[Label::bound("team", "payments")])
        .unwrap();
    assert_eq!(
        store.run_labels(&id).unwrap(),
        vec![Label::caller("task", "t"), Label::bound("team", "payments")]
    );
}

#[test]
fn saving_an_unknown_run_is_not_found_and_corrupt_rows_are_typed() {
    let (_tmp, store) = store();
    let ghost = record("ghost", None, "a", true);
    assert!(matches!(
        store.save_run(&ghost),
        Err(StoreError::NotFound { .. })
    ));
    store
        .conn()
        .execute_batch(
            "INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
             VALUES ('bad', 'sideways', 'active', 't', 't'); \
             INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
             VALUES ('bad2', 'wire', 'sideways', 't', 't'); \
             INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
             VALUES ('bad3', 'wire', 'active', 't', 't'); \
             INSERT INTO run_labels (run_id, key, value, source) VALUES ('bad3', 'k', 'v', 'nobody'); \
             INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
             VALUES ('bad4', 'wire', 'active', 't', 't'); \
             INSERT INTO run_labels VALUES ('bad4', 'k', 'v', 'bound', 'nowhere'); \
             INSERT INTO run_limits VALUES ('bad3', 'tokens', 'per-run', 1, 'explode', 'host', 't');",
        )
        .unwrap();
    for id in ["bad", "bad2"] {
        assert!(matches!(
            store.run_record(&RunId::from_wire(id)),
            Err(StoreError::CorruptRow { .. })
        ));
    }
    let bad3 = RunId::from_wire("bad3");
    assert!(matches!(
        store.run_labels(&bad3),
        Err(StoreError::CorruptRow { .. })
    ));
    assert!(matches!(
        store.run_limits(&bad3),
        Err(StoreError::CorruptRow { .. })
    ));
    assert!(matches!(
        store.run_labels(&RunId::from_wire("bad4")),
        Err(StoreError::CorruptRow { .. })
    ));
    store
        .conn()
        .execute_batch(
            "DELETE FROM run_limits; \
             INSERT INTO run_limits VALUES ('bad3', 'apples', 'per-run', 1, 'warn', 'host', 't');",
        )
        .unwrap();
    assert!(matches!(
        store.run_limits(&bad3),
        Err(StoreError::CorruptRow { .. })
    ));
    // An unknown instance on a new Run is NotFound.
    assert!(matches!(
        store.insert_run(&NewRun {
            record: record("orphan", None, "zzz", true),
            labels: vec![],
            limits: RunLimits::default(),
            identity: None,
        }),
        Err(StoreError::NotFound { .. })
    ));
}

#[test]
fn usage_folds_into_every_ancestor_and_the_instance_once() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_P", None, "a", true),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_C", Some("run_P"), "a", false),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_G", Some("run_C"), "a", false),
        vec![],
        RunLimits::default(),
    );
    let usage = |run: &str, sequence: u64, tokens: u64| crate::domain::UsageEvent {
        instance: Some("a".to_string()),
        call_id: None,
        run_id: RunId::from_wire(run),
        input_tokens: tokens,
        output_tokens: 0,
        cached_tokens: Some(0),
        metering_source: "self-reported".to_string(),
        sequence,
        occurred_at: "t".to_string(),
    };
    store.insert_usage(&usage("run_G", 1, 10), None, 1).unwrap();
    store.insert_usage(&usage("run_C", 1, 20), None, 1).unwrap();
    store.insert_usage(&usage("run_P", 1, 40), None, 1).unwrap();
    let total = |run: &str| {
        store
            .run_rollup(&name("a"), &RunId::from_wire(run))
            .unwrap()
            .totals
            .total_tokens()
    };
    assert_eq!(total("run_G"), 10);
    assert_eq!(total("run_C"), 30);
    assert_eq!(total("run_P"), 70);
    assert_eq!(
        store
            .instance_rollup(&name("a"))
            .unwrap()
            .totals
            .total_tokens(),
        70
    );
}

#[test]
fn an_unregistered_run_id_gets_an_ended_placeholder_once() {
    let (_tmp, store) = store();
    let id = RunId::from_wire("run-legacy");
    store.ensure_run_row(&id, &name("a")).unwrap();
    store.ensure_run_row(&id, &name("a")).unwrap();
    let row = store.run_record(&id).unwrap().unwrap();
    assert_eq!(row.status, RunStatus::Ended);
    assert_eq!(row.end_cause.as_deref(), Some("unregistered"));
    assert_eq!(row.instance.as_deref(), Some("a"));
}

#[test]
fn the_v13_step_backfills_live_and_historical_runs_and_references_latches() {
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("state.db");
    let conn = crate::store::create_v11_for_test(&db);
    conn.execute_batch(
        "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, updated_at) \
         VALUES (1, 'live', 'mock', 'running', '/h', 't', 't'), \
                (2, 'held', 'mock', 'paused', '/h', 't', 't'), \
                (3, 'down', 'mock', 'failed', '/h', 't', 't'); \
         INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, run_id) \
         VALUES (1, 10, 1, 'on-failure', 'run-live'), \
                (2, 11, 1, 'on-failure', 'run-held'), \
                (3, 12, 1, 'on-failure', 'run-down'); \
         INSERT INTO usage_events (instance_id, run_id, input_tokens, output_tokens, \
             metering_source, occurred_at, sequence) \
         VALUES (1, 'run-old', 5, 5, 'engine-observed', '2026-01-01T00:00:00Z', 1), \
                (1, 'run-live', 7, 0, 'engine-observed', '2026-02-01T00:00:00Z', 1);",
    )
    .unwrap();
    migrate_v12(&conn, &NoLegacy).unwrap();
    // A latch for a run id nothing else names (an older engine's).
    conn.execute_batch(
        "INSERT INTO run_latches VALUES ('run-ghost', 'tokens', 'per-run', 'pause', 't'); \
         INSERT INTO breach_events (instance_id, run_id, dimension, scope, action, event) \
         VALUES (2, 'run-breached', 'tokens', 'per-run', 'warn', '{}');",
    )
    .unwrap();
    migrate_v13(&conn).unwrap();
    // A second run steps aside.
    migrate_v13(&conn).unwrap();
    drop(conn);
    let store = SqliteStore::open(&db).unwrap();
    let get = |id: &str| store.run_record(&RunId::from_wire(id)).unwrap().unwrap();
    let live = get("run-live");
    assert_eq!(live.status, RunStatus::Active);
    assert!(live.process_owner);
    assert!(live.wire_path, "the last usage row was engine-observed");
    assert_eq!(live.created_at, "2026-02-01T00:00:00Z");
    assert_eq!(get("run-held").status, RunStatus::Held);
    let down = get("run-down");
    assert_eq!(
        down.status,
        RunStatus::Ended,
        "a failed instance's Run ends; a relaunch reopens it"
    );
    assert_eq!(down.anomalies, vec![Anomaly::Failed]);
    for history in ["run-old", "run-breached", "run-ghost"] {
        let row = get(history);
        assert_eq!(row.status, RunStatus::Ended, "{history}");
        assert_eq!(row.end_cause.as_deref(), Some("before-runs"));
    }
    assert_eq!(get("run-old").instance.as_deref(), Some("live"));
    // The latch table now references runs: an unknown run id is refused.
    let refused = store.conn().execute(
        "INSERT INTO run_latches (run_id, dimension, scope, action, latched_at) \
         VALUES ('nobody', 'tokens', 'per-run', 'pause', 't')",
        [],
    );
    assert!(refused.is_err());
    assert_eq!(
        store.latches(&RunId::from_wire("run-ghost")).unwrap().len(),
        1
    );
}

#[test]
fn a_caller_write_never_replaces_a_bound_row() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_P", None, "a", true),
        vec![Label::verb("team", "core"), Label::bound("env", "prod")],
        RunLimits::default(),
    );
    let id = RunId::from_wire("run_P");
    store
        .replace_labels(
            &id,
            LabelSource::Caller,
            &[Label::caller("team", "mine"), Label::caller("task", "t")],
        )
        .unwrap();
    assert_eq!(
        store.run_labels(&id).unwrap(),
        vec![
            Label::bound("env", "prod"),
            Label::caller("task", "t"),
            Label::verb("team", "core"),
        ]
    );
}

#[test]
fn set_run_labels_replaces_the_whole_set_with_origins() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_P", None, "a", true),
        vec![Label::bound("team", "x"), Label::caller("task", "t")],
        RunLimits::default(),
    );
    let id = RunId::from_wire("run_P");
    let next = vec![Label::caller("flow", "f"), Label::verb("team", "core")];
    store.set_run_labels(&id, &next).unwrap();
    assert_eq!(store.run_labels(&id).unwrap(), next);
    let origin: Option<String> = store
        .conn()
        .query_row(
            "SELECT origin FROM run_labels WHERE run_id = 'run_P' AND key = 'flow'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(origin, None, "a Caller row has no origin");
}

#[test]
fn select_runs_reads_open_runs_matching_every_term() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_B", None, "a", true),
        vec![Label::bound("team", "core"), Label::caller("env", "prod")],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_A", Some("run_B"), "a", false),
        vec![Label::verb("team", "core"), Label::verb("env", "prod")],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_C", Some("run_B"), "a", false),
        vec![Label::verb("team", "core")],
        RunLimits::default(),
    );
    let mut ended = record("run_D", Some("run_B"), "a", false);
    ended.status = RunStatus::Ended;
    insert(
        &store,
        ended,
        vec![Label::verb("team", "core"), Label::verb("env", "prod")],
        RunLimits::default(),
    );
    let ids = |raw: &str, limit: usize| -> Vec<String> {
        store
            .select_runs(&Selector::parse(raw).unwrap(), limit)
            .unwrap()
            .into_iter()
            .map(|r| r.run_id.as_str().to_string())
            .collect()
    };
    assert_eq!(ids("team=core,env=prod", 10), vec!["run_A", "run_B"]);
    assert_eq!(ids("team=core", 10), vec!["run_A", "run_B", "run_C"]);
    assert_eq!(ids("team=core", 2), vec!["run_A", "run_B"]);
    assert!(ids("team=other", 10).is_empty());
}

#[test]
fn the_v14_step_records_config_as_the_origin_of_every_bound_label() {
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("state.db");
    let conn = crate::store::create_v11_for_test(&db);
    conn.execute_batch(
        "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, updated_at) \
         VALUES (1, 'live', 'mock', 'running', '/h', 't', 't'); \
         INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, run_id) \
         VALUES (1, 10, 1, 'on-failure', 'run-live');",
    )
    .unwrap();
    migrate_v12(&conn, &NoLegacy).unwrap();
    migrate_v13(&conn).unwrap();
    conn.execute_batch(
        "INSERT INTO run_labels VALUES ('run-live', 'team', 'payments', 'bound'), \
                                       ('run-live', 'task', 'x', 'caller');",
    )
    .unwrap();
    drop(conn);
    let store = SqliteStore::open(&db).unwrap();
    let version: i64 = store
        .conn()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    // The open runs EVERY remaining migration step, so a fully-opened DB
    // reads the current schema version (15 since Policies; the assertion
    // pins "the v14 step ran to completion on the way", which the origins
    // query below proves, not "nothing newer exists").
    assert_eq!(version, crate::store::SCHEMA_VERSION);
    let origins: Vec<(String, Option<String>)> = store
        .conn()
        .prepare("SELECT key, origin FROM run_labels ORDER BY key")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        origins,
        vec![
            ("task".to_string(), None),
            ("team".to_string(), Some("config".to_string()))
        ]
    );
    // A second run of the step steps aside.
    migrate_v14(store.conn()).unwrap();
    drop(store);
    let reopened = SqliteStore::open(&db).unwrap();
    assert_eq!(
        reopened.run_labels(&RunId::from_wire("run-live")).unwrap(),
        vec![Label::caller("task", "x"), Label::bound("team", "payments")]
    );
}

#[test]
fn an_instance_less_run_round_trips_and_an_unnamable_instance_is_a_corrupt_row() {
    let (_tmp, store) = store();
    let mut free = record("run_free", None, "a", false);
    free.instance = None;
    insert(&store, free, vec![], RunLimits::default());
    let read = store
        .run_record(&RunId::from_wire("run_free"))
        .unwrap()
        .unwrap();
    assert_eq!(read.instance, None, "a Run need not belong to an instance");

    let mut bad = record("run_bad", None, "a", false);
    bad.instance = Some("Not A Name".to_string());
    match store.insert_run(&NewRun {
        record: bad,
        labels: vec![],
        limits: RunLimits::default(),
        identity: None,
    }) {
        Err(StoreError::CorruptRow { name, detail }) => {
            assert_eq!(name, "Not A Name");
            assert!(
                detail.contains("invalid instance name on a Run"),
                "{detail}"
            );
        }
        other => panic!("expected CorruptRow, got {other:?}"),
    }
    assert!(store
        .run_record(&RunId::from_wire("run_bad"))
        .unwrap()
        .is_none());
}

#[test]
fn a_run_column_of_the_wrong_storage_type_is_a_backend_error_not_a_vocabulary_refusal() {
    // An unknown depth/status word is a typed CorruptRow; a column whose
    // stored value cannot be read as its type at all is the backend's own
    // error, passed through rather than relabelled.
    let (_tmp, store) = store();
    store
        .conn()
        .execute_batch(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, created_at, \
             updated_at) VALUES ('typed', 'wire', 'not a number', 'active', 't', 't');",
        )
        .unwrap();
    match store.run_record(&RunId::from_wire("typed")) {
        Err(StoreError::Backend(detail)) => assert!(!detail.is_empty()),
        other => panic!("expected a backend error, got {other:?}"),
    }
}

#[test]
fn a_bound_label_row_without_an_origin_reads_as_configuration() {
    // Bound rows written before origins existed carry NULL: configuration
    // was the only bound source then, so that is what they read as.
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_old", None, "a", true),
        vec![Label::bound("team", "core")],
        RunLimits::default(),
    );
    store
        .conn()
        .execute_batch("UPDATE run_labels SET origin = NULL WHERE run_id = 'run_old';")
        .unwrap();
    assert_eq!(
        store.run_labels(&RunId::from_wire("run_old")).unwrap(),
        vec![Label::bound("team", "core")]
    );
}

#[test]
fn a_parent_cycle_is_cut_at_twice_the_nesting_limit() {
    // The engine never re-parents, so a cycle cannot arise through it; a
    // hand-edited one must still end the upward walk instead of looping.
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_x", None, "a", false),
        vec![],
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_y", Some("run_x"), "a", false),
        vec![],
        RunLimits::default(),
    );
    store
        .conn()
        .execute_batch("UPDATE runs SET parent_run_id = 'run_y' WHERE run_id = 'run_x';")
        .unwrap();
    let chain = store.run_chain(&RunId::from_wire("run_x")).unwrap();
    assert_eq!(chain.len(), 2 * crate::domain::MAX_RUN_NESTING);
    assert_eq!(chain[0].run_id, RunId::from_wire("run_x"));
    assert_eq!(chain[1].run_id, RunId::from_wire("run_y"));
}

fn user_version(conn: &rusqlite::Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn a_v13_step_that_fails_rolls_back_and_leaves_the_database_at_v12() {
    let tmp = TempDir::new().unwrap();
    let conn = crate::store::create_v11_for_test(&tmp.path().join("state.db"));
    migrate_v12(&conn, &NoLegacy).unwrap();
    // A stray table under the step's own name makes its DDL fail.
    conn.execute_batch("CREATE TABLE runs (stray INTEGER);")
        .unwrap();
    assert!(matches!(migrate_v13(&conn), Err(StoreError::Backend(_))));
    assert_eq!(user_version(&conn), 12, "nothing of the v13 step committed");
    assert!(
        conn.is_autocommit(),
        "the failed step's transaction is rolled back, not left open"
    );
}

#[test]
fn a_v14_step_that_fails_rolls_back_and_leaves_the_database_at_v13() {
    let tmp = TempDir::new().unwrap();
    let conn = crate::store::create_v11_for_test(&tmp.path().join("state.db"));
    migrate_v12(&conn, &NoLegacy).unwrap();
    migrate_v13(&conn).unwrap();
    // The column the step adds already exists, so its DDL fails.
    conn.execute_batch("ALTER TABLE run_labels ADD COLUMN origin TEXT;")
        .unwrap();
    assert!(matches!(migrate_v14(&conn), Err(StoreError::Backend(_))));
    assert_eq!(user_version(&conn), 13, "nothing of the v14 step committed");
    assert!(conn.is_autocommit());
}

#[test]
fn a_v12_step_that_fails_rolls_back_and_leaves_the_database_at_v11() {
    let tmp = TempDir::new().unwrap();
    let conn = crate::store::create_v11_for_test(&tmp.path().join("state.db"));
    // A stray table under one of the step's own names makes its DDL fail.
    conn.execute_batch("CREATE TABLE transition_events (stray INTEGER);")
        .unwrap();
    assert!(matches!(
        migrate_v12(&conn, &NoLegacy),
        Err(StoreError::Backend(_))
    ));
    assert_eq!(user_version(&conn), 11, "nothing of the v12 step committed");
    assert!(conn.is_autocommit());
}

#[test]
fn corrupt_policy_rows_are_typed_and_fail_the_read_closed() {
    // Money code never silently drops a standing limit: every corrupt
    // Policy row shape answers a typed CorruptRow, and the whole `policies`
    // read fails rather than skipping the row.
    let (_tmp, store) = store();
    use crate::ports::PolicyRecords as _;
    store
        .conn()
        .execute_batch(
            "INSERT INTO policies (name, selector, created_at, updated_at) \
               VALUES ('noselector', NULL, 't', 't'); \
             INSERT INTO policies (name, selector, created_at, updated_at) \
               VALUES ('badsel', 'team=!', 't', 't'); \
             INSERT INTO policies (name, selector, breach_action, created_at, updated_at) \
               VALUES ('badaction', 'team=core', 'explode', 't', 't'); \
             INSERT INTO policies (name, selector, scent_check, created_at, updated_at) \
               VALUES ('badmode', 'team=core', 'maybe', 't', 't');",
        )
        .unwrap();
    for name in ["noselector", "badsel", "badaction", "badmode"] {
        let err = store.policy(name).unwrap_err();
        assert!(
            matches!(err, StoreError::CorruptRow { .. }),
            "{name}: {err}"
        );
        assert!(err.to_string().contains(name), "{err}");
    }
    assert!(matches!(
        store.policies(),
        Err(StoreError::CorruptRow { .. })
    ));
}

// ---------------------------------------------------------------------------
// The Run listing (story 21-5): schema v16, the keyset pages, the counts.
// ---------------------------------------------------------------------------

/// The store's schema version (pinned at v16 by the listing's own test).
use crate::store::sqlite::SCHEMA_VERSION;

/// A record shaped for the listing tests: `ended_at` set when ended, and a
/// process-owning row only where the partial unique index allows one open
/// owner per instance.
fn shaped(id: &str, status: RunStatus, anomalies: &[Anomaly], ended_at: Option<&str>) -> RunRecord {
    shaped_on(id, "a", status, anomalies, ended_at)
}

/// [`shaped`] with the instance and the process-owner flag named.
fn shaped_owner(
    id: &str,
    instance: &str,
    owner: bool,
    status: RunStatus,
    anomalies: &[Anomaly],
    ended_at: Option<&str>,
) -> RunRecord {
    let mut record = record(id, None, instance, owner);
    record.status = status;
    record.anomalies = anomalies.to_vec();
    record.ended_at = ended_at.map(str::to_string);
    record
}

/// [`shaped`] with the instance named (an open process owner).
fn shaped_on(
    id: &str,
    instance: &str,
    status: RunStatus,
    anomalies: &[Anomaly],
    ended_at: Option<&str>,
) -> RunRecord {
    shaped_owner(id, instance, true, status, anomalies, ended_at)
}

/// The listing fixture from the story's acceptance: a healthy active Run, an
/// active Run with the `breach` Anomaly, a `held` Run, an ended Run with the
/// `failed` Anomaly ended 2 days ago, an ended clean Run ended 2 days ago,
/// and an ended Run with an Anomaly ended 20 days ago. Run ids sort so the
/// expected order is unambiguous (ULID-shaped ids sort by creation time;
/// `K` > `J` > `H` > `G` > `F` > `E` sorts newest-first explicitly).
fn listing_fixture(store: &SqliteStore) {
    let seeds: Vec<RunRecord> = vec![
        shaped(
            "run_E",
            RunStatus::Ended,
            &[Anomaly::Failed],
            Some("2026-10-22T00:00:00Z"),
        ),
        shaped("run_F", RunStatus::Ended, &[], Some("2026-11-09T00:00:00Z")),
        shaped(
            "run_G",
            RunStatus::Ended,
            &[Anomaly::Breach],
            Some("2026-11-09T01:00:00Z"),
        ),
        // A held child of the healthy owner (a parent-paused cascade).
        shaped_owner("run_H", "a", false, RunStatus::Held, &[], None),
        shaped_on("run_J", "b", RunStatus::Active, &[Anomaly::Breach], None),
        shaped_on("run_K", "a", RunStatus::Active, &[], None),
    ];
    for seed in seeds {
        insert(store, seed, Vec::new(), RunLimits::default());
    }
}

/// The fixture's window: `now` = 2026-11-11, so the 2-day-old ends sit
/// inside the 7-day window and the 20-day-old end sits outside it.
const FIXTURE_CUTOFF: &str = "2026-11-04T00:00:00Z";

#[test]
fn the_v16_step_adds_the_three_listing_indexes() {
    let (_tmp, store) = store();
    let version: i64 = store
        .conn()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    const { assert!(SCHEMA_VERSION >= 16, "the listing indexes are the v16 step") };
    let mut stmt = store
        .conn()
        .prepare(
            "SELECT name, sql FROM sqlite_master WHERE type = 'index' AND name LIKE \
                  'idx_runs_%' ORDER BY name",
        )
        .unwrap();
    let indexes: Vec<(String, String)> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let names: Vec<&str> = indexes.iter().map(|(name, _)| name.as_str()).collect();
    for expected in ["idx_runs_ended_at", "idx_runs_exception", "idx_runs_open"] {
        assert!(names.contains(&expected), "{names:?}");
    }
    // The partial predicates are the v16 shape (the listing's queries name
    // them verbatim).
    let sql_of = |name: &str| {
        indexes
            .iter()
            .find(|(candidate, _)| candidate == name)
            .unwrap()
            .1
            .clone()
    };
    assert!(sql_of("idx_runs_open").contains("status <> 'ended'"));
    assert!(sql_of("idx_runs_exception").contains("anomalies <> ''"));
    assert!(sql_of("idx_runs_exception").contains("'held','silent','stale'"));
    assert!(sql_of("idx_runs_ended_at").contains("status = 'ended'"));
}

#[test]
fn the_exceptions_view_lists_loud_rows_and_counts_the_healthy() {
    let (_tmp, store) = store();
    listing_fixture(&store);
    let (rows, next) = store
        .list_runs(ListingView::Exceptions, None, None, 50, FIXTURE_CUTOFF)
        .unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r.run_id.as_str()).collect();
    // Newest first (run ids sort lexicographically): the breached active
    // Run, the held child, then the recent failed end. The healthy active
    // Run is counted, not listed; the clean and the 20-day-old ends stay
    // out of the exceptions view.
    assert_eq!(ids, vec!["run_J", "run_H", "run_G"]);
    assert_eq!(next, None, "everything the view lists fits one page");
    let counts = store
        .listing_counts(ListingView::Exceptions, None, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(counts.listed, 3);
    assert_eq!(counts.healthy_open, 1);
}

#[test]
fn the_all_view_adds_the_recent_clean_end_not_the_old_one() {
    let (_tmp, store) = store();
    listing_fixture(&store);
    let (rows, _) = store
        .list_runs(ListingView::All, None, None, 50, FIXTURE_CUTOFF)
        .unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r.run_id.as_str()).collect();
    assert_eq!(ids, vec!["run_K", "run_J", "run_H", "run_G", "run_F"]);
    let counts = store
        .listing_counts(ListingView::All, None, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(counts.listed, 5);
    assert_eq!(counts.healthy_open, 1);
}

#[test]
fn a_silent_or_stale_status_lists_the_moment_a_producer_exists() {
    let (_tmp, store) = store();
    insert(
        &store,
        shaped_on("run_S", "a", RunStatus::Silent, &[], None),
        Vec::new(),
        RunLimits::default(),
    );
    insert(
        &store,
        shaped_on("run_T", "b", RunStatus::Stale, &[], None),
        Vec::new(),
        RunLimits::default(),
    );
    let (rows, _) = store
        .list_runs(ListingView::Exceptions, None, None, 50, FIXTURE_CUTOFF)
        .unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r.run_id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["run_T", "run_S"],
        "stored statuses, matched as stored"
    );
}

#[test]
fn the_keyset_cursor_pages_disjointly_newest_first_until_exhausted() {
    let (_tmp, store) = store();
    listing_fixture(&store);
    let (page_one, next) = store
        .list_runs(ListingView::All, None, None, 2, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(
        page_one
            .iter()
            .map(|r| r.run_id.as_str())
            .collect::<Vec<_>>(),
        vec!["run_K", "run_J"]
    );
    let cursor = next.expect("a full page carries its last key");
    let (page_two, next) = store
        .list_runs(ListingView::All, None, Some(&cursor), 2, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(
        page_two
            .iter()
            .map(|r| r.run_id.as_str())
            .collect::<Vec<_>>(),
        vec!["run_H", "run_G"]
    );
    let cursor = next.expect("still full");
    let (page_three, next) = store
        .list_runs(ListingView::All, None, Some(&cursor), 2, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(
        page_three
            .iter()
            .map(|r| r.run_id.as_str())
            .collect::<Vec<_>>(),
        vec!["run_F"]
    );
    assert_eq!(next, None, "a short page ends the read");
    // Disjoint across every page, still newest-first overall.
    let all: Vec<&str> = page_one
        .iter()
        .chain(page_two.iter())
        .chain(page_three.iter())
        .map(|r| r.run_id.as_str())
        .collect();
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.reverse();
    assert_eq!(all, sorted);
}

#[test]
fn a_row_that_changes_between_pages_neither_duplicates_nor_reorders() {
    let (_tmp, store) = store();
    listing_fixture(&store);
    let (page_one, next) = store
        .list_runs(ListingView::All, None, None, 2, FIXTURE_CUTOFF)
        .unwrap();
    let cursor = next.unwrap();
    // run_H turns active-healthy between the pages: the keyset is run_id,
    // so page two still starts below the cursor and the row neither
    // duplicates nor moves.
    let mut moved = shaped("run_H", RunStatus::Active, &[], None);
    use crate::ports::RunRecords as _;
    store.save_run(&moved).unwrap();
    moved.status = RunStatus::Active;
    let (page_two, _) = store
        .list_runs(ListingView::All, None, Some(&cursor), 2, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(
        page_two
            .iter()
            .map(|r| r.run_id.as_str())
            .collect::<Vec<_>>(),
        vec!["run_H", "run_G"],
        "the keyset is stable under a status change"
    );
    assert!(page_one.iter().all(|row| !page_two.contains(row)));
}

#[test]
fn selectors_match_bound_or_caller_labels_and_compose_with_both_views() {
    let (_tmp, store) = store();
    listing_fixture(&store);
    let selector: Selector = "team=core".parse().unwrap();
    // Nothing matches yet.
    let (rows, _) = store
        .list_runs(
            ListingView::Exceptions,
            Some(&selector),
            None,
            50,
            FIXTURE_CUTOFF,
        )
        .unwrap();
    assert!(rows.is_empty());
    // A bound label on the held Run and a caller label on the breached one:
    // both select (FR-49's listing scope — bound and caller).
    store
        .set_run_labels(&RunId::from_wire("run_H"), &[Label::bound("team", "core")])
        .unwrap();
    store
        .set_run_labels(
            &RunId::from_wire("run_J"),
            &[Label::caller("team", "core"), Label::caller("env", "prod")],
        )
        .unwrap();
    let (rows, _) = store
        .list_runs(
            ListingView::Exceptions,
            Some(&selector),
            None,
            50,
            FIXTURE_CUTOFF,
        )
        .unwrap();
    assert_eq!(
        rows.iter().map(|r| r.run_id.as_str()).collect::<Vec<_>>(),
        vec!["run_J", "run_H"]
    );
    // Every term must match.
    let both: Selector = "team=core,env=prod".parse().unwrap();
    let (rows, _) = store
        .list_runs(
            ListingView::Exceptions,
            Some(&both),
            None,
            50,
            FIXTURE_CUTOFF,
        )
        .unwrap();
    assert_eq!(
        rows.iter().map(|r| r.run_id.as_str()).collect::<Vec<_>>(),
        vec!["run_J"]
    );
    // The counts follow the selector.
    let counts = store
        .listing_counts(ListingView::Exceptions, Some(&selector), FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(counts.listed, 2);
    assert_eq!(counts.healthy_open, 0);
}

#[test]
fn a_selector_matching_more_than_the_verb_cap_still_pages() {
    // `select_runs` (verb support) refuses past MAX_SELECTED_RUNS; a LISTING
    // pages past the cap (FR-50: no read path loads the whole Run set).
    let (_tmp, store) = store();
    for index in 0..(crate::domain::MAX_SELECTED_RUNS + 1) {
        let id = format!("run_A{index:05}");
        insert(
            &store,
            shaped_owner(&id, "a", false, RunStatus::Active, &[], None),
            vec![Label::bound("team", "core")],
            RunLimits::default(),
        );
    }
    let selector: Selector = "team=core".parse().unwrap();
    let mut after: Option<String> = None;
    let mut listed = 0u64;
    loop {
        let (rows, next) = store
            .list_runs(
                ListingView::All,
                Some(&selector),
                after.as_deref(),
                400,
                FIXTURE_CUTOFF,
            )
            .unwrap();
        listed += rows.len() as u64;
        let Some(cursor) = next else { break };
        after = Some(cursor);
    }
    assert_eq!(listed, crate::domain::MAX_SELECTED_RUNS as u64 + 1);
    let counts = store
        .listing_counts(ListingView::All, Some(&selector), FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(counts.listed, crate::domain::MAX_SELECTED_RUNS as u64 + 1);
    assert_eq!(
        counts.healthy_open,
        crate::domain::MAX_SELECTED_RUNS as u64 + 1
    );
}

/// Page `view` under `selector` to exhaustion at `limit`, returning every
/// page's run ids (and asserting the read ends — a bounded loop).
fn page_to_the_end(
    store: &SqliteStore,
    view: ListingView,
    selector: Option<&Selector>,
    limit: usize,
) -> Vec<Vec<String>> {
    let mut pages = Vec::new();
    let mut after: Option<String> = None;
    for _ in 0..10_000 {
        let (rows, next) = store
            .list_runs(view, selector, after.as_deref(), limit, FIXTURE_CUTOFF)
            .unwrap();
        pages.push(
            rows.iter()
                .map(|r| r.run_id.as_str().to_string())
                .collect::<Vec<_>>(),
        );
        match next {
            Some(cursor) => after = Some(cursor),
            None => return pages,
        }
    }
    panic!("the listing never ended");
}

#[test]
fn a_selector_pages_every_match_when_the_newest_runs_do_not_match() {
    // Most of the newest Runs do NOT carry the label (only every third one
    // does, and the 20 newest carry none): a Selector page must be the
    // newest `limit` MATCHING rows, never the newest `limit` rows
    // intersected with the Selector (short pages that end the read early).
    let (_tmp, store) = store();
    let mut expected: Vec<String> = Vec::new();
    for index in 0..120u32 {
        let id = format!("run_M{index:04}");
        let matching = index < 100 && index % 3 == 0;
        let labels = if matching {
            vec![Label::bound("team", "core")]
        } else {
            vec![Label::bound("team", "edge")]
        };
        let anomalies: &[Anomaly] = if index % 2 == 0 {
            &[Anomaly::Breach]
        } else {
            &[]
        };
        insert(
            &store,
            shaped_owner(&id, "a", false, RunStatus::Active, anomalies, None),
            labels,
            RunLimits::default(),
        );
        if matching {
            expected.push(id);
        }
    }
    expected.reverse();
    let selector: Selector = "team=core".parse().unwrap();
    for (view, want) in [
        (ListingView::All, expected.clone()),
        (
            ListingView::Exceptions,
            // Even indexes carry the breach: every sixth index matches both.
            expected
                .iter()
                .filter(|id| id[5..].parse::<u32>().unwrap() % 2 == 0)
                .cloned()
                .collect::<Vec<_>>(),
        ),
    ] {
        let pages = page_to_the_end(&store, view, Some(&selector), 4);
        let listed: Vec<String> = pages.iter().flatten().cloned().collect();
        assert_eq!(
            listed,
            want,
            "{}: every match exactly once, newest first",
            view.as_str()
        );
        // Every page but the last is full; the last is non-empty (the
        // cursor ends exactly at exhaustion).
        let (last, full) = pages.split_last().unwrap();
        assert!(full.iter().all(|page| page.len() == 4), "{pages:?}");
        assert!(!last.is_empty() && last.len() <= 4, "{pages:?}");
        let counts = store
            .listing_counts(view, Some(&selector), FIXTURE_CUTOFF)
            .unwrap();
        assert_eq!(counts.listed, want.len() as u64);
    }
}

#[test]
fn an_exactly_full_final_page_carries_no_cursor() {
    // Four Runs at `--limit 2`: page two is full AND the last — its
    // `next_cursor` is null (no hint pointing at an empty third page).
    let (_tmp, store) = store();
    for id in ["run_Q1", "run_Q2", "run_Q3", "run_Q4"] {
        insert(
            &store,
            shaped_owner(id, "a", false, RunStatus::Active, &[], None),
            Vec::new(),
            RunLimits::default(),
        );
    }
    let pages = page_to_the_end(&store, ListingView::All, None, 2);
    assert_eq!(
        pages,
        vec![
            vec!["run_Q4".to_string(), "run_Q3".to_string()],
            vec!["run_Q2".to_string(), "run_Q1".to_string()],
        ],
        "two full pages, and the second ends the read"
    );
    // One Run per page past the end: the same exact-multiple rule at 1.
    let pages = page_to_the_end(&store, ListingView::All, None, 1);
    assert_eq!(pages.len(), 4, "{pages:?}");
    // A page larger than the set: one page, no cursor.
    let (rows, next) = store
        .list_runs(ListingView::All, None, None, 4, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(next, None);
}

#[test]
fn an_empty_store_lists_nothing() {
    let (_tmp, store) = store();
    for view in [ListingView::Exceptions, ListingView::All] {
        let (rows, next) = store
            .list_runs(view, None, None, 50, FIXTURE_CUTOFF)
            .unwrap();
        assert!(rows.is_empty());
        assert_eq!(next, None);
        let counts = store.listing_counts(view, None, FIXTURE_CUTOFF).unwrap();
        assert_eq!(counts.listed, 0);
        assert_eq!(counts.healthy_open, 0);
    }
}

#[test]
fn the_listing_queries_read_indexes_only_never_a_table_scan() {
    // The plans of the statements the store ACTUALLY runs (the same
    // constructors `list_runs`/`listing_counts` call), in every shape: both
    // views, with and without a cursor, with and without a Selector.
    let (_tmp, store) = store();
    listing_fixture(&store);
    let selector: Selector = "team=core,env=prod".parse().unwrap();
    let mut statements: Vec<(String, ListingStatement, bool)> = Vec::new();
    for view in [ListingView::Exceptions, ListingView::All] {
        for after in [None, Some("run_z")] {
            for chosen in [None, Some(&selector)] {
                let name = format!(
                    "page {} after={after:?} selector={}",
                    view.as_str(),
                    chosen.is_some()
                );
                let mut tail = listing_page_tail(view, chosen, after, FIXTURE_CUTOFF, 51);
                tail.sql = format!("SELECT {RUN_COLUMNS} {RUN_FROM} {}", tail.sql);
                statements.push((name, tail, true));
            }
        }
        for chosen in [None, Some(&selector)] {
            statements.push((
                format!("count {} selector={}", view.as_str(), chosen.is_some()),
                listing_listed_count(view, chosen, FIXTURE_CUTOFF),
                true,
            ));
        }
    }
    for chosen in [None, Some(&selector)] {
        statements.push((
            format!("count healthy selector={}", chosen.is_some()),
            listing_healthy_count(chosen),
            false,
        ));
    }
    for (name, statement, has_ended_arm) in statements {
        let mut stmt = store
            .conn()
            .prepare(&format!("EXPLAIN QUERY PLAN {}", statement.sql))
            .unwrap();
        let plan: Vec<String> = stmt
            .query_map(rusqlite::params_from_iter(statement.params), |row| {
                row.get::<_, String>(3)
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(!plan.is_empty(), "{name}: the plan rendered");
        // The gate: no plan line walks the `runs` table (by its name or the
        // outer read's `r` alias) except through one of the v16 listing
        // indexes — a bare `SCAN runs` / `SCAN r`, or a walk of the primary
        // key's autoindex, reads every Run.
        for line in &plan {
            let scans_runs = line == "SCAN runs"
                || line == "SCAN r"
                || line.starts_with("SCAN runs ")
                || line.starts_with("SCAN r ");
            let through_a_listing_index = [
                "idx_runs_open",
                "idx_runs_exception",
                "idx_runs_ended_at",
                "idx_runs_healthy",
            ]
            .iter()
            .any(|index| line.contains(index));
            assert!(
                !scans_runs || through_a_listing_index,
                "{name} table-scans runs: {line} (full plan: {plan:?})"
            );
        }
        // Story 24-4: the healthy count is index-only (a covering read of
        // its partial index, never a `runs` row).
        if name == "count healthy selector=false" {
            assert!(
                plan.iter()
                    .any(|line| line.contains("COVERING INDEX idx_runs_healthy")),
                "{name}: the healthy count must be index-only: {plan:?}"
            );
        }
        // And every statement with an ended arm reads it through the window
        // index (the exception index alone would walk every historical
        // anomalous row).
        if has_ended_arm {
            assert!(
                plan.iter().any(|line| line.contains("idx_runs_ended_at")),
                "{name}: the ended arm must ride idx_runs_ended_at: {plan:?}"
            );
        }
    }
}

#[test]
fn a_v15_state_dir_migrates_to_v16_and_the_listing_reads_it() {
    // Rebuild a genuine v15 shape (v16 adds only the three partial
    // indexes): drop them and stamp 15, then reopen — the v16 step runs,
    // stamps 16, and the listing reads the migrated store.
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("state.db");
    {
        let store = SqliteStore::open(&db).unwrap();
        store
            .conn()
            .execute_batch(
                "ALTER TABLE agent_runtime DROP COLUMN shim_socket; \
                 ALTER TABLE agent_runtime DROP COLUMN shim_launch_id;",
            )
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V28_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V32_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::retention_sqlite::UNDO_V31_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::lease_sqlite::UNDO_V30_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::host_sqlite::UNDO_V29_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::reconcile_sqlite::UNDO_V26_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::retention_sqlite::UNDO_V25_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::retention_sqlite::UNDO_V24_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V23_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V22_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V21_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V20_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V19_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::proxy_sqlite::UNDO_V18_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(
                "DROP INDEX idx_runs_open; \
                 DROP INDEX idx_runs_exception; \
                 DROP INDEX idx_runs_ended_at; \
                 PRAGMA user_version = 15;",
            )
            .unwrap();
    }
    let reopened = SqliteStore::open(&db).unwrap();
    let version: i64 = reopened
        .conn()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    // The v16 step ran (and every later one: v17 is additive).
    assert_eq!(version, SCHEMA_VERSION);
    for index in ["idx_runs_open", "idx_runs_exception", "idx_runs_ended_at"] {
        let present: i64 = reopened
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                [index],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(present, 1, "{index}");
    }
}

#[test]
fn the_v15_step_lists_an_instance_whose_config_cannot_be_read_or_parsed_as_pending() {
    // Cites int-n68abx#ac1.
    // The pending-list source reads the REAL instance layer. A config.toml
    // that cannot be read (a directory where the file goes) or parsed (not
    // TOML) contributes no key — the instance is listed exactly like one
    // whose config is missing, and the open's Stage 2 then fails closed on
    // it (the domain crash drill pins that half). A malformed VALUE is
    // PRESENT: that instance is not pending (spec 21-3, Transaction A).
    let tmp = TempDir::new().unwrap();
    let conn = crate::store::create_v11_for_test(&tmp.path().join("state.db"));
    let home_of = |name: &str| {
        let home = tmp.path().join("homes").join(name);
        std::fs::create_dir_all(&home).unwrap();
        home
    };
    let missing = home_of("missing");
    let explicit = home_of("explicit");
    std::fs::write(
        explicit.join("config.toml"),
        "[budget]\nbreach_action = \"warn\"\n",
    )
    .unwrap();
    let unreadable = home_of("unreadable");
    std::fs::create_dir_all(unreadable.join("config.toml")).unwrap();
    let unparseable = home_of("unparseable");
    std::fs::write(
        unparseable.join("config.toml"),
        "this is = = not valid toml\n",
    )
    .unwrap();
    let malformed = home_of("malformed");
    std::fs::write(
        malformed.join("config.toml"),
        "[budget]\nbreach_action = \"bogus\"\n",
    )
    .unwrap();
    let homes = [
        (&missing, "missing"),
        (&explicit, "explicit"),
        (&unreadable, "unreadable"),
        (&unparseable, "unparseable"),
        (&malformed, "malformed"),
    ];
    for (index, (home, name)) in homes.iter().enumerate() {
        conn.execute(
            "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
             updated_at) VALUES (?1, ?2, 'mock', 'registered', ?3, 't', 't')",
            rusqlite::params![(index + 1) as i64, *name, home.to_string_lossy()],
        )
        .unwrap();
    }
    migrate_v12(&conn, &NoLegacy).unwrap();
    migrate_v13(&conn).unwrap();
    migrate_v14(&conn).unwrap();
    migrate_v15(
        &conn,
        &crate::domain::registry_policy::RegistryBreachDefault,
    )
    .unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT i.name FROM breach_default_upgrade b \
             JOIN agent_instances i ON i.id = b.instance_id ORDER BY i.name",
        )
        .unwrap();
    let pending: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    drop(stmt);
    assert_eq!(
        pending,
        ["missing", "unparseable", "unreadable"],
        "only the instances without a key are pending; a malformed VALUE is present"
    );
}

#[test]
fn the_view_sql_matches_the_specification_predicates_row_by_row() {
    // The pure predicates in `domain/runs/listing.rs` are the views'
    // specification; the SQL arms (the partial indexes' reads) are the
    // implementation. Seed EVERY row shape the views distinguish and
    // cross-check the SQL's answer against the oracle, row by row — a
    // planner or arm change that drifts from the spec fails here.
    use crate::domain::runs::listing::{in_all_view, is_exception, is_healthy_open};

    let (_tmp, store) = store();
    let mut expected_exceptions = Vec::new();
    let mut expected_all = Vec::new();
    let mut expected_healthy = 0u64;
    let shapes: &[(&str, RunStatus, &[Anomaly], Option<&str>)] = &[
        ("active-clean", RunStatus::Active, &[], None),
        ("active-breach", RunStatus::Active, &[Anomaly::Breach], None),
        ("active-failed", RunStatus::Active, &[Anomaly::Failed], None),
        ("held", RunStatus::Held, &[], None),
        ("silent", RunStatus::Silent, &[], None),
        ("stale", RunStatus::Stale, &[], None),
        (
            "ended-clean-new",
            RunStatus::Ended,
            &[],
            Some("2026-11-10T00:00:00Z"),
        ),
        (
            "ended-clean-old",
            RunStatus::Ended,
            &[],
            Some("2026-10-01T00:00:00Z"),
        ),
        (
            "ended-failed-new",
            RunStatus::Ended,
            &[Anomaly::Failed],
            Some("2026-11-10T00:00:00Z"),
        ),
        (
            "ended-breach-old",
            RunStatus::Ended,
            &[Anomaly::Breach],
            Some("2026-10-01T00:00:00Z"),
        ),
        ("ended-null-at", RunStatus::Ended, &[Anomaly::Failed], None),
    ];
    for (index, (label, status, anomalies, ended_at)) in shapes.iter().enumerate() {
        let id = format!("run_P{index:03}{label}");
        insert(
            &store,
            shaped_owner(&id, "a", false, *status, anomalies, *ended_at),
            Vec::new(),
            RunLimits::default(),
        );
        let anomalies_text = Anomaly::encode(anomalies);
        if is_exception(status.as_str(), &anomalies_text, *ended_at, FIXTURE_CUTOFF) {
            expected_exceptions.push(id.clone());
        }
        if in_all_view(status.as_str(), *ended_at, FIXTURE_CUTOFF) {
            expected_all.push(id.clone());
        }
        if is_healthy_open(status.as_str(), &anomalies_text) {
            expected_healthy += 1;
        }
    }
    let (rows, _) = store
        .list_runs(ListingView::Exceptions, None, None, 50, FIXTURE_CUTOFF)
        .unwrap();
    let mut listed: Vec<String> = rows
        .into_iter()
        .map(|r| r.run_id.as_str().to_string())
        .collect();
    listed.sort();
    expected_exceptions.sort();
    assert_eq!(listed, expected_exceptions);
    let (rows, _) = store
        .list_runs(ListingView::All, None, None, 50, FIXTURE_CUTOFF)
        .unwrap();
    let mut listed: Vec<String> = rows
        .into_iter()
        .map(|r| r.run_id.as_str().to_string())
        .collect();
    listed.sort();
    expected_all.sort();
    assert_eq!(listed, expected_all);
    let counts = store
        .listing_counts(ListingView::All, None, FIXTURE_CUTOFF)
        .unwrap();
    assert_eq!(counts.healthy_open, expected_healthy);
    assert_eq!(counts.listed, expected_all.len() as u64);
}

#[test]
fn the_v17_step_adds_the_tokens_table_and_its_three_indexes() {
    // Story 22-1: `tokens` with its CHECKs and the three indexes.
    let (_tmp, store) = store();
    const { assert!(SCHEMA_VERSION >= 17, "tokens is the v17 step") };
    for (kind, name) in [
        ("table", "tokens"),
        ("index", "idx_tokens_run"),
        ("index", "idx_tokens_active"),
        ("index", "idx_tokens_issued_by"),
    ] {
        let present: i64 = store
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = ?1 AND name = ?2",
                [kind, name],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(present, 1, "{name}");
    }
    // A hash of the wrong length and an unknown class or state are refused.
    store
        .conn()
        .execute_batch(
            "INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
         VALUES ('run_T', 'announced', 'active', 't', 't')",
        )
        .unwrap();
    for (hash, class, state) in [
        ("x'00'", "'run'", "'active'"),
        ("zeroblob(32)", "'bogus'", "'active'"),
        ("zeroblob(32)", "'run'", "'bogus'"),
    ] {
        let refused = store.conn().execute_batch(&format!(
            "INSERT INTO tokens (token_hash, token_id, class, run_id, state, issued_at) \
             VALUES ({hash}, 'id', {class}, 'run_T', {state}, 't')"
        ));
        assert!(refused.is_err(), "{hash} {class} {state}");
    }
}

#[test]
fn a_v16_state_dir_migrates_to_v17_and_a_live_run_keeps_running_without_a_key() {
    // Story 22-1: rebuild the v16 shape (v17 adds only `tokens` and its
    // indexes): drop them and stamp 16, with a live supervised Run; reopen
    // — the v17 step runs, stamps 17, and the Run is untouched with no
    // credential (no backfill).
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("state.db");
    {
        let store = SqliteStore::open(&db).unwrap();
        store
            .conn()
            .execute_batch(
                "ALTER TABLE agent_runtime DROP COLUMN shim_socket; \
                 ALTER TABLE agent_runtime DROP COLUMN shim_launch_id;",
            )
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V28_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V32_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::retention_sqlite::UNDO_V31_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::lease_sqlite::UNDO_V30_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::host_sqlite::UNDO_V29_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::reconcile_sqlite::UNDO_V26_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::retention_sqlite::UNDO_V25_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::retention_sqlite::UNDO_V24_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V23_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V22_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V21_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V20_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V19_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(crate::store::proxy_sqlite::UNDO_V18_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (1, 'a', 'mock', 'running', '/h', 't', 't'); \
                 INSERT INTO runs (run_id, control_depth, status, instance_id, process_owner, \
                 created_at, updated_at) VALUES ('run_LIVE', 'supervised', 'active', 1, 1, \
                 't', 't'); \
                 DROP INDEX idx_tokens_run; DROP INDEX idx_tokens_active; \
                 DROP INDEX idx_tokens_issued_by; DROP TABLE tokens; \
                 PRAGMA user_version = 16;",
            )
            .unwrap();
    }
    let reopened = SqliteStore::open(&db).unwrap();
    let version: i64 = reopened
        .conn()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    let run = RunId::from_wire("run_LIVE");
    assert_eq!(
        reopened.run_record(&run).unwrap().unwrap().status,
        RunStatus::Active
    );
    assert!(reopened.run_tokens(&run).unwrap().is_empty(), "no backfill");
    assert!(reopened.active_key_rows().unwrap().is_empty());
    // Reopening at v17 runs nothing again (idempotent).
    drop(reopened);
    let again = SqliteStore::open(&db).unwrap();
    assert!(again.run_tokens(&run).unwrap().is_empty());
}

#[test]
fn the_sweep_statements_read_only_their_partial_indexes() {
    // Story 23-2: the sweeper must stay cheap at 100,000 open Runs — each
    // of its reads walks a partial index, never the `runs` table.
    let (_tmp, store) = store();
    for (name, sql, index) in [
        (
            "lease",
            crate::store::runs_sqlite::SWEEP_LEASE_SQL,
            "idx_runs_lease",
        ),
        (
            "inactive",
            crate::store::runs_sqlite::SWEEP_INACTIVE_SQL,
            "idx_runs_activity",
        ),
        (
            "inactive-children",
            crate::store::runs_sqlite::SWEEP_INACTIVE_CHILDREN_SQL,
            "idx_runs_activity",
        ),
        (
            "silent",
            crate::store::runs_sqlite::SWEEP_SILENT_SQL,
            "idx_runs_activity",
        ),
    ] {
        let mut stmt = store
            .conn()
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let plan: Vec<String> = stmt
            .query_map(rusqlite::params!["2026-11-13T00:00:00Z", 10], |row| {
                row.get::<_, String>(3)
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert!(
            plan.iter().any(|line| line.contains(index)),
            "{name}: {plan:?}"
        );
        assert!(
            !plan
                .iter()
                .any(|line| line == "SCAN runs" || line.starts_with("SCAN runs ")),
            "{name}: a bare scan: {plan:?}"
        );
    }
}

#[test]
fn the_parked_runs_read_ends_with_the_reaches_proxy_test_verbatim() {
    let parked = crate::store::runs_sqlite::PARKED_RUNS_SQL;
    let reaches = crate::store::runs_sqlite::REACHES_PROXY_SQL;
    assert!(
        parked.ends_with(&format!("AND {reaches}")),
        "{parked}\n{reaches}"
    );
}

#[test]
fn the_parked_runs_read_walks_small_tables_and_partial_indexes() {
    // The sweep reads the parked Runs every tick: the paused-agent arm
    // rides `idx_runs_open_owner` and the walk down rides `idx_runs_parent`,
    // never a scan of the whole `runs` table.
    let (_tmp, store) = store();
    let mut stmt = store
        .conn()
        .prepare(&format!(
            "EXPLAIN QUERY PLAN {}",
            crate::store::runs_sqlite::PARKED_RUNS_SQL
        ))
        .unwrap();
    let plan: Vec<String> = stmt
        .query_map(rusqlite::params![8], |row| row.get::<_, String>(3))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(
        plan.iter().any(|line| line.contains("idx_runs_open_owner")),
        "{plan:?}"
    );
    assert!(
        plan.iter()
            .any(|line| line.contains("idx_runs_open_parent") || line.contains("idx_runs_parent")),
        "{plan:?}"
    );
    assert!(
        plan.iter()
            .any(|line| line.contains("idx_runs_open_parent")),
        "expected partial index idx_runs_open_parent in PARKED_RUNS_SQL: {plan:?}"
    );
    let mut silent_stmt = store
        .conn()
        .prepare(&format!(
            "EXPLAIN QUERY PLAN {}",
            crate::store::runs_sqlite::SWEEP_HAS_SILENT_SQL
        ))
        .unwrap();
    let silent_plan: Vec<String> = silent_stmt
        .query_map([], |row| row.get::<_, String>(3))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(
        silent_plan
            .iter()
            .any(|line| line.contains("idx_runs_open_silent")),
        "SWEEP_HAS_SILENT_SQL should ride idx_runs_open_silent: {silent_plan:?}"
    );
    // Every scan is of a small table (`d`, `l`), a CTE, or the open-owner
    // index; the `runs` rows (`r`, `c`, `runs`) are only ever searched.
    let scans: Vec<&String> = plan
        .iter()
        .filter(|line| line.starts_with("SCAN "))
        .collect();
    assert!(
        scans.iter().all(|line| {
            line.starts_with("SCAN d ")
                || line.starts_with("SCAN l ")
                || *line == "SCAN stands"
                || *line == "SCAN b"
                || line.contains("idx_runs_open_owner")
        }),
        "a scan of the Run table: {plan:?}"
    );
}

#[test]
fn the_kept_runs_read_rides_the_open_run_indexes_and_never_walks_history() {
    // Cites int-rd9ajj#ac2
    // The sweep reads the kept Runs every tick: each arm rides a named
    // index, and the walk up looks each Run up by id.
    let (_tmp, store) = store();
    let mut stmt = store
        .conn()
        .prepare(&format!(
            "EXPLAIN QUERY PLAN {}",
            crate::store::runs_sqlite::KEPT_FROM_BELOW_SQL
        ))
        .unwrap();
    let at = "2026-11-13T00:00:00Z";
    let plan: Vec<String> = stmt
        .query_map(rusqlite::params![at, at, "[]", 8], |row| {
            row.get::<_, String>(3)
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for wanted in [
        "idx_runs_activity (last_activity_at>?)",
        "idx_runs_lease (lease_expires_at>?)",
        "idx_runs_instance (instance_id=? AND status=?)",
    ] {
        assert!(
            plan.iter().any(|line| line.contains(wanted)),
            "{wanted}: {plan:?}"
        );
    }
    assert!(
        !plan.iter().any(|line| line.contains("idx_runs_parent")),
        "ended children are read through it: {plan:?}"
    );
    // The only scans are of the small instance table, the parameter list and
    // the walk's own rows.
    assert!(
        plan.iter()
            .filter(|line| line.starts_with("SCAN "))
            .all(|line| line == "SCAN a"
                || line.starts_with("SCAN a USING COVERING INDEX")
                || line.starts_with("SCAN p VIRTUAL TABLE")),
        "{plan:?}"
    );
}

#[test]
fn the_sweep_silences_expired_and_idle_runs_ends_long_silent_ones_and_never_touches_a_process() {
    use crate::domain::runs::lease::{note_activity, sweep, LeaseOptions, SweepScope};
    use crate::domain::runs::ops::RunChanges;
    let (_tmp, store) = store();
    let now = crate::time::parse_rfc3339("2026-11-13T12:00:00Z")
        .unwrap()
        .0;
    let old = "2026-11-13T09:00:00Z";
    let recent = "2026-11-13T11:59:30Z";
    let mut owner = record("owner", None, "a", true);
    owner.updated_at = old.to_string();
    insert(&store, owner, Vec::new(), RunLimits::default());
    for id in ["idle", "expired", "fresh", "leased"] {
        let mut run = record(id, None, "b", false);
        // The inactivity pass reads wire Runs by default; the Lease pass
        // reads any depth.
        run.control_depth = ControlDepth::Wire;
        insert(&store, run, Vec::new(), RunLimits::default());
    }
    let mut long_silent = record("long_silent", None, "b", false);
    long_silent.status = RunStatus::Silent;
    long_silent.updated_at = old.to_string();
    insert(&store, long_silent, Vec::new(), RunLimits::default());
    let id = |raw: &str| RunId::from_wire(raw);
    // The owner, idle for hours, holds nothing the sweeper reads.
    store.touch_run_activity(&id("owner"), old).unwrap();
    store.touch_run_activity(&id("idle"), old).unwrap();
    store
        .set_run_lease(&id("expired"), Some("2026-11-13T11:59:00Z"), Some(recent))
        .unwrap();
    store.touch_run_activity(&id("fresh"), recent).unwrap();
    store
        .set_run_lease(&id("leased"), Some("2026-11-13T12:00:30Z"), Some(old))
        .unwrap();
    store.touch_run_activity(&id("long_silent"), old).unwrap();

    let changes = sweep(&store, &LeaseOptions::default(), SweepScope::Wire, now).unwrap();
    let status = |raw: &str| store.run_record(&id(raw)).unwrap().unwrap().status;
    assert_eq!(
        status("owner"),
        RunStatus::Active,
        "a process is its heartbeat"
    );
    assert_eq!(
        status("idle"),
        RunStatus::Silent,
        "no Lease, idle past the window"
    );
    assert_eq!(status("expired"), RunStatus::Silent, "the Lease expired");
    assert_eq!(status("fresh"), RunStatus::Active, "recent traffic");
    assert_eq!(
        status("leased"),
        RunStatus::Active,
        "a live Lease wins over old activity"
    );
    let ended = store.run_record(&id("long_silent")).unwrap().unwrap();
    assert_eq!(ended.status, RunStatus::Ended);
    assert_eq!(ended.end_cause.as_deref(), Some("silent-window"));
    // Two silent markings and one end: three events, no more.
    assert_eq!(changes.events.len(), 3, "{:?}", changes.events);
    // A silent marking raises `going-silent` and names when the Run ends
    // (the sweep time plus the 60-minute silent window); the end event
    // carries neither.
    for marked in ["idle", "expired"] {
        let record = store.run_record(&id(marked)).unwrap().unwrap();
        assert_eq!(record.anomalies, vec![Anomaly::GoingSilent], "{marked}");
        let event = changes
            .events
            .iter()
            .find(|event| event.run_id == id(marked))
            .unwrap();
        assert_eq!(event.status, RunStatus::Silent);
        assert_eq!(event.anomalies, vec![Anomaly::GoingSilent]);
        assert_eq!(
            event.silent_ends_at.as_deref(),
            Some("2026-11-13T13:00:00Z"),
            "{marked}"
        );
    }
    assert!(
        ended.anomalies.is_empty(),
        "an ended Run keeps no going-silent"
    );
    let end_event = changes
        .events
        .iter()
        .find(|event| event.change == RunEventKind::Ended)
        .unwrap();
    assert!(end_event.anomalies.is_empty() && end_event.silent_ends_at.is_none());

    // Activity lifts a silent Run back to active (one event) and extends
    // its Lease; it never revives an ended one.
    let mut lifted = RunChanges::default();
    note_activity(
        &store,
        &mut lifted,
        &id("expired"),
        &LeaseOptions::default(),
        now,
        false,
    )
    .unwrap();
    assert_eq!(status("expired"), RunStatus::Active);
    assert_eq!(lifted.events.len(), 1);
    // Returning to `active` clears the Anomaly in the same event.
    assert!(lifted.events[0].anomalies.is_empty());
    assert!(store
        .run_record(&id("expired"))
        .unwrap()
        .unwrap()
        .anomalies
        .is_empty());
    let (lease, activity) = store.run_lease(&id("expired")).unwrap();
    assert_eq!(lease.as_deref(), Some("2026-11-13T12:01:00Z"));
    assert_eq!(activity.as_deref(), Some("2026-11-13T12:00:00Z"));
    let mut nothing = RunChanges::default();
    note_activity(
        &store,
        &mut nothing,
        &id("long_silent"),
        &LeaseOptions::default(),
        now,
        true,
    )
    .unwrap();
    assert_eq!(status("long_silent"), RunStatus::Ended);
    assert!(nothing.events.is_empty());
    // A second sweep at the same instant changes nothing more.
    let again = sweep(&store, &LeaseOptions::default(), SweepScope::Wire, now).unwrap();
    assert!(again.events.is_empty(), "{:?}", again.events);
}

/// One Run of the sweep-scope table: a depth, whether it owns a process,
/// whether it holds a Lease.
fn scoped_run(
    store: &SqliteStore,
    id: &str,
    depth: ControlDepth,
    owner: bool,
    lease: Option<&str>,
) -> RunId {
    let mut run = record(id, None, "a", owner);
    run.control_depth = depth;
    run.process_owner = owner;
    insert(store, run, Vec::new(), RunLimits::default());
    let run_id = RunId::from_wire(id);
    store
        .set_run_lease(&run_id, lease, Some("2026-11-13T09:00:00Z"))
        .unwrap();
    run_id
}

#[test]
fn the_sweep_scope_pins_which_depths_and_lease_states_the_inactivity_pass_reads() {
    use crate::domain::runs::lease::SweepScope;
    // Every depth × owner × Lease combination, all idle for hours, all
    // past a live Lease's expiry when they hold one is NOT the question:
    // the Lease is live (`2026-11-13T13:00:00Z`) so only the inactivity
    // pass can read a Run here.
    let (_tmp, store) = store();
    let live = Some("2026-11-13T13:00:00Z");
    let mut idle_without_lease = Vec::new();
    for (name, depth, owner, lease) in [
        ("wire", ControlDepth::Wire, false, None),
        ("announced_child", ControlDepth::Announced, false, None),
        ("observed_child", ControlDepth::Observed, false, None),
        ("supervised_owner", ControlDepth::Supervised, true, None),
        ("wire_leased", ControlDepth::Wire, false, live),
        ("announced_leased", ControlDepth::Announced, false, live),
        ("observed_leased", ControlDepth::Observed, false, live),
    ] {
        scoped_run(&store, name, depth, owner, lease);
        if lease.is_none() {
            idle_without_lease.push(name);
        }
    }
    let read = |scope: SweepScope| -> Vec<String> {
        let mut ids: Vec<String> = store
            .runs_going_silent("2026-11-13T12:00:00Z", "2026-11-13T11:45:00Z", scope, 100)
            .unwrap()
            .into_iter()
            .map(|id| id.as_str().to_string())
            .collect();
        ids.sort();
        ids
    };
    // Process-owning Runs are never read, and a Run holding a Lease is read
    // only when the Lease lapses (not here): under `wire` only the wire Run;
    // opened children join under `wire-and-children`.
    assert_eq!(read(SweepScope::Wire), vec!["wire"]);
    assert_eq!(
        read(SweepScope::WireAndChildren),
        vec!["announced_child", "observed_child", "wire"]
    );
    // The Lease pass reads every depth the same under both scopes.
    for scope in SweepScope::ALL {
        let mut lapsed: Vec<String> = store
            .runs_going_silent("2026-11-13T14:00:00Z", "2026-11-13T00:00:00Z", scope, 100)
            .unwrap()
            .into_iter()
            .map(|id| id.as_str().to_string())
            .collect();
        lapsed.sort();
        assert_eq!(
            lapsed,
            vec!["announced_leased", "observed_leased", "wire_leased"],
            "{scope:?}"
        );
    }
    assert_eq!(
        idle_without_lease,
        vec![
            "wire",
            "announced_child",
            "observed_child",
            "supervised_owner"
        ]
    );
}

#[test]
fn a_silent_run_stays_silent_until_the_window_and_a_hold_or_a_call_clears_going_silent() {
    use crate::domain::runs::lease::{note_activity, sweep, LeaseOptions, SweepScope};
    use crate::domain::runs::ops::{move_to, RunChanges};
    let (_tmp, store) = store();
    let id = scoped_run(&store, "w", ControlDepth::Wire, false, None);
    let now = crate::time::parse_rfc3339("2026-11-13T12:00:00Z")
        .unwrap()
        .0;
    let options = LeaseOptions {
        wire_inactivity_secs: 600,
        silent_window_secs: 1_200,
        ..LeaseOptions::default()
    };
    let changes = sweep(&store, &options, SweepScope::Wire, now).unwrap();
    assert_eq!(changes.events.len(), 1);
    assert_eq!(
        changes.events[0].silent_ends_at.as_deref(),
        Some("2026-11-13T12:20:00Z"),
        "the sweep time plus THIS window"
    );
    // Held (an Operator hold on a silent Run) leaves `silent`: no Anomaly.
    let mut moved = RunChanges::default();
    let record = store.run_record(&id).unwrap().unwrap();
    let anomalies = record.anomalies.clone();
    move_to(
        &store,
        &mut moved,
        record,
        RunStatus::Held,
        anomalies,
        Some("hold by operator".to_string()),
        "2026-11-13T12:00:05Z",
    )
    .unwrap();
    let held = store.run_record(&id).unwrap().unwrap();
    assert_eq!(held.status, RunStatus::Held);
    assert!(held.anomalies.is_empty(), "{:?}", held.anomalies);
    // A Run that is `silent` and gets activity is `active` and clean.
    let mut again = RunChanges::default();
    let record = store.run_record(&id).unwrap().unwrap();
    move_to(
        &store,
        &mut again,
        record,
        RunStatus::Silent,
        vec![Anomaly::GoingSilent],
        None,
        "2026-11-13T12:01:00Z",
    )
    .unwrap();
    let mut lifted = RunChanges::default();
    note_activity(&store, &mut lifted, &id, &options, now + 90, false).unwrap();
    let back = store.run_record(&id).unwrap().unwrap();
    assert_eq!(back.status, RunStatus::Active);
    assert!(back.anomalies.is_empty());
    assert_eq!(lifted.events.len(), 1);
    assert_eq!(lifted.events[0].change, RunEventKind::StatusChanged);
}

#[test]
fn a_stale_opened_child_is_not_silenced_under_the_default_scope() {
    // A Run whose last activity is long past (schema 20 once seeded it
    // from `updated_at`, so a child open at the upgrade looked idle at the
    // first sweep). Under the default scope only a stale WIRE Run is
    // silenced; the child is read only under `wire-and-children`.
    use crate::domain::runs::lease::{sweep, LeaseOptions, SweepScope};
    let (_tmp, store) = store();
    for (name, depth) in [
        ("seeded_wire", ControlDepth::Wire),
        ("seeded_child", ControlDepth::Announced),
    ] {
        let mut run = record(name, None, "a", false);
        run.control_depth = depth;
        run.updated_at = "2026-11-12T10:00:00Z".to_string();
        insert(&store, run, Vec::new(), RunLimits::default());
        // A stale last activity, no Lease.
        store
            .touch_run_activity(&RunId::from_wire(name), "2026-11-12T10:00:00Z")
            .unwrap();
    }
    let now = crate::time::parse_rfc3339("2026-11-13T12:00:00Z")
        .unwrap()
        .0;
    let status = |name: &str| {
        store
            .run_record(&RunId::from_wire(name))
            .unwrap()
            .unwrap()
            .status
    };
    sweep(&store, &LeaseOptions::default(), SweepScope::Wire, now).unwrap();
    assert_eq!(status("seeded_wire"), RunStatus::Silent);
    assert_eq!(
        status("seeded_child"),
        RunStatus::Active,
        "an opened child is not swept by default"
    );
    sweep(
        &store,
        &LeaseOptions::default(),
        SweepScope::WireAndChildren,
        now,
    )
    .unwrap();
    assert_eq!(status("seeded_child"), RunStatus::Silent);
}

#[test]
fn a_run_opened_and_never_called_starts_with_its_creation_as_its_last_activity() {
    // `last_activity_at` used to be NULL until a call or heartbeat, and a
    // NULL never compares as idle: a child opened and never called was
    // missed by the `wire-and-children` inactivity pass for good. Every
    // open Run is now stamped at creation; an ended one has no activity.
    use crate::domain::runs::lease::{sweep, LeaseOptions, SweepScope};
    let (_tmp, store) = store();
    let created = "2026-11-12T10:00:00Z";
    for (name, depth, status) in [
        (
            "never_called_child",
            ControlDepth::Announced,
            RunStatus::Active,
        ),
        ("never_called_wire", ControlDepth::Wire, RunStatus::Active),
        ("ended_child", ControlDepth::Announced, RunStatus::Ended),
    ] {
        let mut run = record(name, None, "a", false);
        run.control_depth = depth;
        run.status = status;
        run.ended_at = (status == RunStatus::Ended).then(|| created.to_string());
        run.created_at = created.to_string();
        run.updated_at = created.to_string();
        insert(&store, run, Vec::new(), RunLimits::default());
    }
    let id = |name: &str| RunId::from_wire(name);
    assert_eq!(
        store.run_lease(&id("never_called_child")).unwrap(),
        (None, Some(created.to_string()))
    );
    assert_eq!(
        store.run_lease(&id("ended_child")).unwrap(),
        (None, None),
        "an ended Run has no activity"
    );
    let now = crate::time::parse_rfc3339("2026-11-13T12:00:00Z")
        .unwrap()
        .0;
    let status = |name: &str| store.run_record(&id(name)).unwrap().unwrap().status;
    // The default scope reads the wire Run only; the child is left alone.
    sweep(&store, &LeaseOptions::default(), SweepScope::Wire, now).unwrap();
    assert_eq!(status("never_called_wire"), RunStatus::Silent);
    assert_eq!(status("never_called_child"), RunStatus::Active);
    // The wider scope now reads the never-called child (its creation is
    // more than the idle window ago) and never the ended one.
    sweep(
        &store,
        &LeaseOptions::default(),
        SweepScope::WireAndChildren,
        now,
    )
    .unwrap();
    assert_eq!(status("never_called_child"), RunStatus::Silent);
    assert_eq!(status("ended_child"), RunStatus::Ended);
}

/// A store at `db` rebuilt to the v19 shape (v20 adds two columns and two
/// indexes; every later step is undone first), with `rows` run against it
/// and the version stamped 19, so the next open runs the v20 step.
fn v19_store_with(db: &std::path::Path, rows: &str) {
    let store = SqliteStore::open(db).unwrap();
    store
        .conn()
        .execute_batch(
            "ALTER TABLE agent_runtime DROP COLUMN shim_socket; \
             ALTER TABLE agent_runtime DROP COLUMN shim_launch_id;",
        )
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::runs_sqlite::UNDO_V28_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::runs_sqlite::UNDO_V32_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::retention_sqlite::UNDO_V31_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::lease_sqlite::UNDO_V30_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::host_sqlite::UNDO_V29_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::reconcile_sqlite::UNDO_V26_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::retention_sqlite::UNDO_V25_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::retention_sqlite::UNDO_V24_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::runs_sqlite::UNDO_V23_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::runs_sqlite::UNDO_V22_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::runs_sqlite::UNDO_V21_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(crate::store::runs_sqlite::UNDO_V20_FOR_TEST)
        .unwrap();
    store
        .conn()
        .execute_batch(&format!("{rows} PRAGMA user_version = 19;"))
        .unwrap();
}

#[test]
fn a_v19_state_dir_migrates_to_v20_seeding_activity_and_changing_no_run() {
    // Story 23-2: rebuild the v19 shape with an open and an ended Run;
    // reopen — the open Run's `last_activity_at` is the upgrade's time (not
    // its `updated_at`), the ended one has none, no Run holds a Lease, and
    // no status or depth moved.
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("state.db");
    v19_store_with(
        &db,
        "INSERT INTO runs (run_id, control_depth, wire_path, status, process_owner, \
         created_at, updated_at) VALUES \
         ('run_OPEN', 'wire', 1, 'active', 0, 't', '2026-11-12T10:00:00Z'), \
         ('run_DONE', 'wire', 1, 'ended', 0, 't', '2026-11-12T09:00:00Z');",
    );
    let before = crate::time::now_rfc3339();
    let reopened = SqliteStore::open(&db).unwrap();
    let after = crate::time::now_rfc3339();
    let version: i64 = reopened
        .conn()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    let open = RunId::from_wire("run_OPEN");
    let done = RunId::from_wire("run_DONE");
    let (lease, seeded) = reopened.run_lease(&open).unwrap();
    assert_eq!(lease, None);
    let seeded = seeded.expect("an open Run is seeded");
    assert!(
        before <= seeded && seeded <= after,
        "seeded {seeded} outside the upgrade [{before}, {after}]"
    );
    assert_eq!(reopened.run_lease(&done).unwrap(), (None, None));
    let record = reopened.run_record(&open).unwrap().unwrap();
    assert_eq!(record.status, RunStatus::Active);
    assert_eq!(record.control_depth.as_str(), "wire");
    assert_eq!(record.updated_at, "2026-11-12T10:00:00Z");
    assert_eq!(
        reopened.run_record(&done).unwrap().unwrap().status,
        RunStatus::Ended
    );
    assert_eq!(reopened.run_created_by(&open).unwrap(), None);
    // Reopening at v20 runs nothing again.
    drop(reopened);
    let again = SqliteStore::open(&db).unwrap();
    assert_eq!(
        again.run_lease(&open).unwrap().1.as_deref(),
        Some(seeded.as_str())
    );
}

#[test]
fn a_busy_wire_run_open_at_the_v20_upgrade_is_not_silenced_by_the_first_sweep() {
    // Cites int-0wa11z#ac1, int-0wa11z#ac2 (and the docs it backs, int-0wa11z#ac3).
    // Older builds never touched `updated_at` on a proxied call, so a busy
    // wire Run can read as last updated hours ago. The v20 step used to seed
    // `last_activity_at` from it, and the sweeper's first tick marked the
    // Run `silent`. The seed is now the upgrade's own time, in the stored
    // shape, so the first sweep leaves the Run alone and a fresh idle
    // window starts at the upgrade.
    use crate::domain::runs::lease::{sweep, LeaseOptions, SweepScope};
    let tmp = TempDir::new().unwrap();
    let db = tmp.path().join("state.db");
    let two_hours_ago = crate::time::format_rfc3339(crate::time::now_unix_secs() - 7_200);
    v19_store_with(
        &db,
        &format!(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, process_owner, \
             created_at, updated_at) VALUES \
             ('run_BUSY', 'wire', 1, 'active', 0, '{two_hours_ago}', '{two_hours_ago}');"
        ),
    );
    let before = crate::time::now_rfc3339();
    let store = SqliteStore::open(&db).unwrap();
    let after = crate::time::now_rfc3339();
    let busy = RunId::from_wire("run_BUSY");
    let options = LeaseOptions::default();
    // The first tick, a few seconds after the first start.
    sweep(
        &store,
        &options,
        SweepScope::Wire,
        crate::time::now_unix_secs() + 5,
    )
    .unwrap();
    let record = store.run_record(&busy).unwrap().unwrap();
    assert_eq!(record.status, RunStatus::Active, "not silenced at upgrade");
    assert!(
        !record.anomalies.contains(&Anomaly::GoingSilent),
        "no going-silent at upgrade: {:?}",
        record.anomalies
    );
    let seeded = store.run_lease(&busy).unwrap().1.expect("seeded");
    assert_ne!(seeded, two_hours_ago, "the seed is not `updated_at`");
    assert!(
        before <= seeded && seeded <= after,
        "seeded {seeded} outside the upgrade [{before}, {after}]"
    );
    let (seeded_unix, micros) = crate::time::parse_rfc3339(&seeded).unwrap();
    assert_eq!(micros, 0);
    assert_eq!(
        crate::time::format_rfc3339(seeded_unix),
        seeded,
        "the seed has the stored shape the sweep compares as text"
    );
    // The idle window still runs, from the upgrade.
    sweep(
        &store,
        &options,
        SweepScope::Wire,
        seeded_unix + options.wire_inactivity_secs + 1,
    )
    .unwrap();
    assert_eq!(
        store.run_record(&busy).unwrap().unwrap().status,
        RunStatus::Silent
    );
}

#[test]
fn corrupt_tokens_rows_read_as_named_corrupt_rows() {
    // The table's CHECKs refuse these rows at INSERT time; a row that is
    // somehow already on disk (an older writer without the CHECKs, an
    // external editor) must read as a NAMED CorruptRow naming its table
    // and the exact wording of what it does not recognize — never a
    // silent skip and never a raw backend error.
    let (_tmp, store) = store();
    store
        .conn()
        .execute_batch(
            "INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
         VALUES ('run_T', 'announced', 'active', 't', 't')",
        )
        .unwrap();
    for (hash, class, state, wording) in [
        ("x'00'", "'run'", "'active'", "a token hash is not 32 bytes"),
        (
            "zeroblob(32)",
            "'bogus'",
            "'active'",
            "unknown token class `bogus`",
        ),
        (
            "zeroblob(32)",
            "'run'",
            "'zombie'",
            "unknown token state `zombie`",
        ),
    ] {
        store
            .conn()
            .execute_batch(&format!(
                "PRAGMA ignore_check_constraints = ON; \
                 INSERT INTO tokens (token_hash, token_id, class, run_id, state, issued_at) \
                 VALUES ({hash}, 'id', {class}, 'run_T', {state}, 't'); \
                 PRAGMA ignore_check_constraints = OFF;"
            ))
            .unwrap();
        match store.run_tokens(&RunId::from_wire("run_T")) {
            Err(StoreError::CorruptRow { name, detail }) => {
                assert_eq!(name, "tokens", "the refusal names its own table");
                assert_eq!(
                    detail, wording,
                    "the detail is the exact wording of what was refused"
                );
            }
            other => panic!("expected a named CorruptRow refusal, got {other:?}"),
        }
        // The refusal hands the connection back free: no transaction is
        // left open behind it.
        store
            .conn()
            .execute_batch("BEGIN IMMEDIATE; COMMIT;")
            .expect("the refusal leaves no open transaction");
        store
            .conn()
            .execute_batch("DELETE FROM tokens WHERE run_id = 'run_T'")
            .unwrap();
    }
    // With the garbage gone a well-formed row reads back through the same
    // path, so the tampering left no trace.
    store
        .conn()
        .execute_batch(
            "INSERT INTO tokens (token_hash, token_id, class, run_id, state, issued_at) \
             VALUES (zeroblob(32), 'ok', 'run', 'run_T', 'active', 't')",
        )
        .unwrap();
    let rows = store.run_tokens(&RunId::from_wire("run_T")).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].token_id, "ok");
}

#[test]
fn the_v17_step_aside_leaves_no_open_transaction() {
    // The step's contract: when another process finished v17 while this one
    // waited on BEGIN IMMEDIATE, the loser rolls back and steps aside — the
    // connection must come back free, not holding a dangling transaction.
    // The open path itself never calls the step at 17, so the arm is pinned
    // by calling it directly on an already-migrated store.
    let (_tmp, store) = store();
    store
        .conn()
        .execute_batch(
            "INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
         VALUES ('run_T', 'announced', 'active', 't', 't'); \
         INSERT INTO tokens (token_hash, token_id, class, run_id, state, issued_at) \
         VALUES (zeroblob(32), 'ok', 'run', 'run_T', 'active', 't');",
        )
        .unwrap();
    let user_version = || -> i64 {
        store
            .conn()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap()
    };
    // Already migrated past 17 (to the current schema), so the step stands aside.
    let before = user_version();
    migrate_v17(store.conn()).unwrap();
    assert_eq!(user_version(), before, "the step-aside stamps nothing new");
    assert_eq!(
        store.run_tokens(&RunId::from_wire("run_T")).unwrap().len(),
        1,
        "the existing rows survive the step-aside"
    );
    store
        .conn()
        .execute_batch("BEGIN IMMEDIATE; COMMIT;")
        .unwrap();
}

#[test]
fn touch_wire_activity_extends_a_held_lease_and_leaves_a_process_owners_alone() {
    let (_tmp, store) = store();
    insert(
        &store,
        record("run_wire", None, "a", false),
        Vec::new(),
        RunLimits::default(),
    );
    insert(
        &store,
        record("run_owner", None, "b", true),
        Vec::new(),
        RunLimits::default(),
    );
    let (wire, owner) = (RunId::from_wire("run_wire"), RunId::from_wire("run_owner"));
    for run in [&wire, &owner] {
        store
            .set_run_lease(run, Some("2026-11-02T00:10:00Z"), None)
            .unwrap();
    }
    for run in [&wire, &owner] {
        assert!(store
            .touch_wire_activity(run, "2026-11-02T00:01:00Z", "2026-11-02T00:02:00Z")
            .unwrap());
    }
    // The announced Run's Lease follows the call; the process owner's is its
    // supervision's and only its activity moves.
    assert_eq!(
        store.run_lease(&wire).unwrap(),
        (
            Some("2026-11-02T00:02:00Z".to_string()),
            Some("2026-11-02T00:01:00Z".to_string())
        )
    );
    assert_eq!(
        store.run_lease(&owner).unwrap(),
        (
            Some("2026-11-02T00:10:00Z".to_string()),
            Some("2026-11-02T00:01:00Z".to_string())
        )
    );
    // Nothing is written for a Run that does not exist.
    assert!(!store
        .touch_wire_activity(&RunId::from_wire("run_nope"), "t", "t")
        .unwrap());
}

/// Insert one Run in the given shape (a Lease is set when `lease` names one).
fn shaped_run(
    store: &SqliteStore,
    id: &str,
    status: &str,
    depth: ControlDepth,
    owner: bool,
    lease: Option<&str>,
) {
    let mut run = record(id, None, "a", owner);
    run.instance = None;
    run.control_depth = depth;
    insert(store, run, Vec::new(), RunLimits::default());
    // The status is written raw so a value the code does not know can be
    // stored too.
    store
        .conn()
        .execute(
            "UPDATE runs SET status = ?2 WHERE run_id = ?1",
            rusqlite::params![id, status],
        )
        .unwrap();
    store
        .set_run_lease(&RunId::from_wire(id), lease, None)
        .unwrap();
}

#[test]
fn touch_wire_activity_takes_only_the_runs_that_need_nothing_more() {
    const AT: &str = "2026-11-02T00:01:00Z";
    const UNTIL: &str = "2026-11-02T00:02:00Z";
    const LEASE: &str = "2026-11-02T00:00:30Z"; // already expired
    let (_tmp, store) = store();
    let run = |id: &str| RunId::from_wire(id);
    // (status, depth, owner, lease, takes the fast path)
    let observed = ControlDepth::Observed;
    let announced = ControlDepth::Announced;
    let cases = [
        ("active", announced, false, None, true),
        ("active", announced, false, Some(LEASE), true),
        ("active", observed, false, None, true),
        ("active", observed, true, Some(LEASE), true),
        ("held", announced, false, Some(LEASE), true),
        ("stale", announced, false, Some(LEASE), true),
        ("silent", announced, false, None, false),
        ("silent", announced, false, Some(LEASE), false),
        ("ended", announced, false, Some(LEASE), false),
        ("active", observed, false, Some(LEASE), false),
        ("bogus", announced, false, None, false),
    ];
    for (n, (status, depth, owner, lease, fast)) in cases.into_iter().enumerate() {
        let id = format!("run_case{n}");
        shaped_run(&store, &id, status, depth, owner, lease);
        let before = store.run_lease(&run(&id)).unwrap();
        let took = store.touch_wire_activity(&run(&id), AT, UNTIL).unwrap();
        assert_eq!(
            took, fast,
            "{status} {depth:?} owner={owner} lease={lease:?}"
        );
        let after = store.run_lease(&run(&id)).unwrap();
        if !fast {
            assert_eq!(after, before, "a refused Run is written nothing: {id}");
        } else {
            let extended = lease.is_some() && !owner;
            assert_eq!(after.1.as_deref(), Some(AT));
            assert_eq!(
                after.0.as_deref(),
                if extended { Some(UNTIL) } else { lease }
            );
        }
    }
    // A row with a depth the code does not know is left for the full path,
    // which refuses it as corrupt.
    shaped_run(
        &store,
        "run_depth",
        "active",
        ControlDepth::Wire,
        false,
        None,
    );
    store
        .conn()
        .execute(
            "UPDATE runs SET control_depth = 'deep' WHERE run_id = 'run_depth'",
            [],
        )
        .unwrap();
    assert!(!store
        .touch_wire_activity(&run("run_depth"), AT, UNTIL)
        .unwrap());
    assert!(store.run_record(&run("run_depth")).is_err());
}

/// Every status, depth, owner and Lease shape: the one-statement path and
/// the full path (`note_wire_call` then `note_activity`) leave a twin store
/// with the same rows and the same events.
#[test]
fn the_fast_activity_path_matches_the_full_path_on_every_shape() {
    use crate::domain::runs::lease::{
        note_activity, note_call_activity, note_wire_call, LeaseOptions,
    };
    use crate::domain::runs::ops::RunChanges;
    const NOW: u64 = 1_800_000_000;
    let options = LeaseOptions::default();
    let (_t1, fast) = store();
    let (_t2, full) = store();
    let mut ids = Vec::new();
    let statuses = ["active", "held", "silent", "stale", "ended", "bogus"];
    let leases = [None, Some("2026-11-02T00:00:30Z")];
    for (s, status) in statuses.into_iter().enumerate() {
        for (d, depth) in ControlDepth::ALL.into_iter().enumerate() {
            for (o, owner) in [false, true].into_iter().enumerate() {
                for (l, lease) in leases.into_iter().enumerate() {
                    let id = format!("run_{s}_{d}_{o}_{l}");
                    for store in [&fast, &full] {
                        shaped_run(store, &id, status, depth, owner, lease);
                    }
                    ids.push(RunId::from_wire(&id));
                }
            }
        }
    }
    for id in &ids {
        let (mut a, mut b) = (RunChanges::default(), RunChanges::default());
        let one = note_call_activity(&fast, &mut a, id, &options, NOW);
        let two = note_wire_call(&full, &mut b, id, NOW)
            .and_then(|()| note_activity(&full, &mut b, id, &options, NOW, false));
        assert_eq!(one.is_err(), two.is_err(), "{id:?}");
        if one.is_ok() {
            assert_eq!(a.events.len(), b.events.len(), "{id:?}");
            assert_eq!(a.entries.len(), b.entries.len(), "{id:?}");
        }
        assert_eq!(
            fast.run_lease(id).unwrap(),
            full.run_lease(id).unwrap(),
            "{id:?}"
        );
        let status = |store: &SqliteStore| {
            store
                .conn()
                .query_row(
                    "SELECT status, control_depth FROM runs WHERE run_id = ?1",
                    [id.as_str()],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .unwrap()
        };
        assert_eq!(status(&fast), status(&full), "{id:?}");
    }
}

#[test]
fn the_fast_path_sql_lists_every_control_depth() {
    let depths = crate::domain::runs::ControlDepth::ALL
        .iter()
        .map(|depth| format!("'{}'", depth.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        super::TOUCH_WIRE_ACTIVITY_SQL.contains(&format!("control_depth IN ({depths})")),
        "the fast activity statement must list exactly ControlDepth::ALL: {}",
        super::TOUCH_WIRE_ACTIVITY_SQL
    );
}

#[test]
fn the_v32_upgrade_lifts_the_pause_latches_of_agents_that_are_not_paused() {
    // Cites int-n2jn9c#ac3.
    // A pause latched before the upgrade on an agent that runs (an Operator
    // resumed it, or it could not be paused) parked nothing then and parks
    // nothing after. One on a paused agent keeps parking.
    use crate::ports::PauseOutcome;
    let tmp = tempfile::tempdir().unwrap();
    let db = tmp.path().join("state.db");
    {
        let store = SqliteStore::open(&db).unwrap();
        let mut rows = String::new();
        // (agent, its state, its Run's status)
        for (name, state, status) in [
            ("running", "running", "active"),
            ("paused", "paused", "held"),
            ("crashed-paused", "failed", "held"),
        ] {
            rows.push_str(&format!(
                "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, \
                 updated_at) VALUES ('{name}', 'mock', '{state}', '/h', 't', 't'); \
                 INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
                 instance_id, process_owner, created_at, updated_at) VALUES ('run_{name}', \
                 'supervised', 1, '{status}', '', \
                 (SELECT id FROM agent_instances WHERE name = '{name}'), 1, 't', 't'); \
                 INSERT INTO run_latches (run_id, dimension, scope, action, latched_at) \
                 VALUES ('run_{name}', 'tokens', 'per-run', 'pause', 't'); "
            ));
        }
        // A Run with no agent: its pause is the proxy's own and stays.
        rows.push_str(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at) VALUES ('run_wire', 'wire', 1, 'active', \
             '', 0, 't', 't'); \
             INSERT INTO run_latches (run_id, dimension, scope, action, latched_at) \
             VALUES ('run_wire', 'tokens', 'per-run', 'pause', 't'); ",
        );
        store.conn().execute_batch(&rows).unwrap();
        store
            .conn()
            .execute_batch(crate::store::runs_sqlite::UNDO_V32_FOR_TEST)
            .unwrap();
        store
            .conn()
            .execute_batch("PRAGMA user_version = 31;")
            .unwrap();
    }
    let store = SqliteStore::open(&db).unwrap();
    let outcome = |run: &str| {
        store
            .pause_outcomes(&RunId::from_wire(run))
            .unwrap()
            .into_iter()
            .map(|(_, outcome)| outcome)
            .collect::<Vec<_>>()
    };
    assert_eq!(outcome("run_running"), vec![PauseOutcome::Resumed]);
    for parked in ["run_paused", "run_crashed-paused", "run_wire"] {
        assert!(outcome(parked).is_empty(), "{parked}");
    }
}
