//! Regression tests for Phase 4B GA Engine fixes:
//! - Issue #476: `created` RunEvent carries resolved `policies` before Policy events
//! - Issue #490: `Engine::run` / `ops::view` refuses corrupt instance name with `CorruptRow`
//! - ACP-in-Shim `subscribe_stdout` push frames + reconnect buffer

use hekma_engine::ports::StoreError;
use hekma_engine::{
    ChildRunRequest, Engine, EngineEvent, PolicyChange, PolicyLimits, RunActor, RunError,
    RunEventKind, RunLimits, RunParent, Selector,
};

#[test]
fn issue_476_child_run_created_event_carries_resolved_policies() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(Some(dir.path().to_path_buf())).unwrap();
    let b = engine.blocking();

    let mut policy_change = PolicyChange {
        name: "team-alpha".to_string(),
        selector: Some(Selector::parse("team=alpha").unwrap()),
        set: PolicyLimits::default(),
        clear: Vec::new(),
        rates: std::collections::BTreeMap::new(),
    };
    policy_change.set.tokens_per_run = Some(25_000);
    b.create_policy(policy_change, false).unwrap();

    // Register & start a mock-free parent via binding + announce, then open a child Run.
    b.create_binding(hekma_engine::BindingSpec {
        name: "b-476".to_string(),
        prefix: "/b476".to_string(),
        upstream: "https://api.openai.com".to_string(),
        labels: vec![("team".to_string(), "alpha".to_string())],
        custodied_key: None,
        identity_headers: None,
    })
    .unwrap();
    let issued = b
        .issue_binding_credential("b-476", hekma_engine::BindingCredentialClass::Announce)
        .unwrap();
    let cred = match b.announce_credential(issued.token.expose_secret()).unwrap() {
        hekma_engine::AnnounceCredentialState::Active(c) => c,
        other => panic!("expected active announce credential: {other:?}"),
    };
    let mut rx = engine.subscribe();
    let parent = b.announce(cred, "parent-476", Vec::new()).unwrap();

    let child = b
        .open_child_run_as(
            RunActor::Operator,
            ChildRunRequest {
                parent: RunParent::Run(parent.view.record.run_id.clone()),
                labels: vec![("team".to_string(), "alpha".to_string())],
                limits: RunLimits::default(),
                external_id: None,
                issue_credentials: false,
            },
        )
        .unwrap();

    let mut saw_parent_with_policy = false;
    let mut saw_child_with_policy = false;
    while let Ok(ev) = rx.try_recv() {
        if let EngineEvent::Run(run_ev) = ev {
            if run_ev.run_id == parent.view.record.run_id && run_ev.change == RunEventKind::Created
            {
                assert!(
                    run_ev.policies.iter().any(|p| p == "team-alpha"),
                    "Issue #476: Announced Created RunEvent must include resolved policy `team-alpha`, got {:?}",
                    run_ev.policies
                );
                saw_parent_with_policy = true;
            }
            if run_ev.run_id == child.view.record.run_id && run_ev.change == RunEventKind::Created {
                assert!(
                    run_ev.policies.iter().any(|p| p == "default"),
                    "Issue #476: Child Created RunEvent must include resolved policies, got {:?}",
                    run_ev.policies
                );
                saw_child_with_policy = true;
            }
        }
    }
    assert!(
        saw_parent_with_policy,
        "must observe Created RunEvent for announced parent Run"
    );
    assert!(
        saw_child_with_policy,
        "must observe Created RunEvent for opened child Run"
    );
}

#[test]
fn issue_490_corrupt_instance_name_in_runs_table_returns_corrupt_row() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::open(Some(dir.path().to_path_buf())).unwrap();
    let b = engine.blocking();

    // Register a valid instance, attach a Run to it, then corrupt the
    // instance name directly in SQLite and verify `Engine::run` rejects it
    // with `StoreError::CorruptRow` (Issue #490).
    b.register("valid-agent", "mock").unwrap();

    let db_path = dir.path().join("state.db");
    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let inst_id: i64 = conn
        .query_row(
            "SELECT id FROM agent_instances WHERE name = 'valid-agent'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, instance_id, process_owner, created_at, updated_at)
         VALUES ('run_01CORRUPT490TEST00000000', 'supervised', 0, 'active', '', ?1, 1, '2026-12-25T00:00:00Z', '2026-12-25T00:00:00Z')",
        [inst_id],
    )
    .unwrap();
    conn.execute(
        "UPDATE agent_instances SET name = 'INVALID NAME WITH SPACES!' WHERE id = ?1",
        [inst_id],
    )
    .unwrap();
    drop(conn);

    let err = b.run("run_01CORRUPT490TEST00000000").unwrap_err();
    assert!(
        matches!(err, RunError::Store(StoreError::CorruptRow { .. })),
        "Issue #490: expected StoreError::CorruptRow, got {err:?}"
    );
}

#[test]
fn shim_stdout_push_frame_round_trips_wire_encoding() {
    let req = hekma_engine::shim::proto::encode_subscribe_stdout_request(42);
    assert_eq!(
        hekma_engine::shim::proto::parse_subscribe_stdout_request(&req),
        Some(42)
    );
    let payload = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n";
    let frame = hekma_engine::shim::proto::encode_stdout_push_frame(payload);
    let decoded = hekma_engine::shim::proto::decode_stdout_push_frame(&frame).unwrap();
    assert_eq!(decoded, payload);
}
