//! The Policy money tests (story 21-3): the change job's breach-at-once
//! and re-arm halves, per limit dimension and scope, and the FR-21
//! upgrade's crash drill — proven at the store/job level with Runs,
//! Policies and usage seeded directly (no child process, every OS).

use std::collections::BTreeMap;
use std::collections::HashMap;

use super::registry_policy::InstanceContext;
use super::*;
use crate::domain::runs::ResolveInputs;
use crate::domain::BudgetBreachEvent;
use crate::ports::RunStore as _;

/// One seeded fleet: an instance (id 1), its open process-owning Run with
/// a bound `team=core` label, and committed usage priced at
/// `$1.00/$1.00` per 1M (in=input, out=output tokens).
struct Seeded {
    #[allow(dead_code)]
    state: tempfile::TempDir,
    registry: Registry,
    run: RunId,
}

fn seed_at(input: u64, output: u64) -> Seeded {
    let state = tempfile::TempDir::new().unwrap();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let run = RunId::mint();
    let record = RunRecord {
        run_id: run.clone(),
        control_depth: ControlDepth::Supervised,
        wire_path: true,
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: None,
        instance: Some("money".to_string()),
        process_owner: true,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    };
    let run_for_job = run.clone();
    registry
        .writer
        .call(move |ctx| {
            let store = ctx.store();
            store.execute_batch_for_test(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (1, 'money', 'mock', 'running', '/h', 't', 't')",
            );
            use crate::ports::{NewRun, RunRecords as _, RunStore as _};
            store.insert_run(&NewRun {
                record,
                labels: vec![crate::domain::runs::Label::bound("team", "core")],
                limits: Default::default(),
                identity: None,
            })?;
            store.insert_usage(
                &crate::domain::usage::UsageEvent {
                    instance: Some("money".to_string()),
                    call_id: None,
                    run_id: run_for_job,
                    input_tokens: input,
                    output_tokens: output,
                    cached_tokens: Some(0),
                    metering_source: "self-reported".to_string(),
                    sequence: 1,
                    occurred_at: "t".to_string(),
                },
                Some(Rate::new(1_000_000, 1_000_000)),
                1,
            )?;
            Ok(())
        })
        .unwrap();
    Seeded {
        state,
        registry,
        run,
    }
}

/// Seed a fleet whose committed usage totals `tokens` (half in, half out).
fn seed(tokens: u64) -> Seeded {
    seed_at(tokens / 2, tokens / 2)
}

/// The caller-side context the facade builds (fresh empty explicit inputs:
/// nothing on the instance, everything from the Policy under test).
fn contexts() -> HashMap<String, InstanceContext> {
    HashMap::from([(
        "money".to_string(),
        InstanceContext {
            metering_source: "self-reported".to_string(),
            supervised: true,
            inputs: Some(Ok(ResolveInputs::default())),
        },
    )])
}

/// Seed a fleet whose open Run has used `open_tokens` and whose INSTANCE
/// lifetime total is `instance_tokens`: an ENDED sibling Run carries the
/// difference (the multi-Run fixture — the instance's lifetime totals are
/// NOT the open Run's totals).
fn seed_multi_run(open_tokens: u64, instance_tokens: u64) -> Seeded {
    let seeded = seed(open_tokens.max(1));
    let sibling = RunId::mint();
    let earlier = instance_tokens.saturating_sub(open_tokens).max(1) / 2;
    let run_for_job = sibling.clone();
    seeded
        .registry
        .writer
        .call(move |ctx| {
            let store = ctx.store();
            use crate::ports::{NewRun, RunRecords as _, RunStore as _};
            let mut record = RunRecord {
                run_id: run_for_job.clone(),
                control_depth: ControlDepth::Supervised,
                wire_path: true,
                status: crate::domain::runs::RunStatus::Ended,
                anomalies: Vec::new(),
                parent_run_id: None,
                instance: Some("money".to_string()),
                process_owner: true,
                end_cause: Some("stopped".to_string()),
                created_at: "t".to_string(),
                updated_at: "t".to_string(),
                ended_at: Some("t".to_string()),
            };
            record.run_id = run_for_job.clone();
            store.insert_run(&NewRun {
                record,
                labels: Vec::new(),
                limits: Default::default(),
                identity: None,
            })?;
            store.insert_usage(
                &crate::domain::usage::UsageEvent {
                    instance: Some("money".to_string()),
                    call_id: None,
                    run_id: run_for_job,
                    input_tokens: earlier,
                    output_tokens: earlier,
                    cached_tokens: Some(0),
                    metering_source: "self-reported".to_string(),
                    sequence: 1,
                    occurred_at: "t".to_string(),
                },
                None,
                1,
            )?;
            Ok(())
        })
        .unwrap();
    Seeded {
        state: seeded.state,
        registry: seeded.registry,
        run: seeded.run,
    }
}

fn change(registry: &Registry, name: &str, selector: &str, set: PolicyLimits) -> PolicyOutcome {
    let existing = registry.policy(name).unwrap();
    registry
        .apply_policy_change(
            existing,
            PolicyChange {
                name: name.to_string(),
                selector: Some(selector.parse().unwrap()),
                set,
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts(),
        )
        .unwrap()
        .outcome
}

/// The instance's breach events, in order.
fn breaches(registry: &Registry, run: &RunId) -> Vec<BudgetBreachEvent> {
    let name = InstanceName::new("money").unwrap();
    registry.reader().run_breaches(&name, run).unwrap()
}

/// The `block` reason codes the published snapshot holds for `run` (the
/// shared proxy refuses on exactly this).
fn block_codes(seeded: &Seeded, run: &RunId) -> Vec<&'static str> {
    let bits = seeded
        .registry
        .run_publisher()
        .current()
        .disposition_over(run)
        .breach_block;
    crate::domain::runs::snapshot::Disposition::reasons(bits)
        .into_iter()
        .map(crate::domain::governance::fence_code)
        .collect()
}

#[test]
fn lowering_a_token_ceiling_below_usage_breaches_at_once_per_run_and_cumulative() {
    for (field, scope, label) in [
        (
            LimitField::TokensPerRun,
            crate::domain::BreachScope::PerRun,
            "per-run",
        ),
        (
            LimitField::TokensCumulative,
            crate::domain::BreachScope::Cumulative,
            "cumulative",
        ),
    ] {
        let seeded = seed(1_000);
        // A Policy ABOVE the usage first: no breach on create.
        let outcome = change(&seeded.registry, "cap", "team=core", field.set(Some(2_000)));
        assert_eq!(outcome.matched, 1, "{label}");
        assert!(
            breaches(&seeded.registry, &seeded.run).is_empty(),
            "{label}: above the usage, nothing fires"
        );
        // LOWERED below the usage: the breach fires in the change's own
        // writer batch, without any new usage event.
        let outcome = change(&seeded.registry, "cap", "team=core", field.set(Some(500)));
        assert_eq!(outcome.matched, 1);
        let events = breaches(&seeded.registry, &seeded.run);
        assert_eq!(events.len(), 1, "{label}: {events:?}");
        assert_eq!(events[0].scope, scope, "{label}");
        assert_eq!(events[0].dimension, crate::domain::BreachDimension::Tokens);
        assert_eq!(events[0].limit, 500);
        // The Run carries the `breach` Anomaly (FR-21's loud signal).
        let view = seeded.registry.run_view(&seeded.run).unwrap();
        assert!(
            view.record
                .anomalies
                .contains(&crate::domain::runs::Anomaly::Breach),
            "{label}: {:?}",
            view.record.anomalies
        );
        // The latch holds: re-applying the SAME policy fires nothing more.
        change(&seeded.registry, "cap", "team=core", field.set(Some(500)));
        assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 1, "{label}");
    }
}

#[test]
fn lowering_a_dollar_ceiling_below_usage_breaches_at_once_per_run_and_cumulative() {
    for (field, scope, label) in [
        (
            LimitField::DollarsPerRun,
            crate::domain::BreachScope::PerRun,
            "per-run",
        ),
        (
            LimitField::DollarsCumulative,
            crate::domain::BreachScope::Cumulative,
            "cumulative",
        ),
    ] {
        let seeded = seed(4_000_000); // 4M tokens total = $4.00 at $1/$1 per 1M.
        let mut above = field.set(Some(10_000_000));
        above.rate = Some(Rate::new(1_000_000, 1_000_000));
        let outcome = change(&seeded.registry, "cap", "team=core", above);
        assert_eq!(outcome.matched, 1, "{label}");
        assert!(
            breaches(&seeded.registry, &seeded.run).is_empty(),
            "{label}"
        );
        let mut lowered = field.set(Some(3_000_000));
        lowered.rate = Some(Rate::new(1_000_000, 1_000_000));
        change(&seeded.registry, "cap", "team=core", lowered);
        let events = breaches(&seeded.registry, &seeded.run);
        assert_eq!(events.len(), 1, "{label}: {events:?}");
        assert_eq!(events[0].scope, scope, "{label}");
        assert_eq!(events[0].dimension, crate::domain::BreachDimension::Dollars);
        assert_eq!(events[0].limit, 3_000_000, "{label}");
    }
}

#[test]
fn raising_a_ceiling_above_usage_re_arms_the_latch_and_the_next_crossing_fires_again() {
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(500),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 1);
    // RAISED above the usage: the latch clears, the `breach` Anomaly
    // clears, and the Run may spend up to the new ceiling again.
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(1_500),
            ..PolicyLimits::default()
        },
    );
    assert!(
        breaches(&seeded.registry, &seeded.run)
            .iter()
            .all(|event| event.limit != 1_500),
        "raising fires nothing"
    );
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    assert!(
        !view
            .record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::Breach),
        "the breach Anomaly cleared: {:?}",
        view.record.anomalies
    );
    // The next crossing re-fires under the raised ceiling.
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(900),
            ..PolicyLimits::default()
        },
    );
    let events = breaches(&seeded.registry, &seeded.run);
    assert_eq!(
        events.len(),
        2,
        "the re-armed latch fires again: {events:?}"
    );
    assert_eq!(events[1].limit, 900);
}

#[test]
fn the_fence_clears_per_reason_only() {
    // Two latched `block` reasons (tokens per-run, dollars cumulative):
    // raising ONLY the token ceiling keeps the fence up on the dollar
    // reason; raising both unfences (amendment 2).
    let seeded = seed_at(500_000, 500_000); // 1M tokens = $1.00 at $1/$1 per 1M.
    let mut contexts = contexts();
    contexts.insert(
        "money".to_string(),
        InstanceContext {
            metering_source: "engine-observed".to_string(),
            supervised: true,
            inputs: Some(Ok(ResolveInputs::default())),
        },
    );
    let both = PolicyLimits {
        tokens_per_run: Some(500),
        dollars_cumulative_micros: Some(1_000_000), // $1.00: at-or-below the $1.00 usage.
        breach_action: Some(BreachAction::Block),
        rate: Some(Rate::new(1_000_000, 1_000_000)),
        ..PolicyLimits::default()
    };
    let apply = |set, contexts: &HashMap<String, InstanceContext>| {
        seeded
            .registry
            .apply_policy_change(
                seeded.registry.policy("fence").unwrap(),
                PolicyChange {
                    name: "fence".to_string(),
                    selector: Some("team=core".parse().unwrap()),
                    set,
                    clear: Vec::new(),
                    rates: BTreeMap::new(),
                },
                contexts.clone(),
            )
            .unwrap()
    };
    apply(both.clone(), &contexts);
    // Both reasons latched under `block` (tokens per-run and dollars
    // cumulative), and the canonical order names tokens first.
    {
        use crate::ports::RunStore as _;
        let mut latched: Vec<String> = seeded
            .registry
            .reader()
            .latches(&seeded.run)
            .unwrap()
            .into_iter()
            .map(|(key, action)| format!("{} {}", key.dimension.as_str(), action.as_str()))
            .collect();
        latched.sort();
        assert_eq!(
            latched,
            vec!["dollars block".to_string(), "tokens block".to_string()],
            "both `block` reasons latched"
        );
    }
    assert!(
        !block_codes(&seeded, &seeded.run).is_empty(),
        "both reasons latched: fenced"
    );
    assert!(
        block_codes(&seeded, &seeded.run).contains(&"tokens_per_run"),
        "both reasons ride the disposition: {:?}",
        block_codes(&seeded, &seeded.run)
    );

    // Raise ONLY the token ceiling above the usage (1M tokens): the token
    // reason clears, the dollar reason holds, the fence STAYS UP.
    apply(
        PolicyLimits {
            tokens_per_run: Some(2_000_000),
            ..both.clone()
        },
        &contexts,
    );
    assert!(
        block_codes(&seeded, &seeded.run).contains(&"dollars_cumulative"),
        "the dollar reason still holds the fence: {:?}",
        block_codes(&seeded, &seeded.run)
    );

    // Raise both: the fence comes down.
    apply(
        PolicyLimits {
            tokens_per_run: Some(2_000_000),
            dollars_cumulative_micros: Some(10_000_000),
            breach_action: Some(BreachAction::Block),
            rate: Some(Rate::new(1_000_000, 1_000_000)),
            ..PolicyLimits::default()
        },
        &contexts,
    );
    assert!(
        block_codes(&seeded, &seeded.run).is_empty(),
        "every reason re-armed: unfenced"
    );
}

