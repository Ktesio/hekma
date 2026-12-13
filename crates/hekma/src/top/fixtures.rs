//! Test fixtures: Runs, agents, calls and snapshots shaped as the engine
//! and the Control API produce them, with fixed times so every frame draws
//! the same.

use hekma_engine::{
    Anomaly, BreachAction, BreachDimension, BreachScope, BudgetView, CallRecord, ControlDepth,
    FleetEntry, InstanceName, LatchedBreach, LatchedSince, LifecycleState, LimitSource,
    LimitSources, LogLine, LogStream, Micros, PolicyLimits, PolicyRecord, RestartPolicy,
    RunBudgetView, RunId, RunRate, RunRecord, RunStatus, RunSummary, RunUsage, RunView,
    UsageTotals, UsageView,
};

use super::data::{
    CallsView, Detail, DetailData, EventLine, HostView, LogPane, OpenDetail, RateSupport, RunRow,
    Snapshot, SourceState,
};

/// A Run listing item.
pub(crate) fn summary(
    id: &str,
    instance: Option<&str>,
    owner: bool,
    status: RunStatus,
    depth: ControlDepth,
) -> RunSummary {
    RunSummary {
        record: RunRecord {
            run_id: RunId::from_wire(id),
            control_depth: depth,
            wire_path: depth == ControlDepth::Wire,
            status,
            anomalies: Vec::new(),
            parent_run_id: None,
            instance: instance.map(str::to_string),
            process_owner: owner,
            end_cause: (status == RunStatus::Ended).then(|| "completed".to_string()),
            created_at: "2026-12-13T13:20:03Z".into(),
            updated_at: "2026-12-13T14:02:05Z".into(),
            ended_at: (status == RunStatus::Ended).then(|| "2026-12-13T13:59:00Z".to_string()),
        },
        labels: Vec::new(),
        usage: RunUsage::default(),
        cumulative_usage: None,
        latched: Vec::new(),
        budget: None,
        kept_on_pause: false,
        identity: None,
        before_shared_proxy: false,
        custody: None,
        bypass: None,
        dispositions: Vec::new(),
        silent_ends_at: None,
        held_calls: 0,
        oldest_held_age_secs: None,
        last_hold_end: None,
    }
}

fn sources(breach_action: LimitSource) -> LimitSources {
    LimitSources {
        tokens_per_run: breach_action.clone(),
        tokens_cumulative: LimitSource::Unset,
        dollars_per_run: LimitSource::Unset,
        dollars_cumulative: LimitSource::Unset,
        breach_action,
        scent_check: LimitSource::Default,
        rate: LimitSource::Unset,
    }
}

/// `summary` having used `used` of a per-run token limit of `limit`, the
/// limit and its action from Policy `fleet-prod`.
pub(crate) fn budgeted(
    mut summary: RunSummary,
    used: u64,
    limit: u64,
    action: BreachAction,
) -> RunSummary {
    summary.usage = RunUsage {
        input_tokens: used - used / 8,
        output_tokens: used / 8,
        cached_tokens: None,
        cost_micros: Micros(0),
        estimate: Default::default(),
    };
    summary.budget = Some(RunBudgetView {
        view: BudgetView {
            per_run_limit: Some(limit),
            per_run_remaining: Some(limit.saturating_sub(used)),
            cumulative_limit: None,
            cumulative_remaining: None,
            per_run_cost_cap: None,
            per_run_dollars_remaining: None,
            cumulative_cost_cap: None,
            cumulative_dollars_remaining: None,
            estimate_label: None,
            breach_action: action,
            policies: vec!["fleet-prod".into()],
        },
        sources: sources(LimitSource::Policy("fleet-prod".into())),
        effective_action: action,
    });
    summary
}

/// `summary` with its per-run token limit crossed and latched at `action`.
pub(crate) fn breached(mut summary: RunSummary, action: BreachAction) -> RunSummary {
    summary.record.anomalies.push(Anomaly::Breach);
    summary.latched.push(LatchedBreach {
        dimension: BreachDimension::Tokens,
        scope: BreachScope::PerRun,
        action,
    });
    summary
}

/// A trailing burn rate of `milli` thousandths of a token a second.
pub(crate) fn rate(milli: u64) -> RunRate {
    serde_json::from_value(serde_json::json!({
        "window_secs": 60,
        "samples": 6,
        "tokens": milli * 60 / 1000,
        "tokens_per_sec_milli": milli,
        "since_host_start": false,
        "projection": {"dimension": "tokens_per_run", "remaining_tokens": 88_000_000, "secs_to_limit": 104_000}
    }))
    .unwrap()
}

pub(crate) fn row(summary: RunSummary, rate: Option<RunRate>) -> RunRow {
    RunRow { summary, rate }
}

