//! The insight reads through the async and blocking facade, over Runs and
//! ledger rows seeded on a real store.

use super::*;
use crate::domain::{ChildRunRequest, RunParent};

/// An engine with agent `demo`, its supervised Run (no wire path) and one
/// child Run beneath it.
fn seeded() -> (tempfile::TempDir, Engine, RunId, RunId) {
    let tmp = tempfile::TempDir::new().unwrap();
    let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
    engine.blocking().register("demo", "mock").unwrap();
    let owner = RunId::mint();
    {
        let registry = engine.inner.registry.critical();
        registry
            .ensure_supervised_run(crate::domain::runs::ops::SupervisedRun {
                instance: InstanceName::new("demo").unwrap(),
                run_id: owner.clone(),
                wire_path: false,
                labels: Vec::new(),
                fresh: true,
                inputs: None,
                upstream: None,
                custody: None,
            })
            .unwrap();
    }
    let child = engine
        .blocking()
        .open_child_run(ChildRunRequest::under(RunParent::Run(owner.clone())))
        .unwrap()
        .record
        .run_id;
    (tmp, engine, owner, child)
}

fn state_db(tmp: &tempfile::TempDir) -> rusqlite::Connection {
    rusqlite::Connection::open(tmp.path().join("state.db")).unwrap()
}

/// Commit one ledger row for `demo` on `run_id` at `at`.
#[allow(clippy::too_many_arguments)]
fn ledger_row(
    conn: &rusqlite::Connection,
    run_id: &str,
    sequence: i64,
    input: i64,
    output: i64,
    at: &str,
    rate: Option<(i64, i64)>,
    call_id: Option<&str>,
) {
    conn.execute(
        "INSERT INTO usage_events (instance_id, run_id, input_tokens, output_tokens, \
         metering_source, occurred_at, sequence, input_micros_per_1m, output_micros_per_1m, \
         cached_tokens, call_id) VALUES ((SELECT id FROM agent_instances WHERE name = 'demo'), \
         ?1, ?2, ?3, 'self-reported', ?4, ?5, ?6, ?7, 0, ?8)",
        rusqlite::params![
            run_id,
            input,
            output,
            at,
            sequence,
            rate.map(|r| r.0),
            rate.map(|r| r.1),
            call_id
        ],
    )
    .unwrap();
}

fn ago(secs: u64) -> String {
    crate::time::format_rfc3339(crate::time::now_unix_secs() - secs)
}

#[test]
fn every_verb_is_planned_by_the_planner_its_act_uses() {
    let (_tmp, engine, owner, child) = seeded();
    let facade = engine.blocking();
    let verbs = facade.run_verbs(owner.as_str()).unwrap();
    assert_eq!(verbs.len(), RUN_VERB_KINDS.len());
    assert!(verbs["stop"].available, "{verbs:?}");
    assert!(verbs["pause"].available);
    assert_eq!(verbs["close"].code.as_deref(), Some("owns-process"));
    // Nothing of the owner reaches the proxy: the hold family is refused
    // with the reason the act gives.
    assert_eq!(verbs["hold"].code.as_deref(), Some("verb-unavailable"));
    // A reroute is refused for the Run's reach, never for a route not
    // chosen yet.
    assert_eq!(verbs["reroute"].code.as_deref(), Some("verb-unavailable"));
    assert!(verbs["hold"]
        .reason
        .as_deref()
        .unwrap()
        .contains("metering proxy"));
    let on_child = facade.run_verbs(child.as_str()).unwrap();
    assert_eq!(on_child["pause"].code.as_deref(), Some("verb-unavailable"));
    assert!(on_child["close"].available);
    assert!(on_child["release"].available, "a release needs no reach");
    assert!(matches!(
        facade.run_verbs("run_none"),
        Err(RunError::NotFound { .. })
    ));

    // The dry run names the blast radius: a process verb reaches the agent's
    // whole tree.
    let stop = facade.plan_verb(owner.as_str(), RunVerbKind::Stop).unwrap();
    assert_eq!(stop.acts_on, VerbTarget::Process);
    assert_eq!(stop.agent.as_deref(), Some("demo"));
    assert_eq!(stop.would, "stop");
    assert_eq!((stop.from, stop.to), (RunStatus::Active, RunStatus::Ended));
    assert_eq!(
        stop.affected_runs,
        vec![owner.as_str().to_string(), child.as_str().to_string()]
    );
    assert!(
        stop.reasons.iter().any(|r| r.contains("2 Runs")),
        "{stop:?}"
    );
    let close = facade
        .plan_verb(child.as_str(), RunVerbKind::Close)
        .unwrap();
    assert_eq!(close.acts_on, VerbTarget::Run);
    assert_eq!(close.affected_runs, vec![child.as_str().to_string()]);
    let release = facade
        .plan_verb(child.as_str(), RunVerbKind::Release)
        .unwrap();
    assert_eq!(release.acts_on, VerbTarget::Calls);
    assert_eq!(release.to, RunStatus::Active);
    // A refused verb's dry run is the act's own refusal.
    assert_eq!(
        facade
            .plan_verb(child.as_str(), RunVerbKind::Pause)
            .unwrap_err()
            .code(),
        "verb-unavailable"
    );
    // An ended Run refuses every verb as ended.
    facade.close_run(child.as_str()).unwrap();
    let ended = facade.run_verbs(child.as_str()).unwrap();
    assert!(ended
        .values()
        .all(|verb| verb.code.as_deref() == Some("run-ended")));
}