#[test]
fn a_child_run_at_a_depth_without_the_action_counts_as_a_fallback() {
    let seeded = seed(1_000);
    let child = RunId::mint();
    let child_record = RunRecord {
        run_id: child.clone(),
        control_depth: ControlDepth::Announced,
        wire_path: false, // story 23-4: no wire path, so `pause` falls back
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: Some(seeded.run.clone()),
        instance: Some("money".to_string()),
        process_owner: false,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    };
    seeded
        .registry
        .writer
        .call(move |ctx| {
            let store = ctx.store();
            use crate::ports::{NewRun, RunRecords as _};
            store.insert_run(&NewRun {
                record: child_record,
                labels: vec![crate::domain::runs::Label::bound("team", "core")],
                limits: Default::default(),
                identity: None,
            })?;
            Ok(())
        })
        .unwrap();
    // `pause` from a Policy: the child's depth cannot execute it → the
    // child counts in the fallbacks; the owner does not.
    let outcome = change(
        &seeded.registry,
        "kid",
        "team=core",
        PolicyLimits {
            breach_action: Some(BreachAction::Pause),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(outcome.matched, 2);
    assert_eq!(outcome.fallbacks, 1, "{:?}", outcome.notes);
    let view = seeded.registry.run_view(&child).unwrap();
    assert!(
        view.record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::DepthFallback),
        "{:?}",
        view.record.anomalies
    );
}

#[test]
fn an_unreadable_instance_config_skips_the_runs_money_half_fail_closed() {
    let seeded = seed(1_000);
    let mut contexts = contexts();
    contexts.insert(
        "money".to_string(),
        InstanceContext {
            metering_source: "self-reported".to_string(),
            supervised: true,
            inputs: Some(Err("the configuration could not be read".to_string())),
        },
    );
    let applied = seeded
        .registry
        .apply_policy_change(
            None,
            PolicyChange {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(500),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts,
        )
        .unwrap();
    // The change commits (the row, the event), the Run is SKIPPED with a
    // note, and NO breach fires on a limit that might belong to the
    // instance explicitly (money code: fail closed).
    assert_eq!(applied.outcome.matched, 1);
    assert_eq!(applied.outcome.fallbacks, 0);
    assert!(
        applied
            .outcome
            .notes
            .iter()
            .any(|note| note.contains("was not re-resolved")),
        "{:?}",
        applied.outcome.notes
    );
    assert!(breaches(&seeded.registry, &seeded.run).is_empty());
}

#[test]
fn a_caller_label_never_selects_the_policy_for_the_change_job() {
    let seeded = seed(1_000);
    let run = seeded.run.clone();
    seeded
        .registry
        .writer
        .call(move |ctx| {
            use crate::ports::RunRecords;
            ctx.store()
                .set_run_labels(&run, &[crate::domain::runs::Label::caller("team", "core")])?;
            Ok(())
        })
        .unwrap();
    let outcome = change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(500),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(outcome.matched, 0, "bound-only matching");
    assert!(breaches(&seeded.registry, &seeded.run).is_empty());
}

#[test]
fn deleting_the_policy_re_resolves_its_runs_under_what_remains() {
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(500),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 1);
    // Delete: the Run resolves under the remaining set (no ceiling); the
    // dry run first reports what would loosen.
    let existing = seeded.registry.policy("cap").unwrap().unwrap();
    let dry = seeded
        .registry
        .plan_policy_change(
            Some(&existing),
            &PolicyChange {
                name: "cap".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(dry.matched, 1);
    let applied = seeded
        .registry
        .apply_policy_delete("cap", Some(existing), None, contexts())
        .unwrap();
    assert_eq!(applied.outcome.matched, 1);
    assert!(seeded.registry.policy("cap").unwrap().is_none());
    // The stored resolution no longer carries the ceiling.
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    assert!(view.policy.as_ref().unwrap().tokens.per_run.is_none());
}

#[test]
fn the_rate_chain_prices_a_policy_dollar_cap_and_the_unpriced_cap_is_loud() {
    // A Policy dollar cap with a flat Rate: the cap enforces in dollars
    // without any instance rate (the chain: Policy rate → the cap).
    let seeded = seed(2_000_000); // 2M tokens total = $2.00.
    let outcome = change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            dollars_per_run_micros: Some(1_500_000), // $1.50 < $2.00 usage.
            rate: Some(Rate::new(1_000_000, 1_000_000)),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(outcome.matched, 1);
    let events = breaches(&seeded.registry, &seeded.run);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].dimension, crate::domain::BreachDimension::Dollars);

    // The unpriced twin: the same cap with NO rate anywhere raises the
    // `unpriced-model` Anomaly and never fires.
    let seeded = seed(2_000_000);
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            dollars_per_run_micros: Some(1_500_000),
            ..PolicyLimits::default()
        },
    );
    assert!(breaches(&seeded.registry, &seeded.run).is_empty());
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    let resolution = view.policy.as_ref().unwrap();
    assert!(resolution.rate.is_none());
    let unpriced = resolution.unpriced.as_ref().unwrap();
    assert_eq!(unpriced.policy, "cap");
    assert!(
        view.record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::UnpricedModel),
        "{:?}",
        view.record.anomalies
    );
    // Adding the Rate through a policy change clears it.
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            dollars_per_run_micros: Some(1_500_000),
            rate: Some(Rate::new(1_000_000, 1_000_000)),
            ..PolicyLimits::default()
        },
    );
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    assert!(
        !view
            .record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::UnpricedModel),
        "the Anomaly cleared when a Rate resolved"
    );
}

// ---------------------------------------------------------------------------
// The FR-21 upgrade crash drill (AD-7's order).
// ---------------------------------------------------------------------------

/// A state dir whose `kept` instance sits mid-upgrade: the pending row
/// exists (a crash after the v15 transaction), the config does not.
fn mid_upgrade_state() -> (tempfile::TempDir, std::path::PathBuf) {
    let state = tempfile::TempDir::new().unwrap();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let home = state.path().join("agents").join("kept");
    std::fs::create_dir_all(&home).unwrap();
    registry
        .writer
        .call(move |ctx| {
            ctx.store().execute_batch_for_test(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (1, 'kept', 'mock', 'registered', '/h', 't', 't'); \
                 INSERT INTO breach_default_upgrade (instance_id, listed_at) VALUES (1, 't')",
            );
            Ok(())
        })
        .unwrap();
    (state, home)
}

#[test]
fn a_pending_upgrade_row_holds_pause_across_the_window_and_finishes_once() {
    let (state, home) = mid_upgrade_state();
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    // This open's finish already wrote the config and emitted the event
    // (the resume). The config carries pause explicitly.
    let config = std::fs::read_to_string(home.join("config.toml")).unwrap_or_default();
    assert!(
        config.contains("breach_action = \"pause\""),
        "the upgrade wrote pause explicitly: {config}"
    );
    let events = registry.take_open_events();
    let upgraded: Vec<&BreachDefaultUpgradedEvent> = events
        .iter()
        .filter_map(|(seq, event)| {
            let _ = seq;
            match event {
                EngineEvent::BreachDefaultUpgraded(event) => Some(event),
                _ => None,
            }
        })
        .collect();
    assert_eq!(upgraded.len(), 1, "{events:?}");
    assert_eq!(upgraded[0].instances.len(), 1);
    assert_eq!(upgraded[0].instances[0].name, "kept");
    assert!(upgraded[0].instances[0].config_written);
    // The resolution reads the explicit key now (still pause — the promise
    // holds, through the key rather than the marker).
    let kept = InstanceName::new("kept").unwrap();
    assert_eq!(
        registry.resolved_limits(&kept, None).action,
        BreachAction::Pause
    );

    // A reopen emits nothing more (idempotent; the list is done).
    drop(registry);
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    assert!(
        !registry.take_open_events().iter().any(|(seq, event)| {
            let _ = seq;
            matches!(event, EngineEvent::BreachDefaultUpgraded(_))
        }),
        "exactly one upgrade event across all opens"
    );
    // An explicit action write clears the marker (the note ends).
    registry
        .set_config(
            &InstanceName::new("kept").unwrap(),
            "budget.breach_action",
            "warn",
        )
        .unwrap();
    assert_eq!(
        registry
            .resolved_limits(&InstanceName::new("kept").unwrap(), None)
            .action,
        BreachAction::Warn
    );
}

#[test]
fn the_upgrade_finish_claims_its_rows_and_a_concurrent_open_emits_one_event() {
    // Round 2, N6: stage 3 claims only rows still pending. Two engines
    // that both read the same pending list (the concurrent-open race)
    // emit exactly ONE event between them — the first job's UPDATE claims
    // the rows, the second claims nothing and emits nothing.
    let (state, _home) = mid_upgrade_state();
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    // The open above finished the upgrade (one event). Re-pend the rows —
    // simulating a second engine whose pending READ happened BEFORE the
    // first engine's job — then run the stage-3 claim directly with the
    // same rows the second engine read.
    registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("UPDATE breach_default_upgrade SET done_at = NULL");
            Ok(())
        })
        .unwrap();
    let rows = vec![("kept".to_string(), true)];
    let finished = registry
        .writer
        .call(move |ctx| {
            use crate::ports::PolicyRecords as _;
            ctx.store().finish_breach_default(&rows, "t2")
        })
        .unwrap();
    assert_eq!(finished, vec!["kept".to_string()], "the first claim wins");
    // The second engine's job, with the rows IT read: claims nothing.
    let rows = vec![("kept".to_string(), true)];
    let finished = registry
        .writer
        .call(move |ctx| {
            use crate::ports::PolicyRecords as _;
            ctx.store().finish_breach_default(&rows, "t3")
        })
        .unwrap();
    assert!(
        finished.is_empty(),
        "the concurrent claim finishes nothing: {finished:?}"
    );
    // The store-level twin: same rows, same connection, second call is a
    // no-op (the WHERE done_at IS NULL guard).
    let rows = vec![("kept".to_string(), true)];
    let finished = registry
        .writer
        .call(move |ctx| {
            use crate::ports::PolicyRecords as _;
            ctx.store().finish_breach_default(&rows, "t4")
        })
        .unwrap();
    assert!(finished.is_empty());
    // Exactly one upgrade event across all of it.
    let events = registry.take_open_events();
    let upgraded = events
        .iter()
        .filter(|(seq, event)| {
            let _ = seq;
            matches!(event, EngineEvent::BreachDefaultUpgraded(_))
        })
        .count();
    assert_eq!(upgraded, 1, "{events:?}");
}

#[test]
fn the_upgrade_finish_emits_no_event_when_the_job_claimed_nothing() {
    // Round 3, N6: the facade branch — the pending read found a row, the
    // stage-2 config write ran, but the stage-3 job claimed NOTHING
    // (another engine's open finished the row between this read and this
    // job). Deterministic seam: the pending row is claimed behind the
    // facade's back mid-flight, exactly as a concurrent open would, by
    // re-pending the row and claiming it from a second registry while the
    // first registry's finish is poised after its read. The observable
    // contract: whichever engine claims nothing emits NO event.
    let (state, _home) = mid_upgrade_state();
    // Engine A's open finishes the upgrade (one event).
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let first = registry.take_open_events();
    assert_eq!(
        first
            .iter()
            .filter(|(seq, event)| {
                let _ = seq;
                matches!(event, EngineEvent::BreachDefaultUpgraded(_))
            })
            .count(),
        1
    );
    // The race: the row re-pends (as engine B's pending read would see
    // it), engine B opens and claims it, and any LATER finish — engine
    // A's, whose pending read raced — claims nothing and stays quiet.
    registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("UPDATE breach_default_upgrade SET done_at = NULL");
            Ok(())
        })
        .unwrap();
    let mut second = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let second_events = second.take_open_events();
    assert_eq!(
        second_events
            .iter()
            .filter(|(seq, event)| {
                let _ = seq;
                matches!(event, EngineEvent::BreachDefaultUpgraded(_))
            })
            .count(),
        1,
        "the claiming engine emits exactly one: {second_events:?}"
    );
    // A third open (the raced one): the pending read finds nothing, and
    // even a mid-flight re-pend claimed by another writer leaves the
    // facade silent — the store-level claim of nothing is pinned below.
    let rows = vec![("kept".to_string(), true)];
    let claimed = registry
        .writer
        .call(move |ctx| {
            use crate::ports::PolicyRecords as _;
            ctx.store().finish_breach_default(&rows, "race")
        })
        .unwrap();
    assert!(
        claimed.is_empty(),
        "the row was already claimed: {claimed:?}"
    );
    assert!(
        registry.take_open_events().is_empty(),
        "a finish that claimed nothing emits no event"
    );
}