/// An Agent Instance.
pub(crate) fn agent(name: &str, kind: &str, state: LifecycleState) -> FleetEntry {
    FleetEntry {
        name: InstanceName::new(name).unwrap(),
        kind: kind.to_string(),
        state,
        restart_count: 0,
        restart_policy: RestartPolicy::OnFailure,
        failed_cause: None,
        budget: None,
        usage: UsageView::new(UsageTotals::zero(), UsageTotals::zero()),
        metering_source: "self-reported".to_string(),
        acp_context_usage: None,
        usage_gap: None,
        supervision: None,
        recorded_state: None,
        breach_default_upgraded: false,
        agent_home: format!("/x/agents/{name}"),
    }
}

/// The board in the design's frames: an over-ceiling announced Run, a held
/// supervised one, a silent one, healthy ones and an ended one.
pub(crate) fn board_rows() -> Vec<RunRow> {
    vec![
        row(
            breached(
                budgeted(
                    summary(
                        "run_01M9NGAVZGGNTH8H105YY37YCD",
                        None,
                        false,
                        RunStatus::Active,
                        ControlDepth::Announced,
                    ),
                    208_000_000,
                    200_000_000,
                    BreachAction::Warn,
                ),
                BreachAction::Warn,
            ),
            Some(rate(1_240_000)),
        ),
        row(
            budgeted(
                summary(
                    "run_01M9NG5S1DOCSWRITER0000001",
                    Some("docs-writer"),
                    true,
                    RunStatus::Held,
                    ControlDepth::Supervised,
                ),
                76_000_000,
                200_000_000,
                BreachAction::Pause,
            ),
            None,
        ),
        row(
            budgeted(
                summary(
                    "run_01M9NG78Z7HVPA9WH9DNQFHXN9",
                    Some("pay-triage"),
                    true,
                    RunStatus::Active,
                    ControlDepth::Supervised,
                ),
                112_000_000,
                200_000_000,
                BreachAction::Warn,
            ),
            Some(rate(840_000)),
        ),
        row(
            summary(
                "run_01M9NGB2Q4R710NP5MW",
                None,
                false,
                RunStatus::Silent,
                ControlDepth::Wire,
            ),
            None,
        ),
        row(
            summary(
                "run_01M9NG3C0CLAIMS000000000B",
                Some("claims-b"),
                true,
                RunStatus::Ended,
                ControlDepth::Supervised,
            ),
            None,
        ),
    ]
}

/// The Fleet beside [`board_rows`].
pub(crate) fn fleet() -> Vec<FleetEntry> {
    vec![
        agent("docs-writer", "opencode", LifecycleState::Paused),
        agent("pay-triage", "hermes", LifecycleState::Running),
        agent("claims-b", "mock", LifecycleState::Stopped),
        agent("reviewer", "claude-code", LifecycleState::Registered),
    ]
}

/// A snapshot of [`board_rows`] and [`fleet`].
pub(crate) fn snapshot() -> Snapshot {
    Snapshot {
        runs: board_rows(),
        need_you: 3,
        listed: 5,
        healthy_open: 1,
        more: false,
        fleet: fleet(),
        policies: None,
        calls: None,
        host: None,
        rate: RateSupport::Available,
        taken_at: "14:02:07Z".into(),
    }
}

/// A snapshot with nothing in it.
pub(crate) fn empty_snapshot() -> Snapshot {
    Snapshot {
        taken_at: "14:02:07Z".into(),
        ..Snapshot::default()
    }
}

/// `n` healthy wire Runs, newest first, beside the board's.
pub(crate) fn many(n: usize) -> Snapshot {
    let mut snapshot = snapshot();
    for i in 0..n {
        snapshot.runs.push(row(
            budgeted(
                summary(
                    &format!("run_01M9NH{:020}", 99_999 - i),
                    None,
                    false,
                    RunStatus::Active,
                    ControlDepth::Wire,
                ),
                (i as u64 % 10) * 10_000_000,
                200_000_000,
                BreachAction::Warn,
            ),
            None,
        ));
    }
    snapshot.listed = snapshot.runs.len() as u64 + 40;
    snapshot.healthy_open = n as u64 + 41;
    snapshot.more = true;
    snapshot
}

/// The live source.
pub(crate) fn live() -> SourceState {
    SourceState::Live {
        addr: "127.0.0.1:59607".into(),
        version: "0.13.0".into(),
        streaming: true,
    }
}

/// The events tail, newest first.
pub(crate) fn events() -> Vec<EventLine> {
    let line = |seq,
                time: &str,
                kind: &str,
                run: Option<&str>,
                instance: Option<&str>,
                subject: &str,
                detail: &str| EventLine {
        seq: Some(seq),
        time: time.into(),
        kind: kind.into(),
        run_id: run.map(str::to_string),
        instance: instance.map(str::to_string),
        subject: subject.into(),
        detail: detail.into(),
    };
    vec![
        line(
            9,
            "14:02:05Z",
            "usage_update",
            Some("run_01M9NGAVZGGNTH8H105YY37YCD"),
            None,
            "run_01M9NGAVZGGNTH8H105YY37YCD",
            "in 1200 / out 140",
        ),
        line(
            8,
            "14:02:03Z",
            "usage_update",
            Some("run_01M9NG78Z7HVPA9WH9DNQFHXN9"),
            Some("pay-triage"),
            "pay-triage",
            "in 800 / out 90",
        ),
        line(
            7,
            "13:58:41Z",
            "budget_breach",
            Some("run_01M9NGAVZGGNTH8H105YY37YCD"),
            None,
            "run_01M9NGAVZGGNTH8H105YY37YCD",
            "tokens per run · warn",
        ),
        line(
            6,
            "13:52:10Z",
            "transition",
            None,
            Some("docs-writer"),
            "docs-writer",
            "running → paused",
        ),
        line(
            5,
            "13:20:04Z",
            "transition",
            None,
            Some("pay-triage"),
            "pay-triage",
            "starting → running",
        ),
    ]
}

