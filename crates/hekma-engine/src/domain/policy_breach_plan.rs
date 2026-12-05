//! What a Policy create, change or delete would breach AT ONCE (the CLI's
//! confirmation reads it before the write; ruling dec-svksnr).
//!
//! A Policy write re-resolves every matched open Run and fires a breach
//! where a ceiling now sits at or below the Run's usage — a lowered one, or
//! (on a delete) a lower one the deleted Policy was hiding. The write's own
//! dry run ([`crate::PolicyOutcome`]) counts the matched Runs; this plan
//! names the ones that would breach, each with what would fire. It reads
//! only, and it uses the write's own pieces: the matched set
//! ([`SelectorSet`], [`policy_matched_runs`]), the planned Policy set
//! ([`Registry::planned_policy_set`]), the resolver, and the re-arm rule
//! the `budget set` dry run plans with — [`governance::rearm`] over the
//! Run's own level ([`level_arms`], [`level_action`]), against its
//! committed totals and its latches, its dollar arm priced as the write's
//! evaluation prices it ([`level_rate`]: a child's own Policy-sourced Rate,
//! else its agent's).
//!
//! Like the write, the plan skips an agent whose configuration cannot be
//! read and a child whose agent has no open process-owning Run with a
//! stored resolution, and it checks a Run with no agent of its own (a
//! binding's Run) on its own level. What it cannot see it plans as a
//! breach, so it can warn where the write fires nothing at once:
//!
//! * **an agent another engine supervises.** The write breaches at once
//!   only on the engine that supervises the agent (the local Service Host
//!   supervises the agents it started); another engine leaves the breach to
//!   the supervising engine's next evaluation, which fires it then.
//! * **a Run with no agent on an engine that does not serve the metering
//!   proxy.** Such a Run breaches at once only on the engine serving the
//!   proxy (the local Service Host does); another engine leaves it to the
//!   proxy's next call.
//! * **the write's own moment.** The plan reads the usage, the latches and
//!   the Policy set before the write; whatever changes in between is the
//!   write's, not the plan's.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::domain::cost::Rate;
use crate::domain::governance::{self, GovernanceDecision, LatchedReason, RearmInput};
use crate::domain::name::InstanceName;
use crate::domain::registry_policy::{policy_matched_runs, SelectorSet};
use crate::domain::runs::limits::{level_action, level_arms, level_rate, level_totals};
use crate::domain::runs::policy::{self, PolicyRecord, ResolveInputs, DEFAULT_POLICY_NAME};
use crate::domain::runs::{PolicyResolution, RunError, RunLimits, RunRecord, Selector};
use crate::domain::usage::RunId;
use crate::domain::{PolicyChange, Registry};
use crate::ports::{PolicyRecords, RunRecords, RunStore, StoreError};

/// One open Run a planned Policy write would breach at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyBreachAtOnce {
    /// The Run.
    pub run_id: RunId,
    /// The agent the Run belongs to; `None` for a Run with no agent of its
    /// own (a binding's Run, an announced or wire Run).
    pub instance: Option<String>,
    /// What would fire, token before dollar (each names its dimension,
    /// scope, ceiling, the usage that reached it and the Breach Action).
    pub fired: Vec<GovernanceDecision>,
}

/// Which open Runs a write re-resolves (owned form of [`SelectorSet`]).
enum Matched {
    EveryRun,
    Selectors(Vec<Selector>),
}

impl Matched {
    fn as_set(&self) -> SelectorSet<'_> {
        match self {
            Matched::EveryRun => SelectorSet::EveryRun,
            Matched::Selectors(selectors) => SelectorSet::Matching(selectors),
        }
    }
}

/// One matched Run's facts, read in one snapshot.
struct RunFacts {
    record: RunRecord,
    /// The Run's agent (`None`: a Run with no agent of its own).
    instance: Option<String>,
    labels: Vec<(String, String)>,
    run_limits: RunLimits,
    caller_limits: RunLimits,
    kept_on_pause: bool,
    totals: governance::LevelTotals,
    latched: Vec<LatchedReason>,
    /// A child's agent's process-owning Run and its stored Rate.
    owner: Option<(RunId, Option<Rate>)>,
}

/// How the plan reads an agent's explicit limits (the write's caller-side
/// inputs): fresh from its configuration, `Err` when it cannot be read.
type InputsFor<'a> = dyn Fn(&str) -> Result<ResolveInputs, String> + 'a;