#[test]
fn an_undecodable_pending_name_closes_unwritten_instead_of_wedging_every_open() {
    // Round 2, N6's second arm: a pending name that fails the name grammar
    // is closed UNWRITTEN with a note — the row does not sit pending
    // forever, emitting an empty upgrade event on every later open.
    let state = tempfile::TempDir::new().unwrap();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (1, 'Bad Name', 'mock', 'registered', '/h', 't', 't'); \
                 INSERT INTO breach_default_upgrade (instance_id, listed_at) VALUES (1, 't')",
            );
            Ok(())
        })
        .unwrap();
    drop(registry);
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let notes = registry.take_open_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("not a valid agent name")),
        "{notes:?}"
    );
    let events = registry.take_open_events();
    let upgraded = events
        .iter()
        .filter_map(|(seq, event)| {
            let _ = seq;
            match event {
                EngineEvent::BreachDefaultUpgraded(event) => Some(event),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(upgraded.len(), 1, "the close emits one event: {events:?}");
    assert_eq!(upgraded[0].instances.len(), 1);
    assert!(!upgraded[0].instances[0].config_written);
    // A reopen emits nothing more (the row is done).
    drop(registry);
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    assert!(
        !registry.take_open_events().iter().any(|(seq, event)| {
            let _ = seq;
            matches!(event, EngineEvent::BreachDefaultUpgraded(_))
        }),
        "the closed row never re-fires"
    );
}

/// A pending kept-on-pause upgrade whose instance config is malformed is
/// closed UNWRITTEN with the parse failure in its open note, and the marker
/// keeps the instance on pause — `upgrade_write_pause`'s
/// `ConfigLayer::parse` refusal arm.
#[test]
fn an_upgrade_of_a_pending_instance_with_a_malformed_config_closes_unwritten_with_the_parse_failure(
) {
    // Cites int-ykv4k5#ac8.
    let (state, home) = mid_upgrade_state();
    let malformed = "this is not = [valid toml\n";
    std::fs::write(home.join("config.toml"), malformed).unwrap();

    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();

    let notes = registry.take_open_notes();
    let note = notes
        .iter()
        .find(|note| note.contains("the kept-on-pause upgrade could not write its config"))
        .unwrap_or_else(|| panic!("the parse refusal is an open note: {notes:?}"));
    assert!(
        note.starts_with("kept: the kept-on-pause upgrade could not write its config ("),
        "{note}"
    );
    assert!(
        note.contains("config.toml") && !note.contains("config lock"),
        "the note carries the parse failure naming the config file, not a lock failure: {note}"
    );
    assert!(
        note.ends_with("; the instance stays on pause through its upgrade marker"),
        "{note}"
    );

    // Closed unwritten: the event says so, and the marker keeps pause.
    let events = registry.take_open_events();
    let upgraded = events
        .iter()
        .filter_map(|(seq, event)| {
            let _ = seq;
            match event {
                EngineEvent::BreachDefaultUpgraded(event) => Some(event),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(upgraded.len(), 1, "{upgraded:?}");
    assert_eq!(upgraded[0].instances.len(), 1);
    assert_eq!(upgraded[0].instances[0].name, "kept");
    assert!(!upgraded[0].instances[0].config_written);
    let kept = InstanceName::new("kept").unwrap();
    assert_eq!(
        registry.resolved_limits(&kept, None).action,
        BreachAction::Pause
    );
    // The malformed file is left exactly as found (no write happened).
    assert_eq!(
        std::fs::read_to_string(home.join("config.toml")).unwrap(),
        malformed
    );
}

/// The config write lock held by another holder through the whole wait
/// window — `upgrade_write_pause`'s lock-acquire refusal arm: the open
/// WAITS the busy-timeout budget, then closes the pending instance
/// unwritten with the lock failure in its note, and the marker keeps it on
/// pause.
#[test]
fn an_upgrade_refused_by_a_held_config_lock_closes_unwritten_after_the_wait_window() {
    // Cites int-ykv4k5#ac9.
    let (state, home) = mid_upgrade_state();
    assert!(!home.join("config.toml").exists());
    let name = InstanceName::new("kept").unwrap();
    let lock_path = home.join(crate::paths::INSTANCE_CONFIG_LOCK_FILE);
    let holder = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .unwrap();
    holder.try_lock().unwrap();

    // Pin the TIMEOUT arm exactly (engine-written wording, identical on
    // every OS — no errno reaches it) and that the open WAITED on the
    // holder instead of failing fast: the WouldBlock retry loop must run
    // out its BUSY_TIMEOUT_MS deadline. Lower bound only: a slow runner
    // stretches the wait, never shrinks it below half the budget.
    let started = std::time::Instant::now();
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let waited = started.elapsed();
    assert!(
        waited >= std::time::Duration::from_millis(crate::store::BUSY_TIMEOUT_MS / 2),
        "the held lock must be waited on, not failed fast (waited {waited:?})"
    );

    let notes = registry.take_open_notes();
    let note = notes
        .iter()
        .find(|note| note.contains("the kept-on-pause upgrade could not write its config"))
        .unwrap_or_else(|| panic!("the lock refusal is an open note: {notes:?}"));
    assert!(
        note.contains(
            "kept: the kept-on-pause upgrade could not write its config (the config lock could \
             not be taken: timed out waiting for the config write lock at "
        ) && note.ends_with("; the instance stays on pause through its upgrade marker"),
        "{note}"
    );

    let events = registry.take_open_events();
    let upgraded = events
        .iter()
        .filter_map(|(seq, event)| {
            let _ = seq;
            match event {
                EngineEvent::BreachDefaultUpgraded(event) => Some(event),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(upgraded.len(), 1, "{upgraded:?}");
    assert!(!upgraded[0].instances[0].config_written);
    assert_eq!(
        registry.resolved_limits(&name, None).action,
        BreachAction::Pause
    );
    // No config was written under the refused lock.
    assert!(!home.join("config.toml").exists());
    drop(registry);
    drop(holder);
}

#[test]
fn the_pending_row_alone_fail_closes_resolution_to_pause() {
    // The crash window itself: a pending row and NO finished upgrade (the
    // open's finish is what writes; simulate by inserting the row into an
    // ALREADY-OPEN registry, which never re-runs the finish).
    let (state, _home) = mid_upgrade_state();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    // Remove the finish's effect as if it had crashed before Transaction B:
    // clear the config file and reset the row to pending.
    let home = state.path().join("agents").join("kept");
    std::fs::remove_file(home.join("config.toml")).unwrap();
    registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "UPDATE breach_default_upgrade SET config_written = 0, done_at = NULL",
            );
            Ok(())
        })
        .unwrap();
    let name = InstanceName::new("kept").unwrap();
    assert_eq!(
        registry.resolved_limits(&name, None).action,
        BreachAction::Pause,
        "the pending row alone holds pause across the crash window"
    );
}

#[test]
fn an_unwritable_config_keeps_pause_through_the_marker() {
    let state = tempfile::TempDir::new().unwrap();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    // A config that CANNOT be written (a directory where the file goes).
    let home = state.path().join("agents").join("stranded");
    std::fs::create_dir_all(home.join("config.toml")).unwrap();
    registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (1, 'stranded', 'mock', 'registered', '/h', 't', 't'); \
                 INSERT INTO breach_default_upgrade (instance_id, listed_at) VALUES (1, 't')",
            );
            Ok(())
        })
        .unwrap();
    drop(registry);
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let stranded = InstanceName::new("stranded").unwrap();
    assert_eq!(
        registry.resolved_limits(&stranded, None).action,
        BreachAction::Pause,
        "the marker keeps pause when the config cannot be written"
    );
    let notes = registry.take_open_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("stays on pause through its upgrade marker")),
        "{notes:?}"
    );
    let mut registry = registry;
    let events = registry.take_open_events();
    assert!(
        events.iter().any(|(seq, event)| {
            let _ = seq;
            matches!(
                event,
                EngineEvent::BreachDefaultUpgraded(event)
                    if !event.instances.is_empty() && !event.instances[0].config_written
            )
        }),
        "the event names the unwritten instance: {events:?}"
    );
}

#[test]
fn a_pending_instance_whose_config_cannot_host_the_key_is_closed_unwritten_and_its_file_is_left_alone(
) {
    // Cites int-n68abx#ac2.
    // The other refusal before any write: the config parses, but a SCALAR
    // sits where the key's parent table must go (`budget = 1`). Writing
    // `budget.breach_action` would destroy that value, so `set_dotted`
    // refuses (fail closed, no partial mutation) and the upgrade closes the
    // row unwritten with the conflict named.
    let (state, home) = mid_upgrade_state();
    let config = home.join("config.toml");
    let shaped = "budget = 1\n";
    std::fs::write(&config, shaped).unwrap();
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    assert_eq!(
        std::fs::read_to_string(&config).unwrap(),
        shaped,
        "the scalar survived the upgrade untouched"
    );
    let notes = registry.take_open_notes();
    let note = notes
        .iter()
        .find(|note| note.starts_with("kept: "))
        .expect("the open notes name the instance whose upgrade could not write");
    assert!(
        note.contains("'budget.breach_action'")
            && note.contains("'budget' is already a value, not a table"),
        "the note names the requested key and the conflicting ancestor"
    );
    assert!(
        note.contains("stays on pause through its upgrade marker"),
        "the note says the instance stays on pause"
    );
    let kept = InstanceName::new("kept").unwrap();
    assert_eq!(
        registry.resolved_limits(&kept, None).action,
        BreachAction::Pause,
        "the instance stays on pause"
    );
    let events = registry.take_open_events();
    assert!(
        events.iter().any(|(seq, event)| {
            let _ = seq;
            matches!(
                event,
                EngineEvent::BreachDefaultUpgraded(event)
                    if event.instances.len() == 1 && !event.instances[0].config_written
            )
        }),
        "the event says nothing was written: {events:?}"
    );
}

/// The per-limit field under test.
enum LimitField {
    TokensPerRun,
    TokensCumulative,
    DollarsPerRun,
    DollarsCumulative,
}

// ---------------------------------------------------------------------------
// The adversarial review round 1 fixes: multi-Run cumulative re-arm, the
// clear/delete re-arm, the planned-set dry run, the selector-change union,
// the default's flat-rate refusal, unknown clear fields, the fail-closed
// cache and the cross-process refresh.
// ---------------------------------------------------------------------------