/// The Run document for `summary`.
pub(crate) fn run_view(summary: &RunSummary) -> RunView {
    let mut value = serde_json::to_value(summary.record.clone()).unwrap();
    let object = value.as_object_mut().unwrap();
    object.insert("labels".into(), serde_json::json!([]));
    object.insert(
        "limits".into(),
        serde_json::json!({"token_per_run": 200_000_000}),
    );
    object.insert("usage".into(), serde_json::to_value(summary.usage).unwrap());
    object.insert("open_children".into(), serde_json::json!(2));
    object.insert(
        "last_activity_at".into(),
        serde_json::json!("2026-12-13T14:02:01Z"),
    );
    serde_json::from_value(value).unwrap()
}

/// The open detail of the board's Run `index`, with its log when given.
pub(crate) fn detail(index: usize, log: bool) -> Detail {
    let rows = board_rows();
    let row = &rows[index];
    let latched_since = row
        .summary
        .latched
        .iter()
        .map(|latched| {
            let mut value = serde_json::to_value(latched).unwrap();
            value["since"] = serde_json::json!("2026-12-13T13:58:41Z");
            serde_json::from_value::<LatchedSince>(value).unwrap()
        })
        .collect();
    Detail {
        run_id: row.run_id().to_string(),
        data: DetailData::Open(Box::new(OpenDetail {
            verbs: None,
            view: run_view(&row.summary),
            rate: row.rate.clone(),
            latched_since: Some(latched_since),
            log: log.then(|| {
                LogPane::Lines(
                    (0..30)
                        .map(|i| LogLine {
                            schema_version: 1,
                            instance: "pay-triage".into(),
                            stream: LogStream::AgentOut,
                            at: format!("2026-12-13T14:00:{:02}Z", i * 2),
                            text: format!("PAY-{} routed to billing", 2284 + i),
                        })
                        .collect(),
                )
            }),
        })),
    }
}

/// Every Policy tab row.
pub(crate) fn policies() -> Vec<PolicyRecord> {
    vec![
        PolicyRecord {
            name: "fleet-prod".into(),
            selector: Some("env=prod".parse().unwrap()),
            limits: PolicyLimits {
                tokens_per_run: Some(200_000_000),
                breach_action: Some(BreachAction::Warn),
                ..PolicyLimits::default()
            },
            rates: Default::default(),
        },
        PolicyRecord {
            name: "default".into(),
            selector: None,
            limits: PolicyLimits::default(),
            rates: Default::default(),
        },
    ]
}

fn call(id: &str, status: u16, outcome: &str) -> CallRecord {
    serde_json::from_value(serde_json::json!({
        "call_id": id,
        "run_id": "run_01M9NG78Z7HVPA9WH9DNQFHXN9",
        "token_id": null,
        "control_depth": "supervised",
        "binding": null,
        "disposition": "pass",
        "hold_end": null,
        "outcome": outcome,
        "status": status,
        "status_class": if status < 400 { "2xx" } else { "5xx" },
        "model": "claude-sonnet-5",
        "input_tokens": 1_200,
        "output_tokens": 140,
        "cached_tokens": null,
        "started_at": "2026-12-13T14:01:58Z",
        "ended_at": "2026-12-13T14:02:00Z",
        "latency_us": 2_000_000,
        "upstream_us": 1_900_000
    }))
    .unwrap()
}

/// The Calls tab's records.
pub(crate) fn calls() -> CallsView {
    CallsView {
        problems: vec![call("call_2", 529, "upstream-error")],
        recent: vec![call("call_1", 200, "completed")],
        error: None,
    }
}

/// The Host tab's documents.
pub(crate) fn host_view() -> HostView {
    HostView {
        host: serde_json::json!({
            "schema_version": 1, "pid": 4812, "hekma_version": "0.13.0",
            "handoff": "detach", "shim": true, "handoff_check": "verified",
            "recovery": null,
            "event_streams": {"open": 1, "hold_cap_secs": 28800, "hold_remaining_secs": 28_740}
        }),
        version: serde_json::json!({
            "hekma_version": "0.13.0",
            "features": ["include-rate", "include-latched", "events-kinds", "sse-holds-host"]
        }),
        proxy: serde_json::json!({
            "running": true, "url": "http://127.0.0.1:59608", "identity_headers": true
        }),
    }
}
