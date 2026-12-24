//! `otlp-metrics v2` without I/O (story 24-5).

use super::*;
use hekma_engine::{
    BreachAction, BudgetBreachEvent, ControlDepth, EngineEvent, Micros, RunId, UsageEvent,
    UsageUpdateEvent,
};

fn usage(
    run: &str,
    instance: Option<&str>,
    depth: ControlDepth,
    labels: &[(&str, &str)],
) -> EngineEvent {
    let mut update = UsageUpdateEvent::new(UsageEvent {
        instance: instance.map(str::to_string),
        run_id: RunId::from_wire(run),
        call_id: None,
        input_tokens: 100,
        output_tokens: 20,
        cached_tokens: None,
        metering_source: "engine-observed".into(),
        sequence: 0,
        occurred_at: "t".into(),
    });
    update.control_depth = Some(depth);
    update.policies = vec!["prod".into()];
    update.labels = labels
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    EngineEvent::UsageUpdate(update)
}

fn json(state: &MetricStateV2) -> serde_json::Value {
    serde_json::to_value(state.snapshot(5)).unwrap()
}

fn metric<'a>(doc: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    doc["resourceMetrics"][0]["scopeMetrics"][0]["metrics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == name)
}

fn attrs(point: &serde_json::Value) -> Vec<(String, String)> {
    point["attributes"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|kv| {
                    (
                        kv["key"].as_str().unwrap().to_string(),
                        kv["value"]["stringValue"].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn v2_series_carry_depth_and_allow_listed_labels_and_never_a_run_id() {
    let mut state = MetricStateV2::new(1, "svc".into(), vec!["team".into()], 200);
    // A wire Run with no Agent Instance exports, under its depth.
    state.observe_at(
        &usage(
            "run_W",
            None,
            ControlDepth::Wire,
            &[("team", "core"), ("job", "7")],
        ),
        2,
    );
    state.observe_at(
        &usage("run_S", Some("bot"), ControlDepth::Supervised, &[]),
        3,
    );
    let doc = json(&state);
    assert_eq!(
        doc["resourceMetrics"][0]["scopeMetrics"][0]["scope"]["version"],
        "v2"
    );
    let text = doc.to_string();
    let points = metric(&doc, "gen_ai.client.token_usage").unwrap()["histogram"]["dataPoints"]
        .as_array()
        .unwrap();
    for point in points {
        assert!(
            attrs(point).iter().all(|(key, _)| key != "hekma.run_id"),
            "{point}"
        );
        assert!(attrs(point).iter().all(|(key, _)| key != "hekma.policy"));
        assert!(attrs(point).iter().all(|(key, _)| key != "hekma.label.job"));
    }
    let wire: Vec<_> = points
        .iter()
        .filter(|p| attrs(p).contains(&("hekma.control_depth".into(), "wire".into())))
        .collect();
    assert_eq!(wire.len(), 2, "input and output");
    assert!(attrs(wire[0]).contains(&("hekma.label.team".into(), "core".into())));
    assert!(attrs(wire[0])
        .iter()
        .all(|(key, _)| key != "hekma.instance"));
    assert!(points
        .iter()
        .any(|p| attrs(p).contains(&("hekma.instance".into(), "bot".into()))));
    // The exemplar: only the run id, as filteredAttributes.
    let exemplar = &wire[0]["exemplars"][0];
    assert_eq!(exemplar["filteredAttributes"][0]["key"], "hekma.run_id");
    assert_eq!(
        exemplar["filteredAttributes"][0]["value"]["stringValue"],
        "run_W"
    );
    assert_eq!(exemplar["filteredAttributes"].as_array().unwrap().len(), 1);
    assert!(exemplar["timeUnixNano"].is_string() && exemplar["asInt"].is_string());
    assert!(exemplar.get("traceId").is_none() && exemplar.get("spanId").is_none());
    assert!(
        !text.contains("\"key\":\"hekma.run_id\",\"value\":{\"stringValue\":\"run_W\"}}],\"start")
    );
    // The always-emitted families.
    for name in [
        "hekma.calls.unscented",
        "hekma.telemetry.received",
        "hekma.otlp.folded",
        "hekma.otlp.dropped",
    ] {
        assert!(metric(&doc, name).is_some(), "{name}");
    }
    let unscented = metric(&doc, "hekma.calls.unscented").unwrap()["sum"]["dataPoints"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(unscented, 2);
}

#[test]
fn exemplars_keep_the_eight_most_recent_distinct_runs() {
    let mut state = MetricStateV2::new(1, "svc".into(), Vec::new(), 200);
    for n in 0..20 {
        state.observe_at(
            &usage(&format!("run_{n:02}"), None, ControlDepth::Wire, &[]),
            10 + n,
        );
    }
    // A repeat moves its Run to the front without a duplicate.
    state.observe_at(&usage("run_15", None, ControlDepth::Wire, &[]), 100);
    let doc = json(&state);
    let point = &metric(&doc, "gen_ai.client.token_usage").unwrap()["histogram"]["dataPoints"][0];
    let runs: Vec<&str> = point["exemplars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            e["filteredAttributes"][0]["value"]["stringValue"]
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(
        runs,
        ["run_15", "run_19", "run_18", "run_17", "run_16", "run_14", "run_13", "run_12"]
    );
}

#[test]
fn a_breach_names_its_policy_and_values_past_the_cap_fold_and_count() {
    let mut state = MetricStateV2::new(1, "svc".into(), vec!["team".into()], 2);
    let breach = |run: &str, team: &str, policy: Option<&str>| {
        let mut event = BudgetBreachEvent::new_cost(
            "bot",
            run,
            hekma_engine::BreachScope::Cumulative,
            Micros(1_000_000),
            Micros(2_500_000),
            hekma_engine::EstimateLabel::Estimated,
            BreachAction::Warn,
            "engine-observed",
            "t",
        );
        event.control_depth = Some(ControlDepth::Supervised);
        event.policy = policy.map(str::to_string);
        event.labels = vec![("team".into(), team.into())];
        EngineEvent::BudgetBreach(event)
    };
    state.observe_at(&breach("run_A", "a", Some("prod")), 2);
    state.observe_at(&breach("run_B", "b", Some("explicit")), 3);
    state.observe_at(&breach("run_C", "c", None), 4);
    let doc = json(&state);
    let points = metric(&doc, "hekma.budget.breaches").unwrap()["sum"]["dataPoints"]
        .as_array()
        .unwrap();
    let policies: Vec<String> = points
        .iter()
        .flat_map(|p| {
            attrs(p)
                .into_iter()
                .filter(|(k, _)| k == "hekma.policy")
                .map(|(_, v)| v)
        })
        .collect();
    assert_eq!(policies.len(), 3);
    for expected in ["prod", "explicit", "default"] {
        assert!(policies.iter().any(|p| p == expected), "{policies:?}");
    }
    // The cap is two: `c` folded.
    assert!(points.iter().any(|p| attrs(p).contains(&(
        "hekma.label.team".into(),
        crate::otlp::attributes::OVERFLOW_VALUE.into()
    ))));
    let folded = &metric(&doc, "hekma.otlp.folded").unwrap()["sum"]["dataPoints"][0]["asInt"];
    assert_eq!(
        *folded, "1",
        "one breach observation folded (its cost point shares it)"
    );
    let notes = state.take_notes();
    assert!(notes.iter().any(|n| n.contains("\"team\"")), "{notes:?}");
    // The cost series keeps its mandatory estimate label.
    let cost = &metric(&doc, "hekma.usage.cost").unwrap()["sum"]["dataPoints"][0];
    assert!(attrs(cost).contains(&("hekma.estimate_state".into(), "estimated".into())));
    assert_eq!(cost["asDouble"], 2.5);
}

#[test]
fn the_exporter_state_switches_exposition_and_keeps_v1_whole() {
    let event = usage(
        "run_W",
        Some("bot"),
        ControlDepth::Wire,
        &[("team", "core")],
    );
    let mut v1 = ExporterState::new(Exposition::V1, 1, "svc".into(), Vec::new(), 200);
    let mut v2 = ExporterState::new(Exposition::V2, 1, "svc".into(), vec!["team".into()], 200);
    assert_eq!((v1.version(), v2.version()), ("v1", "v2"));
    for state in [&mut v1, &mut v2] {
        state.observe(&event);
        state.sample(ExportCounters {
            unscented_served: 3,
            unscented_refused: 1,
            telemetry_accepted: 7,
            telemetry_skipped: 2,
        });
        state.note_dropped_events(1);
        state.note_dropped_batch();
        state.note_rejected_points(2);
        assert_eq!(state.dropped(), 4);
        assert_eq!(state.in_flight(), 1);
        state.mark_delivered();
        assert_eq!(state.in_flight(), 0);
        assert!(state.take_notes().is_empty());
    }
    let v1_doc = serde_json::to_value(v1.snapshot(5)).unwrap().to_string();
    assert!(v1_doc.contains("hekma.run_id"), "v1 keeps the run id");
    assert!(!v1_doc.contains("exemplars") && !v1_doc.contains("hekma.control_depth"));
    let v2_doc = serde_json::to_value(v2.snapshot(5)).unwrap();
    let received = &metric(&v2_doc, "hekma.telemetry.received").unwrap()["sum"]["dataPoints"];
    assert_eq!(received[0]["asInt"], "7");
    assert_eq!(received[1]["asInt"], "2");
}

/// Story 22-4: a Run event naming a bypass detection.
fn detected(run: &str, cause: &str) -> EngineEvent {
    let mut event: hekma_engine::RunEvent = serde_json::from_value(serde_json::json!({
        "schema_version": 1,
        "change": "bypass-detected",
        "run_id": run,
        "control_depth": "supervised",
        "wire_path": true,
        "status": "active",
        "anomalies": ["bypass"],
        "labels": [],
        "cause": cause,
        "at": "t",
    }))
    .unwrap();
    event.labels = vec![hekma_engine::Label::bound("team", "core")];
    EngineEvent::Run(event)
}

#[test]
fn a_bypass_counts_by_host_with_the_run_as_exemplar_and_informational_ones_do_not() {
    let mut state = MetricStateV2::new(1, "svc".into(), vec!["team".into()], 200);
    let doc = json(&state);
    assert!(
        metric(&doc, "hekma.bypass.detected").is_none(),
        "nothing yet"
    );
    state.observe_at(&detected("run_A", "api.x.com"), 2);
    state.observe_at(&detected("run_B", "api.x.com"), 3);
    state.observe_at(&detected("run_C", "api.y.com (informational: no-wire)"), 4);
    let doc = json(&state);
    let points = metric(&doc, "hekma.bypass.detected").unwrap()["sum"]["dataPoints"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(points.len(), 1, "the informational one is not a bypass");
    let point = &points[0];
    let found = attrs(point);
    assert!(found.contains(&("hekma.provider.host".into(), "api.x.com".into())));
    assert!(found.contains(&("hekma.control_depth".into(), "supervised".into())));
    assert!(found.contains(&("hekma.label.team".into(), "core".into())));
    assert!(found.iter().all(|(key, _)| key != "hekma.run_id"));
    assert_eq!(point["asInt"], "2");
    let runs: Vec<&str> = point["exemplars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            e["filteredAttributes"][0]["value"]["stringValue"]
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(runs, vec!["run_B", "run_A"]);
}

/// A Run event for a status change carrying `anomalies`.
fn status_event(run: &str, change: &str, status: &str, anomalies: &[&str]) -> EngineEvent {
    let event: hekma_engine::RunEvent = serde_json::from_value(serde_json::json!({
        "schema_version": 1,
        "change": change,
        "run_id": run,
        "control_depth": "wire",
        "wire_path": true,
        "status": status,
        "anomalies": anomalies,
        "labels": [],
        "at": "t",
    }))
    .unwrap();
    EngineEvent::Run(event)
}

#[test]
fn going_silent_counts_once_per_marking_and_again_after_the_run_recovers() {
    let mut state = MetricStateV2::new(1, "svc".into(), Vec::new(), 200);
    let anomaly_count = |state: &MetricStateV2| {
        let doc = json(state);
        metric(&doc, "hekma.run.anomalies").and_then(|family| {
            family["sum"]["dataPoints"]
                .as_array()?
                .iter()
                .find(|point| {
                    attrs(point).contains(&("hekma.anomaly".into(), "going-silent".into()))
                        && attrs(point).contains(&("hekma.control_depth".into(), "wire".into()))
                })
                .map(|point| point["asInt"].as_str().unwrap().to_string())
        })
    };
    // The exporter watches the Run from its creation (a Run first seen
    // mid-life is seeded, its flags remembered and not counted).
    state.observe_at(&status_event("run_Q", "created", "active", &[]), 1);
    assert_eq!(anomaly_count(&state), None, "nothing yet");
    // The sweep marks the Run silent: one count.
    state.observe_at(
        &status_event("run_Q", "status-changed", "silent", &["going-silent"]),
        2,
    );
    assert_eq!(anomaly_count(&state).as_deref(), Some("1"));
    // A later event on the same still-silent Run is not a second gain.
    state.observe_at(
        &status_event("run_Q", "labels-changed", "silent", &["going-silent"]),
        3,
    );
    assert_eq!(anomaly_count(&state).as_deref(), Some("1"));
    // Back to active clears the flag; going silent again counts again.
    state.observe_at(&status_event("run_Q", "status-changed", "active", &[]), 4);
    state.observe_at(
        &status_event("run_Q", "status-changed", "silent", &["going-silent"]),
        5,
    );
    assert_eq!(anomaly_count(&state).as_deref(), Some("2"));
    // The end carries no live flag and forgets the Run.
    state.observe_at(&status_event("run_Q", "ended", "ended", &[]), 6);
    assert_eq!(anomaly_count(&state).as_deref(), Some("2"));
}

/// The OTLP enum is UNSPECIFIED = 0, DELTA = 1, CUMULATIVE = 2; every v2
/// sum and histogram is a running total since the host started, so each
/// says `2` on the wire (a collector that honours the field reads `1` as
/// deltas). Gauges carry no temporality.
#[test]
fn every_v2_sum_and_histogram_says_cumulative_two_on_the_wire() {
    let mut state = MetricStateV2::new(1, "svc".into(), Vec::new(), 200);
    state.observe_at(
        &usage("run_S", Some("bot"), ControlDepth::Supervised, &[]),
        2,
    );
    state.observe_at(&detected("run_S", "api.x.com"), 3);
    state.sample(ExportCounters {
        unscented_served: 1,
        unscented_refused: 1,
        telemetry_accepted: 1,
        telemetry_skipped: 1,
    });
    let wire = serde_json::to_string(&state.snapshot(5)).unwrap();
    let body: serde_json::Value = serde_json::from_str(&wire).unwrap();
    let (mut sums, mut histograms) = (0, 0);
    for family in body["resourceMetrics"][0]["scopeMetrics"][0]["metrics"]
        .as_array()
        .unwrap()
    {
        let name = &family["name"];
        if let Some(sum) = family.get("sum") {
            sums += 1;
            assert_eq!(sum["aggregationTemporality"], 2, "{name}");
        }
        if let Some(histogram) = family.get("histogram") {
            histograms += 1;
            assert_eq!(histogram["aggregationTemporality"], 2, "{name}");
        }
    }
    assert!(sums >= 4 && histograms == 1, "{wire}");
}

/// A Run event of `change` for `run`, carrying `anomalies` after the change.
fn run_event(change: &str, run: &str, anomalies: &[&str]) -> EngineEvent {
    EngineEvent::Run(
        serde_json::from_value(serde_json::json!({
            "schema_version": 1,
            "change": change,
            "run_id": run,
            "control_depth": "wire",
            "wire_path": true,
            "status": "active",
            "anomalies": anomalies,
            "labels": [],
            "at": "t",
        }))
        .unwrap(),
    )
}

/// The `hekma.run.anomalies` counts, `(anomaly, depth) -> count`.
fn anomaly_counts(state: &MetricStateV2) -> BTreeMap<(String, String), u64> {
    let doc = json(state);
    let Some(family) = metric(&doc, "hekma.run.anomalies") else {
        return BTreeMap::new();
    };
    family["sum"]["dataPoints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let found = attrs(point);
            let get = |key: &str| {
                found
                    .iter()
                    .find(|(name, _)| name == key)
                    .map(|(_, value)| value.clone())
                    .unwrap()
            };
            (
                (get("hekma.anomaly"), get("hekma.control_depth")),
                point["asInt"].as_str().unwrap().parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_run_first_seen_after_a_restart_does_not_count_the_flags_it_already_had() {
    // The exporter starts with an empty memory, and a Run that was open
    // before the restart already carries flags the exporter never saw it
    // gain. Its first event seeds that memory and counts nothing; only a
    // flag gained after it is `+1`.
    let mut state = MetricStateV2::new(1, "svc".into(), Vec::new(), 200);
    state.observe_at(
        &run_event("status-changed", "run_old", &["breach", "unscented"]),
        2,
    );
    assert!(
        anomaly_counts(&state).is_empty(),
        "flags the Run had before the exporter saw it are not gains: {:?}",
        anomaly_counts(&state)
    );
    // The same flags again, then one more: only the new one counts.
    state.observe_at(
        &run_event("labels-changed", "run_old", &["breach", "unscented"]),
        3,
    );
    state.observe_at(
        &run_event(
            "anomalies-changed",
            "run_old",
            &["breach", "unscented", "bypass"],
        ),
        4,
    );
    let expected = |pairs: &[(&str, u64)]| -> BTreeMap<(String, String), u64> {
        pairs
            .iter()
            .map(|(anomaly, count)| ((anomaly.to_string(), "wire".to_string()), *count))
            .collect()
    };
    assert_eq!(anomaly_counts(&state), expected(&[("bypass", 1)]));
    // A flag that clears and returns is gained again.
    state.observe_at(
        &run_event("anomalies-changed", "run_old", &["breach", "unscented"]),
        5,
    );
    state.observe_at(
        &run_event(
            "anomalies-changed",
            "run_old",
            &["breach", "unscented", "bypass"],
        ),
        6,
    );
    assert_eq!(anomaly_counts(&state), expected(&[("bypass", 2)]));
}

#[test]
fn a_run_the_exporter_watched_from_its_creation_counts_every_flag_it_gains() {
    let mut state = MetricStateV2::new(1, "svc".into(), Vec::new(), 200);
    // Created with a flag: that is a gain the exporter saw happen.
    state.observe_at(&run_event("created", "run_new", &["unscented"]), 2);
    // Created clean, then flagged: the second event is a gain, not a seed.
    state.observe_at(&run_event("created", "run_clean", &[]), 3);
    state.observe_at(&run_event("anomalies-changed", "run_clean", &["breach"]), 4);
    let counts = anomaly_counts(&state);
    assert_eq!(
        counts.get(&("unscented".to_string(), "wire".to_string())),
        Some(&1)
    );
    assert_eq!(
        counts.get(&("breach".to_string(), "wire".to_string())),
        Some(&1)
    );
    // An ended Run is forgotten: nothing is counted when it ends, and the
    // same id seen again (not as `created`) is seeded, not counted.
    state.observe_at(&run_event("ended", "run_clean", &["breach"]), 5);
    state.observe_at(&run_event("status-changed", "run_clean", &["breach"]), 6);
    assert_eq!(
        anomaly_counts(&state).get(&("breach".to_string(), "wire".to_string())),
        Some(&1)
    );
}

#[test]
fn a_series_the_instance_window_evicts_and_recreates_opens_a_new_cumulative_window() {
    // Evict an instance's series (tokens, breaches and cost) by pushing it
    // past the instance window, observe it again, and its series restart at
    // zero under a new start time, never the old one.
    let mut state = MetricStateV2::new(1, "svc".into(), Vec::new(), 200);
    let window = super::super::attributes::INSTANCE_WINDOW as u64;
    let starts = |state: &MetricStateV2, family: &str, instance: &str| -> Vec<u64> {
        let doc = json(state);
        let Some(metric) = metric(&doc, family) else {
            return Vec::new();
        };
        let points = metric["histogram"]["dataPoints"]
            .as_array()
            .or_else(|| metric["sum"]["dataPoints"].as_array())
            .unwrap();
        points
            .iter()
            .filter(|p| attrs(p).contains(&("hekma.instance".into(), instance.into())))
            .map(|p| p["startTimeUnixNano"].as_str().unwrap().parse().unwrap())
            .collect()
    };
    let breach = |instance: &str| {
        EngineEvent::BudgetBreach(hekma_engine::BudgetBreachEvent::new_cost(
            instance,
            "run_X",
            hekma_engine::BreachScope::Cumulative,
            Micros(100),
            Micros(2_500_000),
            hekma_engine::EstimateLabel::Estimated,
            BreachAction::Warn,
            "self-reported",
            "t",
        ))
    };
    let observe = |state: &mut MetricStateV2, instance: &str, time: u64| {
        state.observe_at(
            &usage("run_X", Some(instance), ControlDepth::Supervised, &[]),
            time,
        );
        state.observe_at(&breach(instance), time);
    };
    observe(&mut state, "first", 100);
    for family in [
        "gen_ai.client.token_usage",
        "hekma.budget.breaches",
        "hekma.usage.cost",
    ] {
        assert_eq!(
            starts(&state, family, "first"),
            vec![100; if family.starts_with("gen_ai") { 2 } else { 1 }],
            "{family}"
        );
    }
    for n in 0..window {
        observe(&mut state, &format!("other-{n}"), 200 + n);
    }
    for family in [
        "gen_ai.client.token_usage",
        "hekma.budget.breaches",
        "hekma.usage.cost",
    ] {
        assert!(
            starts(&state, family, "first").is_empty(),
            "{family} evicted"
        );
    }
    observe(&mut state, "first", 9_000);
    for family in [
        "gen_ai.client.token_usage",
        "hekma.budget.breaches",
        "hekma.usage.cost",
    ] {
        let found = starts(&state, family, "first");
        assert!(
            !found.is_empty() && found.iter().all(|s| *s == 9_000),
            "{family}: {found:?}"
        );
    }
    // The recreated tokens series restarted at zero (one observation of 100).
    let doc = json(&state);
    let point = metric(&doc, "gen_ai.client.token_usage").unwrap()["histogram"]["dataPoints"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| attrs(p).contains(&("hekma.instance".into(), "first".into())))
        .unwrap()
        .clone();
    assert_eq!(point["count"], "1");
}

#[test]
fn v2_emits_ordinary_usage_cost_duration_histogram_reconciled_and_call_dispositions() {
    use hekma_engine::{
        BreachAction, BreachDimension, MetricObservation, Micros, PriceProvenance, TimeWindow,
        WindowBreach, WindowScopeKind,
    };
    let mut state = MetricStateV2::new(10, "svc".into(), vec!["team".into()], 200);
    let mut labels = std::collections::BTreeMap::new();
    labels.insert("team".into(), "finops".into());

    // Ordinary priced usage delta (catalog provenance)
    state.observe_metric_at(
        &MetricObservation::UsageCost {
            run_id: "run_1".into(),
            instance: Some("coder".into()),
            control_depth: Some(ControlDepth::Supervised),
            labels: labels.clone(),
            model: Some("claude-sonnet-4".into()),
            cost_micros: Micros(1_250_000),
            provenance: PriceProvenance::Catalog,
        },
        100,
    );
    // Reconciled actual cost
    state.observe_metric_at(
        &MetricObservation::ReconciledCost {
            run_id: "run_1".into(),
            instance: Some("coder".into()),
            control_depth: Some(ControlDepth::Supervised),
            labels: labels.clone(),
            cost_micros: Micros(1_200_000),
        },
        110,
    );
    // Proxy operation duration histogram
    state.observe_metric_at(
        &MetricObservation::OperationDuration {
            run_id: "run_1".into(),
            instance: Some("coder".into()),
            control_depth: Some(ControlDepth::Supervised),
            labels: labels.clone(),
            model: Some("claude-sonnet-4".into()),
            duration_secs: 0.42,
        },
        120,
    );
    // Held call & disposition counter
    state.observe_metric_at(
        &MetricObservation::CallDisposition {
            run_id: "run_1".into(),
            instance: Some("coder".into()),
            control_depth: Some(ControlDepth::Supervised),
            labels: labels.clone(),
            disposition: "hold".into(),
            held: true,
        },
        130,
    );
    // Rolling window breach
    state.observe_metric_at(
        &MetricObservation::WindowBreach {
            run_id: "run_1".into(),
            instance: Some("coder".into()),
            control_depth: Some(ControlDepth::Supervised),
            labels,
            breach: WindowBreach::new(
                WindowScopeKind::Instance,
                "coder",
                Some(TimeWindow::Daily),
                BreachDimension::Dollars,
                BreachAction::Block,
                1_000_000,
                1_250_000,
                "2026-12-24",
            ),
        },
        140,
    );

    let doc = json(&state);
    // Cost has both `catalog` ($1.25) and `reconciled` ($1.20) series.
    let cost_points = metric(&doc, "hekma.usage.cost").unwrap()["sum"]["dataPoints"]
        .as_array()
        .unwrap();
    assert_eq!(cost_points.len(), 2);
    assert!(cost_points.iter().any(|p| {
        attrs(p).contains(&("hekma.estimate_state".into(), "catalog".into()))
            && (p["asDouble"].as_f64().unwrap() - 1.25).abs() < 1e-6
    }));
    assert!(cost_points.iter().any(|p| {
        attrs(p).contains(&("hekma.estimate_state".into(), "reconciled".into()))
            && (p["asDouble"].as_f64().unwrap() - 1.20).abs() < 1e-6
    }));

    // Operation duration histogram emitted with unit `s` and count `1`.
    let dur = metric(&doc, "gen_ai.client.operation_duration").unwrap();
    assert_eq!(dur["unit"], "s");
    let dur_pt = &dur["histogram"]["dataPoints"][0];
    assert_eq!(dur_pt["count"], "1");
    assert!((dur_pt["sum"].as_f64().unwrap() - 0.42).abs() < 1e-6);

    // Held calls & disposition counters emitted.
    assert_eq!(
        metric(&doc, "hekma.calls.held").unwrap()["sum"]["dataPoints"][0]["asInt"],
        "1"
    );
    assert_eq!(
        metric(&doc, "hekma.calls.disposition").unwrap()["sum"]["dataPoints"][0]["asInt"],
        "1"
    );
    // Window breach counter emitted with `daily` scope.
    let breach_pt = &metric(&doc, "hekma.budget.breaches").unwrap()["sum"]["dataPoints"][0];
    assert!(attrs(breach_pt).contains(&("hekma.budget.scope".into(), "daily".into())));
}