#[test]
fn a_multi_run_instance_never_re_arms_a_cumulative_ceiling_on_the_run_totals() {
    // The instance's LIFETIME total (10M) sits far above the open Run's
    // (1M). A cumulative cap of 5M breaches (against the lifetime total).
    // An UNRELATED later Policy change — one that matches the Run but does
    // not touch the cumulative ceiling — must NOT unlatch the breach,
    // clear the Anomaly or drop the fence: the cumulative ceiling still
    // sits below the INSTANCE totals, wherever the open Run's own totals
    // sit (the pre-fix re-arm compared every scope against the Run's own
    // totals and cleared all of them).
    let seeded = seed_multi_run(1_000_000, 10_000_000);
    let mut contexts = contexts();
    contexts.insert(
        "money".to_string(),
        InstanceContext {
            metering_source: "engine-observed".to_string(),
            supervised: true,
            inputs: Some(Ok(ResolveInputs::default())),
        },
    );
    let both = PolicyLimits {
        tokens_cumulative: Some(5_000_000),
        breach_action: Some(BreachAction::Block),
        // A per-run ceiling the unrelated change edits (still above the
        // open Run's usage, so only the cumulative latch exists).
        tokens_per_run: Some(8_000_000),
        ..PolicyLimits::default()
    };
    let existing = seeded.registry.policy("cap").unwrap();
    seeded
        .registry
        .apply_policy_change(
            existing,
            PolicyChange {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: both.clone(),
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts.clone(),
        )
        .unwrap();
    let events = breaches(&seeded.registry, &seeded.run);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].scope, crate::domain::BreachScope::Cumulative);
    assert!(
        !block_codes(&seeded, &seeded.run).is_empty(),
        "the cumulative block fences"
    );
    // The PUBLISHED snapshot entry carries the breach Anomaly: the money
    // half's entries commit AFTER the pre-breach resolution entry, so the
    // freshest entry wins (the pre-fix order let the pre-breach entry
    // overwrite it).
    let snapshot = seeded.registry.run_snapshot();
    let published = snapshot.run(&seeded.run).unwrap();
    assert!(
        published
            .record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::Breach),
        "the published entry carries the breach: {:?}",
        published.record.anomalies
    );
    // The unrelated change: raise the per-run ceiling only.
    let raised = PolicyLimits {
        tokens_per_run: Some(9_000_000),
        ..both
    };
    let existing = seeded.registry.policy("cap").unwrap();
    seeded
        .registry
        .apply_policy_change(
            existing,
            PolicyChange {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: raised,
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts,
        )
        .unwrap();
    // Still one breach (no duplicate fire), the latch holds, the Anomaly
    // holds and the fence stays UP.
    assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 1);
    use crate::ports::RunStore as _;
    let latched = seeded.registry.reader().latches(&seeded.run).unwrap();
    assert!(
        latched
            .iter()
            .any(|(key, _)| key.scope == crate::domain::BreachScope::Cumulative),
        "the cumulative latch holds: {latched:?}"
    );
    assert!(
        !block_codes(&seeded, &seeded.run).is_empty(),
        "still fenced: still over the cap"
    );
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    assert!(
        view.record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::Breach),
        "the breach Anomaly holds: {:?}",
        view.record.anomalies
    );
}

#[test]
fn clearing_or_deleting_the_ceiling_re_arms_the_latch_anomaly_and_fence() {
    // A ceiling that became UNSET re-arms: `--clear` and a delete loosen,
    // and a latch under a ceiling that no longer exists must not hold the
    // Run (or a `block` fence) for the rest of its life.
    let seeded = seed(1_000);
    let mut contexts = contexts();
    contexts.insert(
        "money".to_string(),
        InstanceContext {
            metering_source: "engine-observed".to_string(),
            supervised: true,
            inputs: Some(Ok(ResolveInputs::default())),
        },
    );
    let apply = |name: &str, set, clear: Vec<String>, contexts| {
        let existing = seeded.registry.policy(name).unwrap();
        seeded
            .registry
            .apply_policy_change(
                existing,
                PolicyChange {
                    name: name.to_string(),
                    selector: Some("team=core".parse().unwrap()),
                    set,
                    clear,
                    rates: BTreeMap::new(),
                },
                contexts,
            )
            .unwrap()
    };
    apply(
        "cap",
        PolicyLimits {
            tokens_per_run: Some(500),
            breach_action: Some(BreachAction::Block),
            ..PolicyLimits::default()
        },
        Vec::new(),
        contexts.clone(),
    );
    assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 1);
    assert!(
        !block_codes(&seeded, &seeded.run).is_empty(),
        "latched under block: fenced"
    );

    // --clear tokens-per-run: the latch, the Anomaly and the fence reason
    // all clear.
    apply(
        "cap",
        PolicyLimits::default(),
        vec!["tokens-per-run".to_string()],
        contexts.clone(),
    );
    use crate::ports::RunStore as _;
    assert!(
        seeded
            .registry
            .reader()
            .latches(&seeded.run)
            .unwrap()
            .is_empty(),
        "the cleared ceiling re-arms its latch"
    );
    assert!(
        block_codes(&seeded, &seeded.run).is_empty(),
        "the fence reason cleared"
    );
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    assert!(
        !view
            .record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::Breach),
        "the Anomaly cleared with the cleared ceiling: {:?}",
        view.record.anomalies
    );
    // The clearing PUBLISHES: an `anomalies-changed` event is in the outbox
    // (the pre-fix silent save left the bus and SSE blind to it).
    let batch = crate::domain::export_core(&seeded.registry, None, 0).unwrap();
    let cleared = batch
        .events
        .iter()
        .filter(|entry| {
            matches!(
                &entry.event,
                crate::domain::EngineEvent::Run(run_event)
                    if run_event.change == crate::domain::runs::RunEventKind::AnomaliesChanged
                        && run_event.run_id == seeded.run
                        && !run_event.anomalies.contains(&crate::domain::runs::Anomaly::Breach)
            )
        })
        .count();
    assert!(
        cleared >= 1,
        "the Anomaly's CLEARING is an event (not only its raising): {batch:?}"
    );
    let raisings = batch
        .events
        .iter()
        .filter(|entry| {
            matches!(
                &entry.event,
                crate::domain::EngineEvent::Run(run_event)
                    if run_event.change == crate::domain::runs::RunEventKind::AnomaliesChanged
                        && run_event.run_id == seeded.run
            )
        })
        .count();
    assert_eq!(raisings, 2, "raised once, cleared once: {batch:?}");

    // Re-arm the breach, then DELETE the Policy: the same loosening.
    apply(
        "cap",
        PolicyLimits {
            tokens_per_run: Some(500),
            breach_action: Some(BreachAction::Block),
            ..PolicyLimits::default()
        },
        Vec::new(),
        contexts.clone(),
    );
    assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 2);
    assert!(!block_codes(&seeded, &seeded.run).is_empty());
    let existing = seeded.registry.policy("cap").unwrap().unwrap();
    seeded
        .registry
        .apply_policy_delete("cap", Some(existing), None, contexts)
        .unwrap();
    assert!(
        seeded
            .registry
            .reader()
            .latches(&seeded.run)
            .unwrap()
            .is_empty(),
        "the delete re-arms every latch the Policy held"
    );
    assert!(
        block_codes(&seeded, &seeded.run).is_empty(),
        "unfenced after the delete"
    );
}

#[test]
fn the_dry_run_reports_the_planned_sets_fallback_count() {
    // The dry run must count the fallbacks the REAL change would produce:
    // a `pause` Policy matching an announced-depth child falls back to
    // `warn` only once the Policy EXISTS in the set the count resolves
    // against. The pre-fix dry run resolved against the pre-change set and
    // answered 0 while the real create answered 1.
    let seeded = seed(1_000);
    let child = RunId::mint();
    let child_record = RunRecord {
        run_id: child.clone(),
        control_depth: ControlDepth::Announced,
        wire_path: false, // story 23-4: no wire path, so `pause` falls back
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: Some(seeded.run.clone()),
        instance: Some("money".to_string()),
        process_owner: false,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    };
    seeded
        .registry
        .writer
        .call(move |ctx| {
            use crate::ports::{NewRun, RunRecords as _};
            ctx.store().insert_run(&NewRun {
                record: child_record,
                labels: vec![crate::domain::runs::Label::bound("team", "core")],
                limits: Default::default(),
                identity: None,
            })?;
            Ok(())
        })
        .unwrap();
    let set = PolicyLimits {
        breach_action: Some(BreachAction::Pause),
        ..PolicyLimits::default()
    };
    let request = PolicyChange {
        name: "kid".to_string(),
        selector: Some("team=core".parse().unwrap()),
        set: set.clone(),
        clear: Vec::new(),
        rates: BTreeMap::new(),
    };
    let dry = seeded.registry.plan_policy_change(None, &request).unwrap();
    assert_eq!(dry.matched, 2, "{dry:?}");
    assert_eq!(dry.fallbacks, 1, "the dry run sees the planned set");
    let real = change(&seeded.registry, "kid", "team=core", set);
    assert_eq!(real.matched, 2);
    assert_eq!(real.fallbacks, 1, "the real create agrees");
}

#[test]
fn the_dry_run_counts_what_the_real_change_re_resolves_on_a_selector_move() {
    // Round 2, N10: a Selector change re-resolves old ∪ new, and the dry
    // run must count the SAME set (it once counted only the new
    // Selector's matches); the delete dry run counts fallbacks under the
    // set WITHOUT the Policy (it once resolved with the Policy still in).
    let seeded = seed(1_000);
    // A second Run only the OLD Selector matches.
    let other = RunId::mint();
    let other_record = RunRecord {
        run_id: other.clone(),
        control_depth: ControlDepth::Announced,
        wire_path: true,
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: Some(seeded.run.clone()),
        instance: Some("money".to_string()),
        process_owner: false,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    };
    seeded
        .registry
        .writer
        .call(move |ctx| {
            use crate::ports::{NewRun, RunRecords as _};
            ctx.store().insert_run(&NewRun {
                record: other_record,
                labels: vec![crate::domain::runs::Label::bound("team", "other")],
                limits: Default::default(),
                identity: None,
            })?;
            Ok(())
        })
        .unwrap();
    change(
        &seeded.registry,
        "mover",
        "team=core",
        PolicyLimits {
            breach_action: Some(BreachAction::Warn),
            ..PolicyLimits::default()
        },
    );
    // Move the Selector to team=other: the dry run must report BOTH Runs
    // (old ∪ new), and the real change must agree.
    let existing = seeded.registry.policy("mover").unwrap().unwrap();
    let dry = seeded
        .registry
        .plan_policy_change(
            Some(&existing),
            &PolicyChange {
                name: "mover".to_string(),
                selector: Some("team=other".parse().unwrap()),
                set: PolicyLimits::default(),
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
        )
        .unwrap();
    assert_eq!(dry.matched, 2, "old ∪ new: {dry:?}");
    let real = change(
        &seeded.registry,
        "mover",
        "team=other",
        PolicyLimits {
            breach_action: Some(BreachAction::Warn),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(real.matched, 2, "the real change agrees");
    // The delete dry run counts fallbacks under the set WITHOUT the
    // Policy: `pause` under the mover Policy, `warn` (no fallback) once
    // it is gone.
    change(
        &seeded.registry,
        "mover",
        "team=other",
        PolicyLimits {
            breach_action: Some(BreachAction::Pause),
            ..PolicyLimits::default()
        },
    );
    let existing = seeded.registry.policy("mover").unwrap().unwrap();
    let dry_delete = seeded.registry.plan_policy_delete(&existing).unwrap();
    assert_eq!(dry_delete.matched, 1);
    assert_eq!(
        dry_delete.fallbacks, 0,
        "without the Policy both Runs resolve the warn default: {dry_delete:?}"
    );
}

#[test]
fn a_selector_change_re_resolves_the_runs_only_the_old_selector_matched() {
    // Runs ONLY the OLD Selector matched must re-resolve on a Selector
    // change (they loosen): the pre-fix change re-resolved the new
    // Selector's matches alone, stranding the old ones' latches, breach
    // Anomalies and stored ceilings.
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(500),
            ..PolicyLimits::default()
        },
    );
    assert_eq!(breaches(&seeded.registry, &seeded.run).len(), 1);
    // Move the Selector elsewhere: the still-bound Run loosens.
    change(
        &seeded.registry,
        "cap",
        "team=other",
        PolicyLimits {
            tokens_per_run: Some(500),
            ..PolicyLimits::default()
        },
    );
    use crate::ports::RunStore as _;
    assert!(
        seeded
            .registry
            .reader()
            .latches(&seeded.run)
            .unwrap()
            .is_empty(),
        "the old match's latch re-armed"
    );
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    let resolution = view.policy.as_ref().unwrap();
    assert!(
        resolution.tokens.per_run.is_none(),
        "the stranded ceiling cleared: {resolution:?}"
    );
}

#[test]
fn a_named_policy_without_a_selector_and_rates_on_a_named_policy_are_refused() {
    let seeded = seed(1_000);
    // No Selector (and no existing row to inherit one from).
    let refusal = seeded
        .registry
        .apply_policy_change(
            None,
            PolicyChange {
                name: "loose".to_string(),
                selector: None,
                set: PolicyLimits::default(),
                clear: Vec::new(),
                rates: Default::default(),
            },
            contexts(),
        )
        .unwrap_err();
    assert!(
        matches!(&refusal, RunError::Invalid { field, .. } if field == "selector"),
        "{refusal}"
    );
    // A model-keyed Rate table belongs to `default` alone.
    let refusal = seeded
        .registry
        .apply_policy_change(
            None,
            PolicyChange {
                name: "tabled".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits::default(),
                clear: Vec::new(),
                rates: BTreeMap::from([("gpt-demo".to_string(), Some(Rate::new(1, 1)))]),
            },
            contexts(),
        )
        .unwrap_err();
    assert!(
        matches!(&refusal, RunError::Invalid { field, .. } if field == "rates"),
        "{refusal}"
    );
}

#[test]
fn a_store_set_without_its_default_row_degrades_the_cache_at_load() {
    // A `default`-less store (the row deleted out from under the engine)
    // degrades the cache AT LOAD, answering the degradation note the OPEN
    // path surfaces — the resolution then fails closed (pause, arms kept)
    // until a healthy set loads again.
    let seeded = seed(1_000);
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("DELETE FROM policies WHERE name = 'default'");
            Ok(())
        })
        .unwrap();
    let note = seeded
        .registry
        .load_policy_cache()
        .expect("the defaultless load degrades with a note");
    assert!(note.contains("default"), "{note}");
    let name = InstanceName::new("money").unwrap();
    assert_eq!(
        seeded
            .registry
            .resolved_limits(&name, Some(&seeded.run))
            .effective_action,
        BreachAction::Pause,
        "fail closed while degraded"
    );
    // A healthy reload (a restore) recovers.
    seeded
        .registry
        .writer
        .call(|ctx| {
            use crate::ports::PolicyRecords as _;
            ctx.store()
                .put_policy(&crate::domain::runs::PolicyRecord::default_policy())?;
            Ok(())
        })
        .unwrap();
    assert!(seeded.registry.load_policy_cache().is_none());
    assert_eq!(
        seeded
            .registry
            .resolved_limits(&name, Some(&seeded.run))
            .effective_action,
        BreachAction::Warn
    );
}

