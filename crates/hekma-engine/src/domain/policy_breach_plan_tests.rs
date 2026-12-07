//! The Policy breach plan's tests: the pure rule per Run, and the parity
//! tests that run the plan and then the real Policy write (they seed the
//! Usage Ledger as a fixture, so they live in a `_tests.rs` file).

use super::*;
use crate::domain::budget::{BreachAction, BreachScope};
use crate::domain::event::BreachDimension;
use crate::domain::governance::LatchKey;
use crate::domain::runs::ControlDepth;
use crate::domain::runs::LimitSource;

fn owner() -> RunRecord {
    RunRecord {
        run_id: RunId::from_wire("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T"),
        control_depth: ControlDepth::Supervised,
        wire_path: false,
        status: crate::domain::runs::RunStatus::Active,
        anomalies: Vec::new(),
        parent_run_id: None,
        instance: Some("capped".to_string()),
        process_owner: true,
        end_cause: None,
        created_at: "t".to_string(),
        updated_at: "t".to_string(),
        ended_at: None,
    }
}

fn policy_with(tokens_per_run: u64, action: BreachAction) -> PolicyRecord {
    PolicyRecord {
        name: "tight".to_string(),
        selector: Some("team=gov".parse().unwrap()),
        limits: policy::PolicyLimits {
            tokens_per_run: Some(tokens_per_run),
            breach_action: Some(action),
            ..policy::PolicyLimits::default()
        },
        rates: Default::default(),
    }
}

fn facts(tokens: u64, latched: Vec<LatchedReason>) -> RunFacts {
    RunFacts {
        record: owner(),
        instance: Some("capped".to_string()),
        labels: vec![("team".to_string(), "gov".to_string())],
        run_limits: RunLimits::default(),
        caller_limits: RunLimits::default(),
        kept_on_pause: false,
        totals: governance::LevelTotals {
            run_tokens: tokens,
            cumulative_tokens: tokens,
            run_cost_micros: 0,
            cumulative_cost_micros: 0,
        },
        latched,
        owner: None,
    }
}

/// The plan for an owner (its own Rate prices it).
fn plan(
    facts: &RunFacts,
    inputs: ResolveInputs,
    policies: &[PolicyRecord],
) -> Vec<GovernanceDecision> {
    let resolution = resolve(facts, inputs, policies);
    planned_fired(facts, &resolution, resolution.rate)
}

fn set(policy: PolicyRecord) -> Vec<PolicyRecord> {
    vec![PolicyRecord::default_policy(), policy]
}

#[test]
fn a_policy_ceiling_lowered_to_or_below_the_usage_fires_under_its_action() {
    // Cites int-9er2nz#ac5
    let fired = plan(
        &facts(300, Vec::new()),
        ResolveInputs::default(),
        &set(policy_with(100, BreachAction::Pause)),
    );
    assert_eq!(fired.len(), 1, "{fired:?}");
    assert_eq!(fired[0].dimension, BreachDimension::Tokens);
    assert_eq!(fired[0].scope, BreachScope::PerRun);
    assert_eq!(fired[0].limit, 100);
    assert_eq!(fired[0].observed, 300);
    assert_eq!(fired[0].action, BreachAction::Pause);
    // At the usage exactly: the `>=` threshold fires too.
    let fired = plan(
        &facts(300, Vec::new()),
        ResolveInputs::default(),
        &set(policy_with(300, BreachAction::Warn)),
    );
    assert_eq!(fired.len(), 1, "{fired:?}");
}

#[test]
fn a_ceiling_above_the_usage_or_one_already_latched_fires_nothing() {
    // Cites int-9er2nz#ac3
    let fired = plan(
        &facts(300, Vec::new()),
        ResolveInputs::default(),
        &set(policy_with(301, BreachAction::Block)),
    );
    assert!(fired.is_empty(), "{fired:?}");
    // Already latched under the same action: the write fires nothing
    // new (the latch holds).
    let latched = vec![LatchedReason {
        reason: LatchKey::new(BreachDimension::Tokens, BreachScope::PerRun),
        action: BreachAction::Warn,
    }];
    let fired = plan(
        &facts(300, latched),
        ResolveInputs::default(),
        &set(policy_with(100, BreachAction::Warn)),
    );
    assert!(fired.is_empty(), "{fired:?}");
}