impl Registry {
    /// Plan which open Runs `change` (a create or a change) would breach at
    /// once (reads only). The change is validated and merged exactly as the
    /// write's dry run does it, so a refused change is refused here too.
    pub(crate) fn plan_policy_breaches(
        &self,
        change: &PolicyChange,
    ) -> Result<Vec<PolicyBreachAtOnce>, RunError> {
        self.plan_policy_breaches_with(change, &|instance| self.try_resolve_inputs_for(instance))
    }

    fn plan_policy_breaches_with(
        &self,
        change: &PolicyChange,
        inputs_for: &InputsFor<'_>,
    ) -> Result<Vec<PolicyBreachAtOnce>, RunError> {
        let existing = match self.policy(&change.name) {
            Ok(existing) => existing,
            // A corrupt `default` row plans over the known seed, as the
            // write does.
            Err(StoreError::CorruptRow { .. }) if change.name == DEFAULT_POLICY_NAME => {
                Some(PolicyRecord::default_policy())
            }
            Err(other) => return Err(RunError::Store(other)),
        };
        let planned = self.plan_policy_change(existing.as_ref(), change)?;
        let Some(record) = planned.record else {
            return Ok(Vec::new());
        };
        let matched = if record.is_default() {
            Matched::EveryRun
        } else {
            // A Selector change re-resolves old ∪ new.
            Matched::Selectors(
                existing
                    .as_ref()
                    .filter(|prior| prior.name == record.name)
                    .and_then(|prior| prior.selector.clone())
                    .into_iter()
                    .chain(record.selector.clone())
                    .collect(),
            )
        };
        let policies = self.planned_policy_set(&record)?;
        self.plan_over(&matched, &policies, inputs_for)
    }

    /// Plan which open Runs deleting the Policy `name` would breach at once
    /// (reads only): the Runs it matched, resolved under the set without
    /// it. Refused like the delete: `default` cannot be deleted, an unknown
    /// name is not found. A row stored in an unreadable shape is deleted
    /// over every open Run, so it plans over every open Run.
    pub(crate) fn plan_policy_delete_breaches(
        &self,
        name: &str,
    ) -> Result<Vec<PolicyBreachAtOnce>, RunError> {
        self.plan_policy_delete_breaches_with(name, &|instance| {
            self.try_resolve_inputs_for(instance)
        })
    }

    fn plan_policy_delete_breaches_with(
        &self,
        name: &str,
        inputs_for: &InputsFor<'_>,
    ) -> Result<Vec<PolicyBreachAtOnce>, RunError> {
        if name == DEFAULT_POLICY_NAME {
            return Err(RunError::PolicyDefault {
                what: "cannot be deleted — change it instead",
            });
        }
        let matched = match self.policy(name) {
            Ok(Some(existing)) => match existing.selector {
                Some(selector) => Matched::Selectors(vec![selector]),
                None => Matched::EveryRun,
            },
            Ok(None) => {
                return Err(RunError::PolicyNotFound {
                    name: name.to_string(),
                })
            }
            Err(StoreError::CorruptRow { .. }) => Matched::EveryRun,
            Err(other) => return Err(RunError::Store(other)),
        };
        let (set, _degraded) = self.policies.current_or_last_good();
        let mut policies = set.as_ref().clone();
        policies.retain(|policy| policy.name != name);
        self.plan_over(&matched, &policies, inputs_for)
    }

    /// Plan the matched Runs under `policies`.
    fn plan_over(
        &self,
        matched: &Matched,
        policies: &[PolicyRecord],
        inputs_for: &InputsFor<'_>,
    ) -> Result<Vec<PolicyBreachAtOnce>, RunError> {
        let facts = self
            .store
            .snapshot(|store| matched_facts(store, matched.as_set()))
            .map_err(RunError::Store)?;
        let mut resolved = Vec::new();
        for facts in facts {
            let inputs = match &facts.instance {
                // An agent whose configuration cannot be read is skipped, as
                // the write skips it (resolving it as "nothing set" would let
                // a Policy fill a limit the agent set itself).
                Some(instance) => match inputs_for(instance) {
                    Ok(inputs) => inputs,
                    Err(_) => continue,
                },
                // A Run with no agent has no agent-level inputs.
                None => ResolveInputs::default(),
            };
            let resolution = resolve(&facts, inputs, policies);
            resolved.push((facts, resolution));
        }
        // A matched process-owning Run's PLANNED Rate prices its children
        // (the write re-resolves it in the same job); else its stored one.
        let owner_rates: HashMap<RunId, Option<Rate>> = resolved
            .iter()
            .filter(|(facts, _)| facts.record.process_owner)
            .map(|(facts, resolution)| (facts.record.run_id.clone(), resolution.rate))
            .collect();
        let mut plan = Vec::new();
        for (facts, resolution) in resolved {
            let owner_rate = facts
                .owner
                .as_ref()
                .and_then(|(owner, stored)| owner_rates.get(owner).copied().unwrap_or(*stored));
            let fired = planned_fired(&facts, &resolution, owner_rate);
            if !fired.is_empty() {
                plan.push(PolicyBreachAtOnce {
                    run_id: facts.record.run_id.clone(),
                    instance: facts.instance,
                    fired,
                });
            }
        }
        Ok(plan)
    }
}

