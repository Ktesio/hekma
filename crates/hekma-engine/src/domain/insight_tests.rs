use super::*;
use crate::domain::calls::{CallDisposition, CallOutcome, CallRecord, StatusClass};
use crate::domain::runs::policy::LimitSource;
use crate::domain::RunId;

fn budget(per_run: Option<u64>, cumulative: Option<u64>) -> BudgetView {
    BudgetView {
        per_run_limit: per_run.map(|_| 1_000),
        per_run_remaining: per_run,
        cumulative_limit: cumulative.map(|_| 10_000),
        cumulative_remaining: cumulative,
        per_run_cost_cap: None,
        per_run_dollars_remaining: None,
        cumulative_cost_cap: None,
        cumulative_dollars_remaining: None,
        estimate_label: None,
        breach_action: BreachAction::Warn,
        policies: Vec::new(),
    }
}

#[test]
fn verb_names_round_trip_and_map_to_lifecycle_verbs() {
    for &verb in RUN_VERB_KINDS {
        assert_eq!(RunVerbKind::from_wire(verb.as_str()), Some(verb));
    }
    assert_eq!(RunVerbKind::from_wire("explode"), None);
    assert_eq!(
        RunVerbKind::Pause.lifecycle(),
        Some(RunLifecycleVerb::Pause)
    );
    assert_eq!(
        RunVerbKind::Drain.lifecycle(),
        Some(RunLifecycleVerb::Drain)
    );
    assert_eq!(RunVerbKind::Hold.lifecycle(), None);
    assert_eq!(
        serde_json::to_value(RunVerbKind::Reroute).unwrap(),
        serde_json::json!("reroute")
    );
}

#[test]
fn a_refusal_carries_the_acts_code_and_sentence() {
    let unavailable = VerbAvailability::refused(&RunError::VerbUnavailable {
        run_id: "run_x".into(),
        verb: "hold".into(),
        depth: "observed".into(),
        reason: "nothing reaches the proxy".into(),
    });
    assert_eq!(unavailable.code.as_deref(), Some("verb-unavailable"));
    assert_eq!(
        unavailable.reason.as_deref(),
        Some("nothing reaches the proxy")
    );
    let ended = VerbAvailability::refused(&RunError::RunEnded {
        run_id: "run_x".into(),
    });
    assert_eq!(ended.code.as_deref(), Some("run-ended"));
    assert!(!ended.available);
    let json = serde_json::to_value(VerbAvailability::available()).unwrap();
    assert_eq!(json, serde_json::json!({"available": true}));
}

#[test]
fn planned_status_follows_each_verb() {
    use RunStatus::*;
    assert_eq!(planned_status(RunVerbKind::Pause, Active), Held);
    assert_eq!(planned_status(RunVerbKind::Hold, Active), Held);
    assert_eq!(planned_status(RunVerbKind::Resume, Held), Active);
    assert_eq!(planned_status(RunVerbKind::Release, Silent), Silent);
    assert_eq!(planned_status(RunVerbKind::Stop, Held), Ended);
    assert_eq!(planned_status(RunVerbKind::Drain, Active), Ended);
    assert_eq!(planned_status(RunVerbKind::Close, Active), Ended);
    assert_eq!(planned_status(RunVerbKind::Reject, Held), Held);
    assert_eq!(planned_status(RunVerbKind::Reroute, Active), Active);
}

#[test]
fn a_rate_needs_two_samples_and_projects_to_the_tightest_limit() {
    assert_eq!(rate_of(1, 100, 60), None);
    assert_eq!(rate_of(5, 100, 0), None);
    let rate = rate_of(12, 72_000, 60).unwrap();
    assert_eq!(rate.tokens_per_sec_milli, 1_200_000);
    // 600 left at 1200/s: half a second, rounded up to 1.
    let tight = project(&rate, &budget(Some(600), Some(5_000))).unwrap();
    assert_eq!(tight.dimension, "tokens_per_run");
    assert_eq!((tight.remaining_tokens, tight.secs_to_limit), (600, 1));
    let cumulative = project(&rate, &budget(None, Some(12_000))).unwrap();
    assert_eq!(cumulative.dimension, "tokens_cumulative");
    assert_eq!(cumulative.secs_to_limit, 10);
    assert_eq!(project(&rate, &budget(None, None)), None);
    let reached = project(&rate, &budget(Some(0), None)).unwrap();
    assert_eq!(reached.secs_to_limit, 0);
    let idle = rate_of(2, 0, 60).unwrap();
    assert_eq!(project(&idle, &budget(Some(10), None)), None);
    assert_eq!(
        project(&idle, &budget(Some(0), None))
            .unwrap()
            .secs_to_limit,
        0
    );
}

#[test]
fn suffixes_are_crockford_six_to_twenty_six_characters() {
    assert_eq!(normalize_run_suffix(" r710np5mw ").unwrap(), "R710NP5MW");
    for bad in ["ABCDE", "OOOOOOO", "ABCDEFI", "ÄBCDEFG", &"A".repeat(27)] {
        assert!(
            matches!(normalize_run_suffix(bad), Err(RunError::Invalid { .. })),
            "{bad}"
        );
    }
}