#[test]
fn an_explicit_instance_ceiling_outranks_the_policy() {
    // Cites int-9er2nz#ac5
    let inputs = ResolveInputs {
        explicit: policy::PolicyLimits {
            tokens_per_run: Some(1_000),
            ..policy::PolicyLimits::default()
        },
        ..ResolveInputs::default()
    };
    let fired = plan(
        &facts(300, Vec::new()),
        inputs,
        &set(policy_with(100, BreachAction::Warn)),
    );
    assert!(fired.is_empty(), "{fired:?}");
}

#[test]
fn a_childs_dollar_ceiling_is_priced_by_its_agents_rate() {
    // Cites int-9er2nz#ac5
    let mut child = facts(0, Vec::new());
    child.record.process_owner = false;
    child.record.wire_path = true;
    child.totals.run_cost_micros = 4_000_000;
    child.owner = Some((RunId::from_wire("run_owner"), None));
    let dollars = PolicyRecord {
        limits: policy::PolicyLimits {
            dollars_per_run_micros: Some(3_000_000),
            breach_action: Some(BreachAction::Pause),
            ..policy::PolicyLimits::default()
        },
        ..policy_with(1_000_000, BreachAction::Pause)
    };
    let policies = set(dollars);
    let resolution = resolve(&child, ResolveInputs::default(), &policies);
    assert!(resolution.rate.is_none(), "no Rate of its own");
    // Unpriced everywhere: the dollar ceiling cannot fire.
    assert!(planned_fired(&child, &resolution, None).is_empty());
    // The agent's Rate prices the child's rows: it fires.
    let fired = planned_fired(&child, &resolution, Some(Rate::new(1_000_000, 1_000_000)));
    assert_eq!(fired.len(), 1, "{fired:?}");
    assert_eq!(fired[0].dimension, BreachDimension::Dollars);
    assert_eq!(fired[0].observed, 4_000_000);
    assert_eq!(fired[0].action, BreachAction::Pause);
}

#[test]
fn a_child_runs_own_action_falls_back_to_warn_where_its_depth_cannot_execute_it() {
    let mut child = owner();
    child.process_owner = false;
    child.wire_path = false;
    // Nothing but the seeded default sets anything: the action is the
    // Run's own.
    let resolution = policy::resolve(&policy::ResolutionInput {
        depth: child.control_depth,
        wire_path: false,
        run_limits: RunLimits {
            breach_action: Some(BreachAction::Block),
            ..RunLimits::default()
        },
        policies: vec![PolicyRecord::default_policy()],
        ..policy::ResolutionInput::default()
    });
    assert_eq!(resolution.sources.breach_action, LimitSource::Run);
    let limits = RunLimits {
        breach_action: Some(BreachAction::Block),
        ..RunLimits::default()
    };
    assert_eq!(
        level_action(&child, &resolution, &limits),
        BreachAction::Warn
    );
}

/// PARITY: the plan, then the real Policy write over the same state,
/// name the same breaches (Run and decision) — over an owner, a child
/// under each action source, a cumulative scope, flat-Rate dollars, a
/// latch under another action, a child priced by its agent's Rate, and
/// a Run with no agent. The write runs as the local Service Host runs
/// it: supervising the agent and serving the metering proxy.
mod parity {
    use super::*;
    use crate::domain::registry_policy::{InstanceContext, PROXY_OWNER};
    use crate::domain::runs::{Label, RunStatus};
    use crate::ports::{LimitSlot, NewRun};
    use std::collections::BTreeMap;

    struct Fleet {
        state: tempfile::TempDir,
        registry: Registry,
    }