#[test]
fn the_burn_rate_counts_the_window_and_the_runs_beneath() {
    let (tmp, engine, owner, child) = seeded();
    let conn = state_db(&tmp);
    // Outside the window: not counted. Rows commit in time order, so the
    // old row comes first (the walk from the newest row stops at it).
    ledger_row(&conn, child.as_str(), 0, 9_999, 0, &ago(900), None, None);
    ledger_row(&conn, child.as_str(), 1, 100, 20, &ago(10), None, None);
    ledger_row(&conn, child.as_str(), 2, 150, 30, &ago(5), None, None);
    ledger_row(&conn, owner.as_str(), 3, 60, 0, &ago(2), None, None);
    let ids = vec![
        owner.as_str().to_string(),
        child.as_str().to_string(),
        "run_none".to_string(),
    ];
    let rates = engine.blocking().run_rates(&ids).unwrap();
    let on_child = rates[child.as_str()].clone().unwrap();
    assert_eq!((on_child.samples, on_child.tokens), (2, 300));
    assert_eq!(on_child.tokens_per_sec_milli, 300 * 1000 / RATE_WINDOW_SECS);
    assert!(!on_child.since_host_start);
    let on_owner = rates[owner.as_str()].clone().unwrap();
    assert_eq!((on_owner.samples, on_owner.tokens), (3, 360));
    assert_eq!(rates["run_none"], None);
}

#[test]
fn latches_carry_the_time_they_latched_and_explain_names_the_key() {
    let (tmp, engine, owner, child) = seeded();
    let conn = state_db(&tmp);
    conn.execute(
        "INSERT INTO run_latches (run_id, dimension, scope, action, latched_at) \
         VALUES (?1, 'tokens', 'per-run', 'warn', '2026-12-12T13:58:41Z')",
        [owner.as_str()],
    )
    .unwrap();
    let facade = engine.blocking();
    let latched = facade.latched_since(owner.as_str()).unwrap();
    assert_eq!(latched.len(), 1);
    assert_eq!(latched[0].since, "2026-12-12T13:58:41Z");
    assert!(facade.latched_since(child.as_str()).unwrap().is_empty());
    assert!(matches!(
        facade.latched_since("run_none"),
        Err(RunError::NotFound { .. })
    ));

    let agent = facade.explain("demo").unwrap();
    assert_eq!(agent.subject, ExplainSubject::Agent);
    assert_eq!(agent.run_id.as_deref(), Some(owner.as_str()));
    let breach = agent
        .causes
        .iter()
        .find(|cause| cause.kind == "breach")
        .expect("the latched breach");
    assert_eq!(breach.config_key.as_deref(), Some("budget.tokens.per_run"));
    assert_eq!(breach.since.as_deref(), Some("2026-12-12T13:58:41Z"));
    let raise = agent
        .remedies
        .iter()
        .find(|remedy| remedy.action == "raise")
        .unwrap();
    assert!(raise.command.contains("--tokens-per-run"), "{raise:?}");
    let run = facade.explain(child.as_str()).unwrap();
    assert_eq!(run.subject, ExplainSubject::Run);
    assert_eq!(run.state, "active");
    assert!(run.causes.is_empty(), "{run:?}");
    facade.close_run(child.as_str()).unwrap();
    let ended = facade.explain(child.as_str()).unwrap();
    assert!(ended.causes.iter().any(|cause| cause.kind == "ended"));
    assert!(ended.since.is_some());
    assert!(matches!(
        facade.explain("ghost"),
        Err(RunError::InstanceNotFound { .. })
    ));
    assert!(matches!(
        facade.explain("run_none"),
        Err(RunError::NotFound { .. })
    ));
    assert!(matches!(
        facade.explain("Not A Name"),
        Err(RunError::Invalid { .. })
    ));
}