/// The open Runs the write re-resolves that it would breach-check (a child
/// of an agent only when the agent has an open process-owning Run with a
/// stored resolution), with the facts the plan needs.
fn matched_facts(
    store: &crate::store::SqliteStore,
    matched: SelectorSet<'_>,
) -> Result<Vec<RunFacts>, StoreError> {
    let runs: Vec<RunRecord> = match matched {
        SelectorSet::EveryRun => store.open_runs()?,
        SelectorSet::Matching(selectors) => {
            let mut runs: Vec<RunRecord> = Vec::new();
            for selector in selectors {
                for run in policy_matched_runs(store, selector)? {
                    if !runs.iter().any(|seen| seen.run_id == run.run_id) {
                        runs.push(run);
                    }
                }
            }
            runs
        }
    };
    let mut facts = Vec::new();
    for run in runs {
        if run.is_ended() {
            continue;
        }
        let name = match run.instance.as_deref() {
            None => None,
            Some(instance) => match InstanceName::new(instance) {
                Ok(name) => Some(name),
                Err(_) => continue,
            },
        };
        let owner = match (&name, run.process_owner) {
            (Some(name), false) => {
                // The write's evaluation arms the process level from the
                // owner's stored resolution; with none, it checks nothing.
                let Some(owner) = store.open_process_run(name)? else {
                    continue;
                };
                let Some(row) = store.run_policy(&owner.run_id)? else {
                    continue;
                };
                Some((owner.run_id, row.resolution.rate))
            }
            _ => None,
        };
        let labels = store
            .run_labels(&run.run_id)?
            .iter()
            .filter(|label| label.is_bound())
            .map(|label| (label.key.clone(), label.value.clone()))
            .collect();
        let totals = level_totals(store, name.as_ref(), &run).map_err(|err| match err {
            RunError::Store(err) => err,
            other => StoreError::Backend(other.to_string()),
        })?;
        let latched = store
            .latches(&run.run_id)?
            .into_iter()
            .map(|(reason, action)| LatchedReason { reason, action })
            .collect();
        let kept_on_pause = match &run.instance {
            Some(instance) => store.breach_default_kept(instance)?,
            None => false,
        };
        facts.push(RunFacts {
            run_limits: store.run_limits(&run.run_id)?,
            caller_limits: store.run_caller_limits(&run.run_id)?,
            kept_on_pause,
            instance: run.instance.clone(),
            record: run,
            labels,
            totals,
            latched,
            owner,
        });
    }
    Ok(facts)
}

/// One Run's resolution under the planned set.
fn resolve(facts: &RunFacts, inputs: ResolveInputs, policies: &[PolicyRecord]) -> PolicyResolution {
    policy::resolve(&policy::ResolutionInput {
        depth: facts.record.control_depth,
        wire_path: facts.record.wire_path,
        bound_labels: facts.labels.clone(),
        run_limits: facts.run_limits,
        inputs,
        caller_limits: policy::caller_policy_limits(&facts.caller_limits),
        kept_on_pause: facts.kept_on_pause,
        policies: policies.to_vec(),
    })
}

/// What the write would fire on one Run's own level (`owner_rate`: the
/// Rate of a child's agent's process-owning Run).
fn planned_fired(
    facts: &RunFacts,
    resolution: &PolicyResolution,
    owner_rate: Option<Rate>,
) -> Vec<GovernanceDecision> {
    governance::rearm(&RearmInput {
        arms: level_arms(&facts.record, resolution),
        action: level_action(&facts.record, resolution, &facts.run_limits),
        priced: level_rate(&facts.record, resolution, owner_rate).is_some(),
        totals: facts.totals,
        latched: facts.latched.clone(),
    })
    .fired
}

#[cfg(test)]
mod tests {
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
    }
}