    /// One seeded Run.
    struct Seed<'a> {
        id: &'a str,
        owner: bool,
        parent: Option<&'a str>,
        agent: bool,
        labels: Vec<Label>,
        tokens: u64,
        rate: Option<Rate>,
        limits: RunLimits,
        caller: RunLimits,
        latched: Vec<(LatchKey, BreachAction)>,
    }

    impl Default for Seed<'_> {
        fn default() -> Self {
            Self {
                id: "run_0001_owner",
                owner: true,
                parent: None,
                agent: true,
                labels: vec![Label::bound("team", "core")],
                tokens: 300,
                rate: None,
                limits: RunLimits::default(),
                caller: RunLimits::default(),
                latched: Vec::new(),
            }
        }
    }

    fn fleet(seeds: Vec<Seed<'static>>) -> Fleet {
        let state = tempfile::TempDir::new().unwrap();
        let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
        registry
            .writer
            .call(move |ctx| {
                let store = ctx.store();
                store.execute_batch_for_test(
                    "INSERT INTO agent_instances (id, name, kind, state, agent_home, \
                     created_at, updated_at) VALUES (1, 'money', 'mock', 'running', '/h', \
                     't', 't')",
                );
                for (at, seed) in seeds.into_iter().enumerate() {
                    let run_id = RunId::from_wire(seed.id);
                    store.insert_run(&NewRun {
                        record: RunRecord {
                            run_id: run_id.clone(),
                            control_depth: if seed.owner {
                                ControlDepth::Supervised
                            } else {
                                ControlDepth::Announced
                            },
                            wire_path: true,
                            status: RunStatus::Active,
                            anomalies: Vec::new(),
                            parent_run_id: seed.parent.map(RunId::from_wire),
                            instance: seed.agent.then(|| "money".to_string()),
                            process_owner: seed.owner,
                            end_cause: None,
                            created_at: "t".to_string(),
                            updated_at: "t".to_string(),
                            ended_at: None,
                        },
                        labels: seed.labels,
                        limits: seed.limits,
                        identity: None,
                    })?;
                    if seed.caller.is_any_set() {
                        store.replace_run_limits(
                            &run_id,
                            LimitSlot::Caller,
                            &seed.caller,
                            "caller",
                            "t",
                        )?;
                    }
                    store.insert_usage(
                        &crate::domain::usage::UsageEvent {
                            instance: seed.agent.then(|| "money".to_string()),
                            call_id: (!seed.agent).then(|| format!("call_{at}")),
                            run_id: run_id.clone(),
                            input_tokens: seed.tokens / 2,
                            output_tokens: seed.tokens / 2,
                            cached_tokens: Some(0),
                            metering_source: "self-reported".to_string(),
                            sequence: at as u64 + 1,
                            occurred_at: "t".to_string(),
                        },
                        seed.rate,
                        1,
                    )?;
                    for (key, action) in seed.latched {
                        store.latch(&run_id, key, action, "t")?;
                    }
                }
                Ok(())
            })
            .unwrap();
        // Reopen: the open sweep stores every open Run's resolution (a
        // child's evaluation arms its agent's level from it).
        drop(registry);
        let registry = Registry::open(Some(state.path().to_path_buf())).unwrap();
        Fleet { state, registry }
    }

    fn contexts(inputs: &ResolveInputs) -> HashMap<String, InstanceContext> {
        HashMap::from([
            (
                "money".to_string(),
                InstanceContext {
                    metering_source: "self-reported".to_string(),
                    supervised: true,
                    inputs: Some(Ok(inputs.clone())),
                },
            ),
            (
                PROXY_OWNER.to_string(),
                InstanceContext {
                    metering_source: String::new(),
                    supervised: true,
                    inputs: None,
                },
            ),
        ])
    }

    fn key(run: &str, decision: &GovernanceDecision) -> String {
        format!("{run} {decision:?}")
    }

    /// Plan `change`, apply it, and assert both name the same breaches;
    /// returns them.
    fn parity(fleet: &Fleet, change: PolicyChange, inputs: ResolveInputs) -> Vec<String> {
        let _ = &fleet.state;
        let planned_inputs = inputs.clone();
        let plan = fleet
            .registry
            .plan_policy_breaches_with(&change, &move |_| Ok(planned_inputs.clone()))
            .unwrap();
        let mut planned: Vec<String> = plan
            .iter()
            .flat_map(|run| run.fired.iter().map(|d| key(run.run_id.as_str(), d)))
            .collect();
        let existing = fleet.registry.policy(&change.name).unwrap();
        let applied = fleet
            .registry
            .apply_policy_change(existing, change, contexts(&inputs))
            .unwrap();
        let mut fired: Vec<String> = applied
            .breaches
            .iter()
            .map(|breach| key(&breach.event.run_id, &breach.decision))
            .collect();
        planned.sort();
        fired.sort();
        assert_eq!(planned, fired, "the plan and the write disagree");
        planned
    }

    fn change(selector: &str, set: policy::PolicyLimits) -> PolicyChange {
        PolicyChange {
            name: "cap".to_string(),
            selector: Some(selector.parse().unwrap()),
            set,
            clear: Vec::new(),
            rates: BTreeMap::new(),
        }
    }

    fn tokens(per_run: u64, action: BreachAction) -> policy::PolicyLimits {
        policy::PolicyLimits {
            tokens_per_run: Some(per_run),
            breach_action: Some(action),
            ..policy::PolicyLimits::default()
        }
    }

    fn child(id: &'static str, label: &'static str) -> Seed<'static> {
        Seed {
            id,
            owner: false,
            parent: Some("run_0001_owner"),
            labels: vec![Label::bound("flow", label)],
            tokens: 120,
            ..Seed::default()
        }
    }

    #[test]
    fn an_owner_breaches_per_run_and_cumulative_as_planned() {
        // Cites int-9er2nz#ac5
        let fleet = fleet(vec![Seed::default()]);
        let got = parity(
            &fleet,
            change("team=core", tokens(100, BreachAction::Pause)),
            ResolveInputs::default(),
        );
        assert_eq!(got.len(), 1, "{got:?}");
        let fleet2 = fleet_cumulative();
        let got = parity(
            &fleet2,
            change(
                "team=core",
                policy::PolicyLimits {
                    tokens_cumulative: Some(200),
                    breach_action: Some(BreachAction::Warn),
                    ..policy::PolicyLimits::default()
                },
            ),
            ResolveInputs::default(),
        );
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("Cumulative"), "{got:?}");
    }

    fn fleet_cumulative() -> Fleet {
        fleet(vec![Seed::default()])
    }

    #[test]
    fn a_flat_rate_dollar_cap_breaches_as_planned() {
        // Cites int-9er2nz#ac5
        let fleet = fleet(vec![Seed {
            rate: Some(Rate::new(1_000_000, 1_000_000)),
            ..Seed::default()
        }]);
        let got = parity(
            &fleet,
            change(
                "team=core",
                policy::PolicyLimits {
                    dollars_per_run_micros: Some(100),
                    rate: Some(Rate::new(1_000_000, 1_000_000)),
                    breach_action: Some(BreachAction::Pause),
                    ..policy::PolicyLimits::default()
                },
            ),
            ResolveInputs::default(),
        );
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("Dollars"), "{got:?}");
    }

    #[test]
    fn a_latch_under_another_action_fires_again_and_one_under_the_same_does_not() {
        // Cites int-9er2nz#ac5
        let latched = vec![(
            LatchKey::new(BreachDimension::Tokens, BreachScope::PerRun),
            BreachAction::Warn,
        )];
        let fleet = fleet(vec![Seed {
            latched: latched.clone(),
            ..Seed::default()
        }]);
        let got = parity(
            &fleet,
            change("team=core", tokens(100, BreachAction::Warn)),
            ResolveInputs::default(),
        );
        assert!(got.is_empty(), "{got:?}");
        let fleet = fleet_with_latch(latched);
        let got = parity(
            &fleet,
            change("team=core", tokens(100, BreachAction::Pause)),
            ResolveInputs::default(),
        );
        assert_eq!(got.len(), 1, "{got:?}");
    }

    fn fleet_with_latch(latched: Vec<(LatchKey, BreachAction)>) -> Fleet {
        fleet(vec![Seed {
            latched,
            ..Seed::default()
        }])
    }

    #[test]
    fn children_breach_under_their_policy_caller_and_run_actions_as_planned() {
        // Cites int-9er2nz#ac5
        let fleet = fleet(vec![
            Seed {
                labels: Vec::new(),
                ..Seed::default()
            },
            child("run_0002_policy", "a"),
            Seed {
                caller: RunLimits {
                    breach_action: Some(BreachAction::Pause),
                    ..RunLimits::default()
                },
                ..child("run_0003_caller", "a")
            },
            Seed {
                limits: RunLimits {
                    breach_action: Some(BreachAction::Block),
                    ..RunLimits::default()
                },
                ..child("run_0004_run", "a")
            },
        ]);
        let got = parity(
            &fleet,
            change("flow=a", tokens(100, BreachAction::Warn)),
            ResolveInputs::default(),
        );
        assert_eq!(got.len(), 3, "{got:?}");
    }

    #[test]
    fn a_childs_dollar_cap_priced_by_its_agents_rate_breaches_as_planned() {
        // Cites int-9er2nz#ac5
        let rate = Rate::new(1_000_000, 1_000_000);
        // The owner is matched too: the write re-resolves it first (its
        // Rate comes from the agent's configuration), then prices the
        // child's rows with it.
        let fleet = fleet(vec![
            Seed {
                labels: vec![Label::bound("flow", "a")],
                rate: Some(rate),
                ..Seed::default()
            },
            Seed {
                rate: Some(rate),
                ..child("run_0002_child", "a")
            },
        ]);
        let inputs = ResolveInputs {
            explicit: policy::PolicyLimits {
                rate: Some(rate),
                ..policy::PolicyLimits::default()
            },
            ..ResolveInputs::default()
        };
        let got = parity(
            &fleet,
            change(
                "flow=a",
                policy::PolicyLimits {
                    dollars_per_run_micros: Some(50),
                    breach_action: Some(BreachAction::Warn),
                    ..policy::PolicyLimits::default()
                },
            ),
            inputs,
        );
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(
            got.iter()
                .any(|row| row.starts_with("run_0002_child") && row.contains("Dollars")),
            "{got:?}"
        );
    }

    #[test]
    fn a_run_with_no_agent_breaches_as_planned() {
        // Cites int-9er2nz#ac5
        let fleet = fleet(vec![Seed {
            id: "run_0005_wire",
            owner: false,
            agent: false,
            labels: vec![Label::bound("team", "wire")],
            ..Seed::default()
        }]);
        let got = parity(
            &fleet,
            change("team=wire", tokens(100, BreachAction::Block)),
            ResolveInputs::default(),
        );
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("run_0005_wire"), "{got:?}");
    }

    /// Plan deleting `name`, apply the delete, and assert both name the
    /// same breaches; returns them.
    fn parity_delete(fleet: &Fleet, name: &str, inputs: ResolveInputs) -> Vec<String> {
        let planned_inputs = inputs.clone();
        let plan = fleet
            .registry
            .plan_policy_delete_breaches_with(name, &move |_| Ok(planned_inputs.clone()))
            .unwrap();
        let mut planned: Vec<String> = plan
            .iter()
            .flat_map(|run| run.fired.iter().map(|d| key(run.run_id.as_str(), d)))
            .collect();
        let prior = fleet.registry.policy(name).unwrap();
        let raw = prior
            .as_ref()
            .and_then(|prior| prior.selector.as_ref())
            .map(|selector| selector.to_string());
        let applied = fleet
            .registry
            .apply_policy_delete(name, prior, raw, contexts(&inputs))
            .unwrap();
        let mut fired: Vec<String> = applied
            .breaches
            .iter()
            .map(|breach| key(&breach.event.run_id, &breach.decision))
            .collect();
        planned.sort();
        fired.sort();
        assert_eq!(planned, fired, "the delete plan and the delete disagree");
        planned
    }

    /// Write `change` for real (the setup a delete undoes).
    fn write(fleet: &Fleet, change: PolicyChange) {
        let existing = fleet.registry.policy(&change.name).unwrap();
        fleet
            .registry
            .apply_policy_change(existing, change, contexts(&ResolveInputs::default()))
            .unwrap();
    }

    #[test]
    fn deleting_a_policy_that_hid_a_lower_ceiling_breaches_as_planned() {
        // Cites int-9er2nz#ac5
        // A loose Policy (1,000,000) outranks the default's 100: nothing
        // breaches while it stands. Deleting it hands the Run the default's
        // 100, below its 300 — the delete breaches at once, as planned.
        let fleet = fleet(vec![Seed::default()]);
        write(
            &fleet,
            change("team=core", tokens(1_000_000, BreachAction::Pause)),
        );
        let mut default = change("team=core", tokens(100, BreachAction::Warn));
        default.name = DEFAULT_POLICY_NAME.to_string();
        default.selector = None;
        write(&fleet, default);
        let got = parity_delete(&fleet, "cap", ResolveInputs::default());
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].starts_with("run_0001_owner"), "{got:?}");

        // A default above the usage: the delete breaches nothing.
        let fleet = fleet_with_latch(Vec::new());
        write(
            &fleet,
            change("team=core", tokens(1_000_000, BreachAction::Pause)),
        );
        let mut default = change("team=core", tokens(5_000, BreachAction::Warn));
        default.name = DEFAULT_POLICY_NAME.to_string();
        default.selector = None;
        write(&fleet, default);
        assert!(parity_delete(&fleet, "cap", ResolveInputs::default()).is_empty());
    }
}