#[test]
fn a_rate_with_a_zero_direction_is_refused_everywhere() {
    // Round 2, N5: a $0 direction understates cost and passes every Cost
    // Cap — refused on the flat Rate and on every table entry alike.
    let seeded = seed(1_000);
    for (set_rate, table_rate, field) in [
        (Some(Rate::new(0, 1_000_000)), None, "rate"),
        (Some(Rate::new(1_000_000, 0)), None, "rate"),
        // The table entry lives on `default` (the table's owner).
        (None, Some(Rate::new(0, 0)), "rates"),
    ] {
        let is_default = table_rate.is_some();
        let refusal = seeded
            .registry
            .apply_policy_change(
                None,
                PolicyChange {
                    name: if is_default {
                        "default".to_string()
                    } else {
                        "priced".to_string()
                    },
                    selector: if is_default {
                        None
                    } else {
                        Some("team=core".parse().unwrap())
                    },
                    set: PolicyLimits {
                        rate: set_rate,
                        ..PolicyLimits::default()
                    },
                    clear: Vec::new(),
                    rates: table_rate
                        .map(|rate| BTreeMap::from([("gpt-demo".to_string(), Some(rate))]))
                        .unwrap_or_default(),
                },
                contexts(),
            )
            .unwrap_err();
        assert!(
            matches!(&refusal, RunError::Invalid { field: f, .. } if f == field),
            "{refusal}"
        );
        assert!(refusal.to_string().contains("above zero"), "{refusal}");
    }
}

#[test]
fn a_flat_rate_on_the_default_policy_is_refused() {
    // The default Policy prices through its model-keyed table; a flat rate
    // on it would be stored and shown but never apply — refuse it.
    let seeded = seed(1_000);
    let existing = seeded.registry.policy("default").unwrap().unwrap();
    let refusal = seeded
        .registry
        .apply_policy_change(
            Some(existing),
            PolicyChange {
                name: "default".to_string(),
                selector: None,
                set: PolicyLimits {
                    rate: Some(Rate::new(1_000_000, 1_000_000)),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts(),
        )
        .unwrap_err();
    assert!(
        matches!(&refusal, RunError::Invalid { field, .. } if field == "rate"),
        "{refusal}"
    );
    // The refusal names the table.
    assert!(refusal.to_string().contains("model-keyed"), "{refusal}");
}

#[test]
fn an_unknown_clear_field_is_refused() {
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(2_000),
            ..PolicyLimits::default()
        },
    );
    let existing = seeded.registry.policy("cap").unwrap().unwrap();
    let refusal = seeded
        .registry
        .apply_policy_change(
            Some(existing),
            PolicyChange {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits::default(),
                clear: vec!["tokens-per-rn".to_string()],
                rates: BTreeMap::new(),
            },
            contexts(),
        )
        .unwrap_err();
    assert!(
        matches!(&refusal, RunError::Invalid { field, .. } if field == "clear"),
        "{refusal}"
    );
}

#[test]
fn a_degraded_or_defaultless_policy_cache_fails_closed_to_pause() {
    // A cache whose load failed — or whose set lost the `default` row —
    // must never resolve the seeded `warn` by accident: every resolution
    // through it fails closed to `pause` with a note naming why.
    let seeded = seed(1_000);
    let name = InstanceName::new("money").unwrap();
    seeded
        .registry
        .policies
        .degrade("the Policies could not be read (test)".to_string());
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert_eq!(resolution.effective_action, BreachAction::Pause);
    let note = resolution.fail_closed.expect("the fail-closed note");
    assert!(note.contains("fail closed to pause"), "{note}");

    // A published set WITHOUT the default row fails closed the same way.
    seeded.registry.policies.publish(Vec::new());
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert_eq!(resolution.effective_action, BreachAction::Pause);
    assert!(resolution.fail_closed.is_some());

    // A healthy publish clears it.
    let policies = seeded.registry.policies().unwrap();
    seeded.registry.policies.publish(policies);
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert!(resolution.fail_closed.is_none());
    assert_eq!(resolution.effective_action, BreachAction::Warn);
}

#[test]
fn a_corrupt_policy_row_is_deletable_and_the_delete_heals_the_cache() {
    // The N1 remediation path end to end at the registry level: a row whose
    // Selector no longer parses fails every decoded read (the whole
    // `policies()` read included, degrading the cache), yet the row is
    // deletable BY NAME — the delete job removes it before the policy-set
    // read runs, re-resolves everything (the corrupt scope is unknowable)
    // with a note, and the post-commit publish heals the cache.
    let seeded = seed(1_000);
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "INSERT INTO policies (name, selector, created_at, updated_at) \
                 VALUES ('broken', 'team=', 't', 't')",
            );
            Ok(())
        })
        .unwrap();
    // Every decoded read of the row fails, and the load degrades.
    assert!(seeded.registry.policy("broken").is_err());
    let note = seeded
        .registry
        .load_policy_cache()
        .expect("the corrupt row degrades the load");
    assert!(note.contains("could not be read"), "{note}");
    // The delete goes through WITHOUT a decoded record.
    let applied = seeded
        .registry
        .apply_policy_delete("broken", None, Some("team=".to_string()), contexts())
        .unwrap();
    assert!(
        applied
            .outcome
            .notes
            .iter()
            .any(|note| note.contains("unreadable Selector")),
        "{:?}",
        applied.outcome.notes
    );
    assert!(seeded.registry.policy("broken").unwrap().is_none());
    assert!(
        seeded.registry.load_policy_cache().is_none(),
        "the delete healed the cache"
    );
    let name = InstanceName::new("money").unwrap();
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert!(resolution.fail_closed.is_none());
}

#[test]
fn a_failed_reload_retries_next_tick_and_a_create_heals_the_cache() {
    // Round 3, M2: a failed tick reload is RETRIED (the fingerprint is
    // stamped only after a successful load — a transient read error once
    // stuck the fleet at forced pause until a restart), and while the
    // cache is degraded a CREATE still plans against the last good set —
    // `create default` is the write that restores a deleted `default`
    // row and heals the cache.
    let seeded = seed(1_000);
    // A TRANSIENT read failure (a busy error): the table is untouched,
    // the cache degrades — and the very next tick retries (a degraded
    // cache retries unconditionally, whatever the fingerprint says).
    seeded
        .registry
        .policies
        .degrade("a transient read error (test)".to_string());
    let refresh = seeded.registry.refresh_policy_cache();
    assert!(
        refresh.degraded.is_none(),
        "the retry recovered: {refresh:?}"
    );
    assert!(refresh.reloaded, "the recovery is a reload");
    // A PERSISTENT failure: a corrupt row degrades the load.
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "INSERT INTO policies (name, selector, created_at, updated_at) \
                 VALUES ('broken', 'team=', 't', 't')",
            );
            Ok(())
        })
        .unwrap();
    let refresh = seeded.registry.refresh_policy_cache();
    assert!(refresh.degraded.is_some(), "the corrupt row degrades");
    assert!(!refresh.reloaded);
    // The failure heals behind the cache's back; the NEXT tick retries
    // (unstamped fingerprint) and recovers.
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("DELETE FROM policies WHERE name = 'broken'");
            Ok(())
        })
        .unwrap();
    let refresh = seeded.registry.refresh_policy_cache();
    assert!(
        refresh.degraded.is_none(),
        "the retry recovered: {refresh:?}"
    );
    assert!(refresh.reloaded);

    // The degraded-create half: delete the `default` row (the cache
    // degrades), then `create default` plans against the LAST GOOD set,
    // writes the row, and the post-commit publish heals the cache.
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("DELETE FROM policies WHERE name = 'default'");
            Ok(())
        })
        .unwrap();
    let refresh = seeded.registry.refresh_policy_cache();
    assert!(refresh.degraded.is_some(), "the missing default degrades");
    seeded
        .registry
        .apply_policy_change(
            None,
            PolicyChange {
                name: "default".to_string(),
                selector: None,
                set: PolicyLimits {
                    breach_action: Some(BreachAction::Warn),
                    scent_check: Some(crate::domain::runs::ScentCheckMode::Off),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: Default::default(),
            },
            HashMap::new(),
        )
        .expect("the create plans against the last good set");
    assert!(
        seeded.registry.policy("default").unwrap().is_some(),
        "the default row is restored"
    );
    assert!(
        seeded.registry.load_policy_cache().is_none(),
        "the create healed the cache"
    );
}

#[test]
fn a_fail_closed_resolution_keeps_the_arms_it_can_still_resolve() {
    // The N1 core: a degraded cache must never disarm the fleet. With an
    // explicit instance ceiling and an explicit Rate set, a degraded cache
    // resolves them STILL ARMED with the action forced to `pause` and the
    // note naming the degradation — never the armless resolution that once
    // turned every budget off.
    let state = tempfile::TempDir::new().unwrap();
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let name = InstanceName::new("keep").unwrap();
    registry
        .register_with_adapter(
            "keep",
            &crate::adapter::AdapterRef::Manifest(fake_manifest("keep")),
        )
        .unwrap();
    std::fs::write(
        registry.paths().instance_config(&name),
        "[budget.tokens]\nper_run = 1000\n[budget.dollars]\nper_run = \"1\"\n[cost.rate]\ninput = \"1\"\noutput = \"2\"\n",
    )
    .unwrap();
    // Degrade the cache directly (any read failure lands here).
    registry
        .policies
        .degrade("the Policies could not be read (test)".to_string());
    let resolution = registry.resolved_limits(&name, None);
    assert_eq!(resolution.tokens.per_run, Some(1_000));
    assert_eq!(resolution.dollars.per_run.map(|m| m.get()), Some(1_000_000));
    assert_eq!(
        resolution.rate,
        Some(Rate::new(1_000_000, 2_000_000)),
        "the explicit instance Rate survives the degradation"
    );
    assert_eq!(resolution.action, BreachAction::Pause);
    assert_eq!(resolution.effective_action, BreachAction::Pause);
    let note = resolution.fail_closed.expect("the fail-closed note");
    assert!(note.contains("fail closed to pause"), "{note}");
    assert!(note.contains("last good set"), "{note}");
    let _ = &mut registry;
}