#[test]
fn a_run_is_found_by_the_random_end_of_its_id() {
    let (_tmp, engine, owner, _child) = seeded();
    let facade = engine.blocking();
    let id = owner.as_str();
    let suffix = &id[id.len() - 8..];
    let found = facade
        .resolve_run_suffix(&suffix.to_ascii_lowercase())
        .unwrap();
    assert!(found.unique, "{found:?}");
    assert_eq!(found.matches, vec![id.to_string()]);
    assert_eq!(found.suffix, suffix);
    assert!(matches!(
        facade.resolve_run_suffix("ab"),
        Err(RunError::Invalid { .. })
    ));
    assert!(matches!(
        facade.resolve_run_suffix("IIIIII"),
        Err(RunError::Invalid { .. })
    ));
}

#[test]
fn usage_over_a_period_sums_the_ledger_rows_inside_it() {
    let (tmp, engine, owner, _child) = seeded();
    let conn = state_db(&tmp);
    ledger_row(
        &conn,
        owner.as_str(),
        1,
        1_000,
        500,
        "2026-12-01T10:00:00Z",
        Some((2_000_000, 8_000_000)),
        None,
    );
    ledger_row(
        &conn,
        owner.as_str(),
        2,
        10,
        5,
        "2026-12-02T10:00:00Z",
        None,
        None,
    );
    ledger_row(
        &conn,
        owner.as_str(),
        3,
        7,
        7,
        "2026-11-30T10:00:00Z",
        None,
        None,
    );
    let facade = engine.blocking();
    let period = facade
        .usage_for_period("demo", "2026-12-01T00:00:00Z", None)
        .unwrap();
    assert_eq!(period.events, 2);
    assert_eq!((period.input_tokens, period.output_tokens), (1_010, 505));
    // 1000 in at $2/M plus 500 out at $8/M = $0.006.
    assert_eq!(period.cost_micros, Some(Micros(6_000)));
    assert_eq!(period.unpriced_events, 1);
    let bounded = facade
        .usage_for_period("demo", "2026-12-01T00:00:00Z", Some("2026-12-02T00:00:00Z"))
        .unwrap();
    assert_eq!(bounded.events, 1);
    let none = facade
        .usage_for_period("demo", "2027-01-01T00:00:00Z", None)
        .unwrap();
    assert_eq!((none.events, none.cost_micros), (0, None));
    assert!(matches!(
        facade.usage_for_period("ghost", "2026-12-01T00:00:00Z", None),
        Err(RunError::InstanceNotFound { .. })
    ));
    assert!(matches!(
        facade.usage_for_period("demo", "yesterday", None),
        Err(RunError::Invalid { .. })
    ));
    assert!(matches!(
        facade.usage_for_period("demo", "2026-12-02T00:00:00Z", Some("2026-12-01T00:00:00Z")),
        Err(RunError::Invalid { .. })
    ));
}