#[test]
fn breaches_map_to_their_config_key_flag_and_raise_command() {
    use BreachDimension::*;
    use BreachScope::*;
    assert_eq!(limit_config_key(Tokens, PerRun), "budget.tokens.per_run");
    assert_eq!(
        limit_config_key(Tokens, Cumulative),
        "budget.tokens.cumulative"
    );
    assert_eq!(limit_config_key(Dollars, PerRun), "budget.dollars.per_run");
    assert_eq!(
        limit_config_key(Dollars, Cumulative),
        "budget.dollars.cumulative"
    );
    assert_eq!(
        limit_budget_flag(Dollars, Cumulative),
        "--dollars-cumulative"
    );
    let policy = LimitSource::Policy("nightly".into());
    assert_eq!(
        raise_command(Some(&policy), Tokens, PerRun, "run_x", Some("demo")),
        "hekma policy change nightly --tokens-per-run <amount>"
    );
    assert_eq!(
        raise_command(Some(&LimitSource::Default), Dollars, PerRun, "run_x", None),
        "hekma policy change default --dollars-per-run <amount>"
    );
    assert_eq!(
        raise_command(
            Some(&LimitSource::Run),
            Tokens,
            PerRun,
            "run_x",
            Some("demo")
        ),
        "hekma budget set run_x --tokens-per-run <amount>"
    );
    assert_eq!(
        raise_command(
            Some(&LimitSource::Instance),
            Tokens,
            Cumulative,
            "run_x",
            Some("demo")
        ),
        "hekma budget set demo --tokens-cumulative <amount>"
    );
    assert_eq!(
        raise_command(None, Tokens, Cumulative, "run_x", None),
        "hekma budget set run_x --tokens-cumulative <amount>"
    );
    assert_eq!(source_name(&policy), "policy:nightly");
    for (source, word) in [
        (LimitSource::Run, "run"),
        (LimitSource::Instance, "instance"),
        (LimitSource::Default, "default"),
        (LimitSource::Caller, "caller"),
        (LimitSource::Unset, "unset"),
    ] {
        assert_eq!(source_name(&source), word);
    }
}

fn record(model: Option<&str>, outcome: &str, tokens: Option<u64>) -> CallRecord {
    CallRecord {
        call_id: "call_01KC0000000000000000000001".into(),
        run_id: RunId::from_wire("run_01KC0000000000000000000001"),
        token_id: None,
        control_depth: "wire".into(),
        binding: Some("edge".into()),
        disposition: CallDisposition::from_raw("pass"),
        hold_end: None,
        outcome: CallOutcome::from_raw(outcome),
        status: Some(200),
        status_class: StatusClass::from_raw("2xx"),
        model: model.map(str::to_string),
        input_tokens: tokens,
        output_tokens: tokens,
        cached_tokens: tokens.map(|_| 1),
        started_at: "2026-12-12T09:00:00.000000Z".into(),
        ended_at: "2026-12-12T09:00:01.000000Z".into(),
        latency_us: 1,
        upstream_us: None,
    }
}

#[test]
fn groups_count_problems_unknown_tokens_and_priced_cost() {
    let mut group = CallsGroup::default();
    group.add_record(&record(Some("m"), "completed", Some(10)));
    group.add_record(&record(Some("m"), "refused", None));
    assert_eq!(
        (group.calls, group.problems, group.unknown_token_calls),
        (2, 1, 1)
    );
    assert_eq!(
        (group.tokens.input, group.tokens.output, group.tokens.cached),
        (10, 10, 1)
    );
    assert_eq!(group.cost, None);
    group.add_cost(None);
    group.add_cost(Some(Micros(5)));
    group.add_cost(Some(Micros(7)));
    assert_eq!(group.unpriced_calls, 1);
    assert_eq!(group.cost.as_ref().unwrap().micros, Micros(12));
    for (by, key) in [
        (CallsSummaryBy::Model, Some("m".to_string())),
        (
            CallsSummaryBy::Run,
            Some("run_01KC0000000000000000000001".to_string()),
        ),
        (CallsSummaryBy::Binding, Some("edge".to_string())),
        (CallsSummaryBy::Day, Some("2026-12-12".to_string())),
    ] {
        assert_eq!(by.key_of(&record(Some("m"), "completed", None)), key);
        assert_eq!(CallsSummaryBy::from_wire(by.as_str()), Some(by));
    }
    assert_eq!(CallsSummaryBy::from_wire("week"), None);
    let mut upstream = record(None, "completed", None);
    upstream.status_class = StatusClass::from_raw("5xx");
    assert!(is_problem(&upstream));
    assert!(!is_problem(&record(None, "completed", None)));
}

#[test]
fn a_bound_must_be_rfc3339() {
    assert!(parse_bound("from", "2026-12-12T09:00:00Z").is_ok());
    match parse_bound("from", "soon") {
        Err(RunError::Invalid { field, .. }) => assert_eq!(field, "from"),
        other => panic!("{other:?}"),
    }
    let query = CallsSummaryQuery::new(CallsSummaryBy::Day)
        .window(Some("a".into()), Some("b".into()))
        .filtered(Some("r".into()), Some("e".into()));
    assert_eq!(query.from.as_deref(), Some("a"));
    assert_eq!(query.binding.as_deref(), Some("e"));
}