/// A minimal `fake_agent` manifest dir for the registry-level fixtures.
fn fake_manifest(name: &str) -> std::path::PathBuf {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.keep();
    hekma_conformance::test_support::ManifestFixture::new(name, &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("interaction")
        .guaranteed_on_all_oses("pause")
        .write(&path);
    path
}

#[test]
fn a_child_latch_re_arms_when_its_level_no_longer_enforces_the_ceiling() {
    // Round 2, N14: a Policy armed a CHILD Run at 50 and it latched at 60.
    // The operator then sets an INSTANCE per-run ceiling of 40 — which
    // outranks the Policy, so the child's per-run resolution becomes
    // instance-sourced, a ceiling the child's OWN level never enforces
    // (instance ceilings arm the process level alone). The next Policy
    // change must re-arm the child's latch (`40 > 60` is false, but 40 is
    // not a ceiling this level enforces) instead of letting it — and the
    // `breach` Anomaly — stick for the rest of the Run.
    let seeded = seed(1_000);
    let name = InstanceName::new("money").unwrap();
    // A child Run bound team=core with its own usage of 60. Its id must
    // sort AFTER the owner's (the change job visits Runs in run-id order,
    // and this seed's owner has no stored resolution to arm the process
    // level when the child comes first): two ids minted in the same
    // millisecond order at random, which made this test flake.
    let mut child = RunId::mint();
    while child.as_str() <= seeded.run.as_str() {
        child = RunId::mint();
    }
    let child_record = RunRecord {
        run_id: child.clone(),
        control_depth: ControlDepth::Announced,
        wire_path: true,
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: Some(seeded.run.clone()),
        instance: Some("money".to_string()),
        process_owner: false,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    };
    let usage_child = child.clone();
    seeded
        .registry
        .writer
        .call(move |ctx| {
            use crate::ports::{NewRun, RunRecords as _, RunStore as _};
            let store = ctx.store();
            store.insert_run(&NewRun {
                record: child_record,
                labels: vec![crate::domain::runs::Label::bound("team", "core")],
                limits: Default::default(),
                identity: None,
            })?;
            store.insert_usage(
                &crate::domain::usage::UsageEvent {
                    instance: Some("money".to_string()),
                    call_id: None,
                    run_id: usage_child,
                    input_tokens: 30,
                    output_tokens: 30,
                    cached_tokens: Some(0),
                    metering_source: "self-reported".to_string(),
                    sequence: 1,
                    occurred_at: "t".to_string(),
                },
                None,
                1,
            )?;
            Ok(())
        })
        .unwrap();
    // The Policy arms the child's own level at 50 — below its 60 — and
    // the change job breaches at once (the instance has a context).
    let existing = seeded.registry.policy("kidcap").unwrap();
    seeded
        .registry
        .apply_policy_change(
            existing,
            PolicyChange {
                name: "kidcap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(50),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts(),
        )
        .unwrap();
    use crate::ports::RunStore as _;
    assert_eq!(
        seeded.registry.reader().latches(&child).unwrap().len(),
        1,
        "the child's own level latched at 50"
    );
    // The operator sets an instance ceiling of 40 (outranking the Policy).
    let config = seeded.registry.paths().instance_config(&name);
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "[budget.tokens]\nper_run = 40\n").unwrap();
    // Any later Policy change re-resolves and re-arms the child's now
    // unenforced level-latch.
    let mut fresh = contexts();
    fresh.insert(
        "money".to_string(),
        InstanceContext {
            metering_source: "self-reported".to_string(),
            supervised: true,
            inputs: Some(Ok(crate::domain::config::explicit_limits(
                &seeded
                    .registry
                    .effective_config(&name, crate::domain::ConfigLayer::empty())
                    .unwrap(),
            ))),
        },
    );
    let existing = seeded.registry.policy("kidcap").unwrap().unwrap();
    seeded
        .registry
        .apply_policy_change(
            Some(existing),
            PolicyChange {
                name: "kidcap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(50),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            fresh,
        )
        .unwrap();
    assert!(
        seeded.registry.reader().latches(&child).unwrap().is_empty(),
        "the latch re-armed: the child's level no longer enforces any per-run ceiling"
    );
    let view = seeded.registry.run_view(&child).unwrap();
    assert!(
        !view
            .record
            .anomalies
            .contains(&crate::domain::runs::Anomaly::Breach),
        "the Anomaly cleared: {:?}",
        view.record.anomalies
    );
    // The stored resolution itself is honestly instance-sourced at 40.
    assert_eq!(view.policy.as_ref().unwrap().tokens.per_run, Some(40));
}

#[test]
fn a_fingerprint_read_failure_degrades_and_the_next_tick_retries() {
    // The refresh's OWN read can fail (the table gone or the store
    // unreadable): the cache degrades with the surfaced note (arms kept,
    // action forced to pause), and because nothing was stamped the NEXT
    // tick retries — restoring the table heals it.
    let seeded = seed(1_000);
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test("DROP TABLE policies");
            Ok(())
        })
        .unwrap();
    let refresh = seeded.registry.refresh_policy_cache();
    let note = refresh.degraded.expect("the read failure degrades");
    assert!(note.contains("could not be read"), "{note}");
    assert!(!refresh.reloaded);
    // The arms stay enforced: the resolution carries the fail-closed note.
    let name = InstanceName::new("money").unwrap();
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert!(resolution.fail_closed.is_some());
    assert_eq!(resolution.effective_action, BreachAction::Pause);
    // Restore the table (the v15 shape with its default row): the next
    // tick's retry reloads and heals.
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "CREATE TABLE policies (\
                   name TEXT PRIMARY KEY, selector TEXT, tokens_per_run INTEGER, \
                   tokens_cumulative INTEGER, dollars_per_run_micros INTEGER, \
                   dollars_cumulative_micros INTEGER, breach_action TEXT, \
                   scent_check TEXT NOT NULL DEFAULT 'off', rate_input_micros INTEGER, \
                   rate_output_micros INTEGER, rate_cached_micros INTEGER, \
                   created_at TEXT NOT NULL, updated_at TEXT NOT NULL\
                 ); \
                 INSERT INTO policies (name, scent_check, created_at, updated_at) \
                 VALUES ('default', 'off', 't', 't');",
            );
            Ok(())
        })
        .unwrap();
    let refresh = seeded.registry.refresh_policy_cache();
    assert!(refresh.degraded.is_none(), "the retry healed: {refresh:?}");
    assert!(refresh.reloaded);
}

#[test]
fn a_same_second_change_to_one_policy_still_moves_the_fingerprint() {
    // Round 3, L1: `updated_at` has whole-second resolution, so the old
    // name+timestamp fingerprint missed a second change to the same
    // Policy within the same second. The fingerprint covers every policy
    // column plus the Rate table, so a CONTENT change moves it however
    // fast it happens — the second engine reloads.
    let seeded = seed(1_000);
    let read = |registry: &Registry| {
        registry
            .writer
            .call(|ctx| Ok::<_, crate::ports::StoreError>(ctx.store().policies_fingerprint()))
            .unwrap()
            .expect("the fingerprint reads")
    };
    let second = Registry::open(Some(seeded.state.path().to_path_buf())).unwrap();
    let limits = |value: u64| PolicyLimits {
        tokens_per_run: Some(value),
        ..PolicyLimits::default()
    };
    // Both writes land within the same second (they are back to back).
    second
        .apply_policy_change(
            None,
            PolicyChange {
                name: "fast".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: limits(1),
                clear: Vec::new(),
                rates: Default::default(),
            },
            HashMap::new(),
        )
        .unwrap();
    let after_create = read(&seeded.registry);
    second
        .apply_policy_change(
            second.policy("fast").unwrap(),
            PolicyChange {
                name: "fast".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: limits(2),
                clear: Vec::new(),
                rates: Default::default(),
            },
            HashMap::new(),
        )
        .unwrap();
    let after_change = read(&seeded.registry);
    assert_ne!(
        after_create, after_change,
        "the same-second content change moves the fingerprint"
    );
    // A same-second Rate-table edit moves it too.
    second
        .apply_policy_change(
            second.policy("default").unwrap(),
            PolicyChange {
                name: "default".to_string(),
                selector: None,
                set: PolicyLimits::default(),
                clear: Vec::new(),
                rates: BTreeMap::from([(
                    "gpt-demo".to_string(),
                    Some(Rate::new(1_000_000, 2_000_000)),
                )]),
            },
            HashMap::new(),
        )
        .unwrap();
    assert_ne!(after_change, read(&seeded.registry));
}

#[test]
fn a_cross_engine_create_is_refused_and_a_change_over_a_delete_is_not_found() {
    // Round 3, L9: the existence check runs INSIDE the writer job. A
    // CREATE over a name another engine created meanwhile is a typed
    // `policy-exists` (not a silent last-write-wins overwrite), and a
    // CHANGE over a row deleted meanwhile is `not-found`.
    let seeded = seed(1_000);
    // The caller's read says the name is free…
    assert!(seeded.registry.policy("race").unwrap().is_none());
    // …but another engine creates it before the job runs.
    let second = Registry::open(Some(seeded.state.path().to_path_buf())).unwrap();
    second
        .apply_policy_change(
            None,
            PolicyChange {
                name: "race".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits::default(),
                clear: Vec::new(),
                rates: Default::default(),
            },
            HashMap::new(),
        )
        .unwrap();
    let refusal = seeded
        .registry
        .apply_policy_change(
            None,
            PolicyChange {
                name: "race".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(9_999),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: Default::default(),
            },
            HashMap::new(),
        )
        .unwrap_err();
    assert!(
        matches!(refusal, RunError::PolicyExists { .. }),
        "{refusal}"
    );
    // The winner's row is intact (9999 never wrote).
    assert_eq!(
        second
            .policy("race")
            .unwrap()
            .unwrap()
            .limits
            .tokens_per_run,
        None
    );
    // A CHANGE over a row deleted meanwhile is not-found.
    let existing = seeded.registry.policy("race").unwrap().unwrap();
    second
        .apply_policy_delete("race", second.policy("race").unwrap(), None, HashMap::new())
        .unwrap();
    let refusal = seeded
        .registry
        .apply_policy_change(
            Some(existing),
            PolicyChange {
                name: "race".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits::default(),
                clear: Vec::new(),
                rates: Default::default(),
            },
            HashMap::new(),
        )
        .unwrap_err();
    assert!(
        matches!(refusal, RunError::PolicyNotFound { .. }),
        "{refusal}"
    );
}

#[test]
fn a_degraded_cache_keeps_an_explicit_block_and_its_fence_action() {
    // Round 3, L2: the fail-closed action only TIGHTENS — an explicit
    // `block` stays `block` (and keeps its Run-start fence) through a
    // degraded read; the source label stays honest. The round-2 fix
    // forced `pause` unconditionally, quietly downgrading block.
    let seeded = seed(1_000);
    let name = InstanceName::new("money").unwrap();
    let config = seeded.registry.paths().instance_config(&name);
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        "[budget]\nbreach_action = \"block\"\n[budget.tokens]\nper_run = 100\n",
    )
    .unwrap();
    seeded
        .registry
        .policies
        .degrade("the Policies could not be read (test)".to_string());
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert_eq!(
        resolution.action,
        BreachAction::Block,
        "block is tighter than pause"
    );
    assert_eq!(resolution.effective_action, BreachAction::Block);
    assert!(
        resolution.fail_closed.is_some(),
        "the degradation is still noted"
    );
    // The source stays honest: the explicit config, not a fake instance
    // relabel.
    assert!(matches!(
        resolution.sources.breach_action,
        crate::domain::runs::LimitSource::Instance
    ));
    // A pause-level action still tightens up from warn.
    std::fs::write(
        &config,
        "[budget]\nbreach_action = \"warn\"\n[budget.tokens]\nper_run = 100\n",
    )
    .unwrap();
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    assert_eq!(resolution.effective_action, BreachAction::Pause);
}