#[test]
fn the_calls_summary_prices_each_call_from_its_ledger_row() {
    let (tmp, engine, owner, _child) = seeded();
    let calls = tmp.path().join("calls");
    std::fs::create_dir_all(&calls).unwrap();
    // The id floor of the calls' start, 2026-12-01T10:00:00Z, as the proxy
    // mints it: a window's id bounds then hold the calls.
    let floor = crate::domain::ulid_floor(1_796_119_200_000);
    let call_a = format!("call_{}A", &floor[..25]);
    let call_b = format!("call_{}B", &floor[..25]);
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
        "ATTACH DATABASE '{}' AS calls;\nBEGIN IMMEDIATE;\n{}\nPRAGMA calls.user_version = 1;\nCOMMIT;",
        calls.join("2026-12-01.db").to_string_lossy(),
        crate::store::calls_sqlite::CALLS_V1
    ))
    .unwrap();
    for (call_id, model) in [(&call_a, "gpt-a"), (&call_b, "gpt-b")] {
        conn.execute(
            "INSERT INTO calls (call_id, run_id, token_id, control_depth, binding, disposition, \
             hold_end, outcome, status, status_class, model, input_tokens, output_tokens, \
             cached_tokens, started_at, ended_at, latency_us, upstream_us) VALUES (?1, ?2, NULL, \
             'wire', NULL, 'pass', NULL, 'completed', 200, '2xx', ?3, 1000, 500, 0, \
             '2026-12-01T10:00:00.000000Z', '2026-12-01T10:00:01.000000Z', 10, NULL)",
            rusqlite::params![call_id, owner.as_str(), model],
        )
        .unwrap();
    }
    let ledger = state_db(&tmp);
    ledger_row(
        &ledger,
        owner.as_str(),
        1,
        1_000,
        500,
        "2026-12-01T10:00:01Z",
        Some((2_000_000, 8_000_000)),
        Some(&call_a),
    );
    ledger_row(
        &ledger,
        owner.as_str(),
        2,
        1_000,
        500,
        "2026-12-01T10:00:01Z",
        None,
        Some(&call_b),
    );
    let summary = engine
        .blocking()
        .calls_summary(CallsSummaryQuery::new(
            crate::domain::insight::CallsSummaryBy::Model,
        ))
        .unwrap();
    assert_eq!(summary.groups.len(), 2);
    let a = summary
        .groups
        .iter()
        .find(|group| group.key.as_deref() == Some("gpt-a"))
        .unwrap();
    assert_eq!(a.cost.as_ref().map(|cost| cost.micros), Some(Micros(6_000)));
    let b = summary
        .groups
        .iter()
        .find(|group| group.key.as_deref() == Some("gpt-b"))
        .unwrap();
    assert_eq!((b.cost.clone(), b.unpriced_calls), (None, 1));
    assert_eq!(summary.totals.calls, 2);
    assert_eq!(summary.totals.tokens.input, 2_000);
    assert_eq!(
        summary.totals.cost.as_ref().map(|cost| cost.micros),
        Some(Micros(6_000))
    );
    assert_eq!(summary.totals.unpriced_calls, 1);
    // A window with a lower bound reads the ledger from an hour before it.
    let windowed = engine
        .blocking()
        .calls_summary(
            CallsSummaryQuery::new(crate::domain::insight::CallsSummaryBy::Day)
                .window(Some("2026-12-01T00:00:00Z".into()), None),
        )
        .unwrap();
    assert_eq!(windowed.groups[0].key.as_deref(), Some("2026-12-01"));
    assert!(windowed.groups[0].cost.is_some());
}

#[test]
fn groups_sort_by_calls_then_key_with_no_key_last() {
    let group = |key: Option<&str>, calls: u64| CallsGroup {
        key: key.map(str::to_string),
        calls,
        ..CallsGroup::default()
    };
    let mut groups = vec![
        group(None, 3),
        group(Some("b"), 3),
        group(Some("a"), 3),
        group(Some("z"), 9),
        group(None, 1),
    ];
    sort_groups(&mut groups);
    let keys: Vec<Option<&str>> = groups.iter().map(|g| g.key.as_deref()).collect();
    assert_eq!(keys, vec![Some("z"), Some("a"), Some("b"), None, None]);
}