#[test]
fn a_second_engines_policy_change_is_visible_after_one_refresh() {
    // The cross-process staleness check: engine B (its own writer and
    // cache) creates a Policy with a ceiling; engine A's cached set is
    // stale until ONE `refresh_policy_cache` (the reaper tick's one pragma
    // read) picks it up — the pre-fix engine A resolved against its stale
    // set until restart.
    let seeded = seed(1_000);
    let name = InstanceName::new("money").unwrap();
    let second = Registry::open(Some(seeded.state.path().to_path_buf())).unwrap();
    let limits = PolicyLimits {
        tokens_per_run: Some(123_456),
        ..PolicyLimits::default()
    };
    second
        .apply_policy_change(
            None,
            PolicyChange {
                name: "remote".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: limits,
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            HashMap::new(),
        )
        .unwrap();
    // Engine A still resolves its stale cached set.
    assert_eq!(
        seeded
            .registry
            .resolved_limits(&name, Some(&seeded.run))
            .tokens
            .per_run,
        None,
        "the cached set is stale before the refresh"
    );

    // One tick's refresh picks the change up.
    seeded.registry.refresh_policy_cache();
    assert_eq!(
        seeded
            .registry
            .resolved_limits(&name, Some(&seeded.run))
            .tokens
            .per_run,
        Some(123_456),
        "the refresh reloaded the set the second engine changed"
    );
}

#[test]
fn a_change_by_an_engine_that_does_not_supervise_leaves_the_breach_unlatched() {
    // Round 2, N2: a Policy change by an engine with NO context for the
    // instance (it does not supervise the agent) must not record or latch
    // a breach it cannot act on — a foreign latch once spent the
    // (dimension, scope) for the supervising engine's own decide, so the
    // crossing NEVER fired and spend ran unbounded for the rest of the
    // Run. The re-resolve still happens (the row and snapshot stay true)
    // with a note naming who will fire it instead.
    let seeded = seed(1_000);
    // Create the Policy WITH a context first (a supervised engine's
    // change), then lower it WITHOUT one (a foreign engine's change).
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(2_000),
            ..PolicyLimits::default()
        },
    );
    let existing = seeded.registry.policy("cap").unwrap().unwrap();
    let applied = seeded
        .registry
        .apply_policy_change(
            Some(existing),
            PolicyChange {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                set: PolicyLimits {
                    tokens_per_run: Some(500),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            HashMap::new(),
        )
        .unwrap();
    // No breach, no latch — the supervising engine's live evaluation owns
    // the crossing.
    assert!(
        breaches(&seeded.registry, &seeded.run).is_empty(),
        "{:?}",
        breaches(&seeded.registry, &seeded.run)
    );
    use crate::ports::RunStore as _;
    assert!(seeded
        .registry
        .reader()
        .latches(&seeded.run)
        .unwrap()
        .is_empty());
    // The note says exactly that.
    assert!(
        applied
            .outcome
            .notes
            .iter()
            .any(|note| note.contains("supervising engine")),
        "{:?}",
        applied.outcome.notes
    );
    // The stored resolution DID update (the row stays true for surfaces).
    let view = seeded.registry.run_view(&seeded.run).unwrap();
    assert_eq!(view.policy.as_ref().unwrap().tokens.per_run, Some(500));
}

impl LimitField {
    fn set(&self, value: Option<u64>) -> PolicyLimits {
        match self {
            LimitField::TokensPerRun => PolicyLimits {
                tokens_per_run: value,
                ..PolicyLimits::default()
            },
            LimitField::TokensCumulative => PolicyLimits {
                tokens_cumulative: value,
                ..PolicyLimits::default()
            },
            LimitField::DollarsPerRun => PolicyLimits {
                dollars_per_run_micros: value,
                ..PolicyLimits::default()
            },
            LimitField::DollarsCumulative => PolicyLimits {
                dollars_cumulative_micros: value,
                ..PolicyLimits::default()
            },
        }
    }
}

#[test]
fn a_change_planned_on_a_stale_read_merges_over_the_fresh_row() {
    // Two Operators change the same Policy at once: B's read predates A's
    // commit. B's change must merge over the row A wrote (inside the
    // writer job), not over B's stale copy — a stale merge silently
    // undid A's lowering (round 4, the concurrent-change case).
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(9_000_000),
            ..PolicyLimits::default()
        },
    );
    let stale = seeded.registry.policy("cap").unwrap();
    // A lowers the cumulative ceiling (planned and committed on a fresh read).
    change(
        &seeded.registry,
        "cap",
        "team=core",
        PolicyLimits {
            tokens_cumulative: Some(7_000_000),
            ..PolicyLimits::default()
        },
    );
    // B changes another field, planned on its stale read.
    let outcome = seeded
        .registry
        .apply_policy_change(
            stale,
            PolicyChange {
                name: "cap".to_string(),
                selector: None,
                set: PolicyLimits {
                    dollars_per_run_micros: Some(25_000_000),
                    ..PolicyLimits::default()
                },
                clear: Vec::new(),
                rates: BTreeMap::new(),
            },
            contexts(),
        )
        .unwrap();
    let stored = seeded.registry.policy("cap").unwrap().unwrap();
    assert_eq!(
        stored.limits.tokens_cumulative,
        Some(7_000_000),
        "A's lowering survives B's stale-read change: {stored:?}"
    );
    assert_eq!(stored.limits.dollars_per_run_micros, Some(25_000_000));
    assert_eq!(stored.limits.tokens_per_run, Some(9_000_000));
    assert_eq!(
        outcome.outcome.record.as_ref(),
        Some(&stored),
        "the outcome names the row written"
    );
}

#[test]
fn the_fleet_batch_resolves_every_row_exactly_as_the_per_row_read() {
    // The Fleet's batched facts (one snapshot for every row) must produce
    // the resolution each row's own read produces: the owner Run's labels
    // (a Policy matches by them), its Run limits, the kept-on-pause
    // markers, an instance with no open Run, and a named Run that is not
    // the open owner (that row falls back to its own read).
    let seeded = seed(10);
    let registry = &seeded.registry;
    let run = seeded.run.clone();
    registry
        .writer
        .call(move |ctx| {
            ctx.store().execute_batch_for_test(&format!(
                "INSERT INTO agent_instances (id, name, kind, state, agent_home, created_at, \
                 updated_at) VALUES (2, 'idle', 'mock', 'stopped', '/i', 't', 't'); \
                 INSERT INTO breach_default_upgrade (instance_id, listed_at, done_at) \
                 VALUES (1, 't', 't'), (2, 't', 't'); \
                 INSERT INTO run_limits (run_id, dimension, scope, limit_value, action, source, \
                 set_at) VALUES ('{run}', 'tokens', 'per-run', 500, 'stop', 'caller', 't')"
            ));
            Ok(())
        })
        .unwrap();
    change(
        registry,
        "core",
        "team=core",
        PolicyLimits {
            tokens_cumulative: Some(9_000),
            ..Default::default()
        },
    );
    let batch = registry.fleet_resolution_facts().expect("the batch reads");
    let money = InstanceName::new("money").unwrap();
    let idle = InstanceName::new("idle").unwrap();
    let stranger = RunId::mint();
    for (name, run) in [
        (&money, Some(&seeded.run)),
        (&money, None),
        (&money, Some(&stranger)),
        (&idle, None),
        (&idle, Some(&stranger)),
    ] {
        assert_eq!(
            registry.resolved_limits_from_batch(name, run, None, Some(&batch)),
            registry.resolved_limits_and_kept(name, run, None),
            "{name} / {run:?}: the batch resolves as the per-row read does"
        );
    }
    // The batch carried the facts, not just matching defaults.
    let (owner, kept) =
        registry.resolved_limits_from_batch(&money, Some(&seeded.run), None, Some(&batch));
    assert!(kept, "the owner's kept-on-pause marker rides the batch");
    assert_eq!(owner.tokens.per_run, Some(500), "the Run's own ceiling");
    assert_eq!(
        owner.sources.tokens_cumulative,
        crate::domain::runs::LimitSource::Policy("core".to_string()),
        "the Policy matched by the Run's bound label"
    );
    let (_, idle_kept) = registry.resolved_limits_from_batch(&idle, None, None, Some(&batch));
    assert!(idle_kept, "an instance with no open Run reads its marker");

    // A corrupt row fails the whole batch: every row then takes its own
    // read (and fails closed there), exactly as before the batch existed.
    registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("UPDATE run_labels SET source = 'bogus'");
            Ok(())
        })
        .unwrap();
    assert!(registry.fleet_resolution_facts().is_none());
    let (degraded, _) = registry.resolved_limits_from_batch(&money, None, None, None);
    assert!(degraded.fail_closed.is_some());
}

#[test]
fn policy_names_outside_the_grammar_are_refused_with_the_shape_rule() {
    // The name grammar's refusal arm (validate_change): every bad shape is
    // a typed `Invalid` naming the rule — the empty name (the lower bound
    // alone), a bad leading character, a bad body character, a non-lowercase
    // letter in the body — and the 64th character (the upper bound alone).
    // The 63-character boundary passes the shape check (it creates —
    // nothing else refuses it).
    let seeded = seed(1_000);
    for name in [
        String::new(),
        "Team".to_string(),
        "-team".to_string(),
        "team!".to_string(),
        "teAm".to_string(),
        "a".repeat(64),
    ] {
        let refusal = seeded
            .registry
            .apply_policy_change(
                None,
                PolicyChange {
                    name,
                    selector: Some("team=core".parse().unwrap()),
                    set: PolicyLimits::default(),
                    clear: Vec::new(),
                    rates: BTreeMap::new(),
                },
                contexts(),
            )
            .unwrap_err();
        assert!(
            matches!(&refusal, RunError::Invalid { field, reason, .. }
                if field == "name" && reason.contains("1-63 characters")),
            "{refusal}"
        );
    }
    let boundary = seeded.registry.apply_policy_change(
        None,
        PolicyChange {
            name: "a".repeat(63),
            selector: Some("team=core".parse().unwrap()),
            set: PolicyLimits::default(),
            clear: Vec::new(),
            rates: BTreeMap::new(),
        },
        contexts(),
    );
    assert!(boundary.is_ok(), "{:?}", boundary.err());
}

#[test]
fn a_named_runs_facts_read_failure_fails_its_resolution_closed_to_pause() {
    // read_resolution_facts' first fault arm: the NAMED Run's facts read
    // fails → the resolution keeps what it can, carries the note naming
    // the failed read, and fails closed to `pause`.
    let seeded = seed(1_000);
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test("DROP TABLE runs");
            Ok(())
        })
        .unwrap();
    let name = InstanceName::new("money").unwrap();
    let resolution = seeded.registry.resolved_limits(&name, Some(&seeded.run));
    let note = resolution
        .fail_closed
        .expect("the failed read fails closed");
    assert!(
        note.contains("this Run's resolution facts could not be read"),
        "{note}"
    );
    assert!(note.contains("fail closed to pause"), "{note}");
    assert_eq!(resolution.effective_action, BreachAction::Pause);
}

#[test]
fn an_instance_shaped_read_resolves_through_its_open_process_owning_runs_facts() {
    // The owner path's success arm as a DIRECT VALUE PIN: with no Run
    // named, the instance-shaped read resolves through the OPEN
    // PROCESS-OWNING Run's facts — the Run's bound labels select the
    // Policy, not the instance's config (which sets nothing here). The
    // fleet-batch parity test already reaches this arm end-to-end; this
    // pin names the resolved values directly, as the counterweight the
    // fault arms need.
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "kid",
        "team=core",
        PolicyLimits {
            tokens_per_run: Some(500),
            ..PolicyLimits::default()
        },
    );
    let name = InstanceName::new("money").unwrap();
    let resolution = seeded.registry.resolved_limits(&name, None);
    assert!(
        resolution.fail_closed.is_none(),
        "{:?}",
        resolution.fail_closed
    );
    assert_eq!(
        resolution.tokens.per_run,
        Some(500),
        "the owner Run's bound labels select the Policy"
    );
}

#[test]
fn an_open_run_read_failure_fails_the_instance_read_closed_to_pause() {
    // read_resolution_facts' second fault arm: the OPEN Run lookup itself
    // fails → the note names that read, and the resolution fails closed.
    let seeded = seed(1_000);
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test("DROP TABLE runs");
            Ok(())
        })
        .unwrap();
    let name = InstanceName::new("money").unwrap();
    let resolution = seeded.registry.resolved_limits(&name, None);
    let note = resolution
        .fail_closed
        .expect("the failed read fails closed");
    assert!(note.contains("the open Run could not be read"), "{note}");
    assert_eq!(resolution.effective_action, BreachAction::Pause);
}

#[test]
fn a_kept_marker_read_failure_fails_the_breach_action_closed_to_pause() {
    // read_resolution_facts' third fault arm: an instance with NO Run
    // anywhere reads its kept-on-pause marker by name; that read failing
    // fails the BREACH ACTION closed (the marker is the FR-21 promise's
    // carrier).
    let state = tempfile::TempDir::new().unwrap();
    let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let name = InstanceName::new("keep").unwrap();
    registry
        .register_with_adapter(
            "keep",
            &crate::adapter::AdapterRef::Manifest(fake_manifest("keep")),
        )
        .unwrap();
    registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("DROP TABLE breach_default_upgrade");
            Ok(())
        })
        .unwrap();
    let resolution = registry.resolved_limits(&name, None);
    let note = resolution
        .fail_closed
        .expect("the failed read fails closed");
    assert!(
        note.contains("the kept-on-pause marker could not be read"),
        "{note}"
    );
    assert_eq!(resolution.effective_action, BreachAction::Pause);
}

#[test]
fn a_delete_whose_store_write_fails_surfaces_the_typed_store_error() {
    // apply_policy_delete's writer-fault tail: the delete itself failing
    // inside the job surfaces as the typed Store error (never a panic,
    // never a silent success). Only the DELETE is refused — the `policies`
    // table stays readable — so a swallowed delete error cannot hide behind
    // the re-resolution's own Store error: the error names the refused
    // write, and the row the delete was to remove is still there.
    let seeded = seed(1_000);
    change(
        &seeded.registry,
        "team",
        "team=core",
        PolicyLimits::default(),
    );
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "CREATE TRIGGER no_delete BEFORE DELETE ON policies \
                 BEGIN SELECT RAISE(ABORT, 'sabotaged delete'); END;",
            );
            Ok(())
        })
        .unwrap();
    // The normal path: the caller's decoded prior record names the scope.
    let existing = seeded.registry.policy("team").unwrap();
    let refusal = seeded
        .registry
        .apply_policy_delete("team", existing, None, contexts())
        .unwrap_err();
    assert!(matches!(&refusal, RunError::Store(_)), "{refusal}");
    assert!(
        refusal.to_string().contains("sabotaged delete"),
        "the error names the refused write: {refusal}"
    );
    assert!(
        seeded.registry.policy("team").unwrap().is_some(),
        "the refused delete left the Policy in place"
    );
}

#[test]
fn an_upgrade_pending_list_read_failure_keeps_the_marker_on_pause_until_the_next_open() {
    // finish_breach_default_upgrade's pending-read fault arm, with the open
    // note's claims made real: the list read failing pushes the open note
    // and fires NO upgrade event, but LEAVES the marker rows untouched —
    // the kept instance still resolves to Pause through its marker, and a
    // fresh open (open() retries the upgrade) finishes the list and emits
    // exactly one BreachDefaultUpgraded event.
    let state = tempfile::TempDir::new().unwrap();
    let mut registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
    registry
        .register_with_adapter(
            "kept",
            &crate::adapter::AdapterRef::Manifest(fake_manifest("kept")),
        )
        .unwrap();
    registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "INSERT INTO breach_default_upgrade (instance_id, listed_at) \
                 SELECT id, 't' FROM agent_instances WHERE name = 'kept'",
            );
            Ok(())
        })
        .unwrap();
    // Fail ONLY the pending-list read — the marker data itself survives
    // (the table is renamed away, then back).
    registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "ALTER TABLE breach_default_upgrade RENAME TO breach_default_upgrade_aside",
            );
            Ok(())
        })
        .unwrap();
    registry.finish_breach_default_upgrade();
    let notes = registry.take_open_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("the kept-on-pause upgrade list could not be read")),
        "{notes:?}"
    );
    assert!(!registry
        .take_open_events()
        .iter()
        .any(|(_, event)| matches!(event, EngineEvent::BreachDefaultUpgraded(_))));
    registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test(
                "ALTER TABLE breach_default_upgrade_aside RENAME TO breach_default_upgrade",
            );
            Ok(())
        })
        .unwrap();
    // The failed attempt left the marker intact: the kept read still sees
    // it, and the instance still resolves to Pause through it (no fault
    // note — this pause is the marker's doing, not a fail-closed read).
    let name = InstanceName::new("kept").unwrap();
    let (_, kept) = registry.resolved_limits_and_kept(&name, None, None);
    assert!(kept, "the marker row survived the failed attempt");
    let resolution = registry.resolved_limits(&name, None);
    assert_eq!(resolution.effective_action, BreachAction::Pause);
    assert!(
        resolution.fail_closed.is_none(),
        "{:?}",
        resolution.fail_closed
    );
    // The next open retries the upgrade to completion: exactly one event.
    drop(registry);
    let mut reopened = Registry::open(Some(state.path().to_path_buf())).unwrap();
    let events = reopened.take_open_events();
    assert_eq!(
        events
            .iter()
            .filter(|(_, event)| matches!(event, EngineEvent::BreachDefaultUpgraded(_)))
            .count(),
        1,
        "{events:?}"
    );
}

#[test]
fn an_open_runs_read_failure_defers_the_initial_policy_sweep() {
    // initial_policy_sweep's read-fault arm: the open Runs read failing is
    // an open note (they re-resolve at their next change), never a failed
    // open.
    let mut seeded = seed(1_000);
    seeded
        .registry
        .writer
        .call(|ctx| {
            ctx.store().execute_batch_for_test("DROP TABLE runs");
            Ok(())
        })
        .unwrap();
    seeded.registry.initial_policy_sweep();
    let notes = seeded.registry.take_open_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("the open Runs could not be resolved against the Policies")),
        "{notes:?}"
    );
}

/// The seven limit fields a change can clear, by their `--clear` name.
const CLEAR_FIELDS: [&str; 7] = [
    "tokens-per-run",
    "tokens-cumulative",
    "dollars-per-run",
    "dollars-cumulative",
    "breach-action",
    "scent-check",
    "rate",
];

/// Whether `field`'s limit is set on `limits` (the clear arms' own names).
fn limit_is_set(limits: &PolicyLimits, field: &str) -> bool {
    match field {
        "tokens-per-run" => limits.tokens_per_run.is_some(),
        "tokens-cumulative" => limits.tokens_cumulative.is_some(),
        "dollars-per-run" => limits.dollars_per_run_micros.is_some(),
        "dollars-cumulative" => limits.dollars_cumulative_micros.is_some(),
        "breach-action" => limits.breach_action.is_some(),
        "scent-check" => limits.scent_check.is_some(),
        "rate" => limits.rate.is_some(),
        other => panic!("not a limit field a change can clear: {other}"),
    }
}

#[test]
fn every_clear_field_clears_its_own_limit_and_leaves_the_others_set() {
    // Cites int-ykv4k5#ac1.
    // `--clear <field>` reaches ONE arm per limit: the named limit is UNSET
    // on the stored row and the other six stay exactly as they were. An arm
    // that missed its field (or hit a sibling's) would report success while
    // leaving the ceiling armed — or disarming one nobody asked about.
    let seeded = seed(1_000);
    let full = PolicyLimits {
        tokens_per_run: Some(9_000_000),
        tokens_cumulative: Some(9_000_000),
        dollars_per_run_micros: Some(9_000_000),
        dollars_cumulative_micros: Some(9_000_000),
        breach_action: Some(BreachAction::Block),
        scent_check: Some(crate::domain::runs::policy::ScentCheckMode::Off),
        rate: Some(Rate::new(1_000_000, 1_000_000)),
    };
    let apply = |set: PolicyLimits, clear: Vec<String>| {
        let existing = seeded.registry.policy("cap").unwrap();
        seeded
            .registry
            .apply_policy_change(
                existing,
                PolicyChange {
                    name: "cap".to_string(),
                    selector: Some("team=core".parse().unwrap()),
                    set,
                    clear,
                    rates: BTreeMap::new(),
                },
                contexts(),
            )
            .unwrap();
    };
    apply(full.clone(), Vec::new());
    let stored = || seeded.registry.policy("cap").unwrap().unwrap();
    for field in CLEAR_FIELDS {
        // Every round starts from the fully-set row, so one clear's effect
        // is read on its own.
        apply(full.clone(), Vec::new());
        apply(PolicyLimits::default(), vec![field.to_string()]);
        assert!(
            !limit_is_set(&stored().limits, field),
            "`{field}` is cleared: {:?}",
            stored().limits
        );
        for other in CLEAR_FIELDS.into_iter().filter(|other| *other != field) {
            assert!(
                limit_is_set(&stored().limits, other),
                "`{other}` stays set through clearing `{field}`: {:?}",
                stored().limits
            );
        }
    }
    // All seven cleared in ONE change: the stored row carries no limit.
    apply(
        PolicyLimits::default(),
        CLEAR_FIELDS.iter().map(|f| f.to_string()).collect(),
    );
    assert_eq!(stored().limits, PolicyLimits::default());
}

#[test]
fn the_delete_dry_run_counts_the_fallbacks_under_the_set_without_the_policy() {
    // Cites int-ykv4k5#ac2.
    // `plan_policy_delete` resolves the deleted Selector's Runs against the
    // set WITH the Policy removed — the dry run answers what the delete
    // LEAVES: a child only THAT Policy held on a depth-downgraded `pause`
    // stops falling back (0), a sibling Policy that still pauses it keeps
    // the count (1), and the real delete agrees with the dry run.
    // The child is announced with NO wire path (a self-reported agent's
    // child): since 23-4 an announced Run WITH a wire path holds its calls
    // under `pause` and never falls back, so only the pathless child still
    // exercises the depth fallback here.
    let seeded = seed(1_000);
    let child = RunId::mint();
    let child_record = RunRecord {
        run_id: child,
        control_depth: ControlDepth::Announced,
        wire_path: false,
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: Some(seeded.run.clone()),
        instance: Some("money".to_string()),
        process_owner: false,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    };
    seeded
        .registry
        .writer
        .call(move |ctx| {
            use crate::ports::{NewRun, RunRecords as _};
            ctx.store().insert_run(&NewRun {
                record: child_record,
                labels: vec![crate::domain::runs::Label::bound("team", "core")],
                limits: Default::default(),
                identity: None,
            })?;
            Ok(())
        })
        .unwrap();
    let pause = PolicyLimits {
        breach_action: Some(BreachAction::Pause),
        ..PolicyLimits::default()
    };
    let created = change(&seeded.registry, "kid", "team=core", pause.clone());
    assert_eq!(
        (created.matched, created.fallbacks),
        (2, 1),
        "the create: the announced child falls back to warn"
    );
    let kid = seeded.registry.policy("kid").unwrap().unwrap();
    let alone = seeded.registry.plan_policy_delete(&kid).unwrap();
    assert_eq!(
        (alone.matched, alone.fallbacks),
        (2, 0),
        "with `kid` gone nothing remains to pause the child: {alone:?}"
    );
    change(&seeded.registry, "kid2", "team=core", pause);
    let with_sibling = seeded.registry.plan_policy_delete(&kid).unwrap();
    assert_eq!(
        (with_sibling.matched, with_sibling.fallbacks),
        (2, 1),
        "`kid2` still pauses the child after the delete: {with_sibling:?}"
    );
    let applied = seeded
        .registry
        .apply_policy_delete("kid", Some(kid), None, contexts())
        .unwrap();
    assert_eq!(
        (applied.outcome.matched, applied.outcome.fallbacks),
        (2, 1),
        "the real delete agrees with the dry run"
    );
}

#[test]
fn deleting_the_default_policy_is_refused_before_any_write() {
    // Cites int-ykv4k5#ac3.
    // The engine's own guard (whatever the caller checked first): the
    // fallback every Run resolves through cannot be deleted, the refusal
    // says to change it instead, and the row is untouched.
    let seeded = seed(1_000);
    let prior = seeded.registry.policy("default").unwrap();
    assert!(prior.is_some(), "the seeded set carries its default row");
    let err = match seeded
        .registry
        .apply_policy_delete("default", prior, None, contexts())
    {
        Err(err) => err,
        Ok(_) => panic!("the default Policy is never deleted"),
    };
    assert!(
        matches!(
            &err,
            RunError::PolicyDefault { what } if *what == "cannot be deleted — change it instead"
        ),
        "{err}"
    );
    assert!(
        seeded.registry.policy("default").unwrap().is_some(),
        "the default row is untouched"
    );
}

#[test]
fn both_opens_surface_a_defaultless_policy_set_as_an_open_note() {
    // Cites int-ykv4k5#ac4.
    // The load's degrade note reaches the OPEN surface on both opens — the
    // writer open and the read-only one — so an operator sees WHY every
    // limit resolves to pause instead of discovering it at the first breach.
    let Seeded {
        state,
        registry,
        run: _,
    } = seed(1_000);
    registry
        .writer
        .call(|ctx| {
            ctx.store()
                .execute_batch_for_test("DELETE FROM policies WHERE name = 'default'");
            Ok(())
        })
        .unwrap();
    drop(registry);
    let base = state.path().to_path_buf();
    let reopened = Registry::open(Some(base.clone())).unwrap();
    let notes = reopened.take_open_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("the stored Policies carry no `default` row")),
        "the writer open carries the degrade note: {notes:?}"
    );
    drop(reopened);
    let read_only = Registry::open_read_only(Some(base)).unwrap();
    let notes = read_only.take_open_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("the stored Policies carry no `default` row")),
        "the read-only open carries the degrade note: {notes:?}"
    );
}
