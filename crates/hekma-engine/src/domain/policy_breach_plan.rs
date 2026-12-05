//! What a Policy create, change or delete would breach AT ONCE (the CLI's
//! confirmation reads it before the write; ruling dec-svksnr).
//!
//! A Policy write re-resolves every matched open Run and fires a breach
//! where a ceiling now sits at or below the Run's usage — a lowered one, or
//! (on a delete) a lower one the deleted Policy was hiding. The write's own
//! dry run ([`crate::PolicyOutcome`]) counts the matched Runs; this plan
//! names the ones that would breach, each with what would fire. It reads
//! only, and it applies the same rule the `budget set` dry run plans with:
//! [`governance::rearm`] over the Run's own level, against its committed
//! totals and its latches, under the resolution the planned Policy set
//! produces. A child Run's dollar ceiling is priced by its own
//! Policy-sourced Rate, else by its agent's process-owning Run's Rate, as
//! the write's evaluation prices it.
//!
//! Like the write, the plan checks only Runs that belong to an agent,
//! skips an agent whose configuration cannot be read, and skips a child
//! whose agent has no open process-owning Run with a stored resolution.
//! What it cannot see, it plans as a breach — so it can warn where the
//! write fires nothing at once, never the other way round:
//!
//! * **an agent this engine does not supervise.** The write breaches at
//!   once only on an engine that supervises the agent (the local Service
//!   Host supervises the agents it started); another engine leaves the
//!   breach to the supervising engine's next evaluation, which fires it
//!   then. The plan cannot tell which engine will take the write.
//! * **the write's own moment.** The plan reads the usage, the latches and
//!   the Policy set before the write; anything that changes in between
//!   (more usage, another write) is the write's, not the plan's.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::domain::budget::BreachAction;
use crate::domain::cost::Rate;
use crate::domain::governance::{self, GovernanceDecision, LatchedReason, RearmInput};
use crate::domain::name::InstanceName;
use crate::domain::runs::limits::{level_arms, level_totals};
use crate::domain::runs::policy::{self, PolicyRecord, ResolveInputs, DEFAULT_POLICY_NAME};
use crate::domain::runs::{
    ops, LimitSource, PolicyResolution, RunError, RunLimits, RunRecord, Selector, SelectorScope,
};
use crate::domain::usage::RunId;
use crate::domain::{PolicyChange, Registry};
use crate::ports::{PolicyRecords, RunRecords, RunStore, StoreError};

/// One open Run a planned Policy write would breach at once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyBreachAtOnce {
    /// The Run.
    pub run_id: RunId,
    /// The agent the Run belongs to (always set today: the plan, like the
    /// write, breach-checks only Runs that belong to an agent).
    pub instance: Option<String>,
    /// What would fire, token before dollar (each names its dimension,
    /// scope, ceiling, the usage that reached it and the Breach Action).
    pub fired: Vec<GovernanceDecision>,
}

/// Which open Runs a write re-resolves.
enum Matched {
    /// Every open Run (the `default` Policy, or a corrupt row's delete).
    EveryRun,
    /// The open Runs any of these Selectors matches by bound label.
    Selectors(Vec<Selector>),
}

/// One matched Run's facts, read in one snapshot.
struct RunFacts {
    record: RunRecord,
    instance: String,
    labels: Vec<(String, String)>,
    run_limits: RunLimits,
    caller_limits: RunLimits,
    kept_on_pause: bool,
    totals: governance::LevelTotals,
    latched: Vec<LatchedReason>,
    /// A child's agent's process-owning Run and its stored Rate.
    owner: Option<(RunId, Option<Rate>)>,
}

impl Registry {
    /// Plan which open Runs `change` (a create or a change) would breach at
    /// once (reads only). The change is validated and merged exactly as the
    /// write's dry run does it, so a refused change is refused here too.
    pub(crate) fn plan_policy_breaches(
        &self,
        change: &PolicyChange,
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
        let mut policies = self.cached_policies();
        match policies
            .iter()
            .position(|policy| policy.name == record.name)
        {
            Some(at) => policies[at] = record,
            None => policies.push(record),
        }
        policies.sort_by(|a, b| a.name.cmp(&b.name));
        self.plan_over(matched, &policies)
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
        let mut policies = self.cached_policies();
        policies.retain(|policy| policy.name != name);
        self.plan_over(matched, &policies)
    }

    /// The cached Policy set (the last good one while degraded — the set
    /// the write plans against).
    fn cached_policies(&self) -> Vec<PolicyRecord> {
        let (set, _degraded) = self.policies.current_or_last_good();
        set.as_ref().clone()
    }

    /// Plan the matched Runs under `policies`.
    fn plan_over(
        &self,
        matched: Matched,
        policies: &[PolicyRecord],
    ) -> Result<Vec<PolicyBreachAtOnce>, RunError> {
        let facts = self
            .store
            .snapshot(|store| matched_facts(store, &matched))
            .map_err(RunError::Store)?;
        let mut resolved = Vec::new();
        for facts in facts {
            // An agent whose configuration cannot be read is skipped, as the
            // write skips it (resolving it as "nothing set" would let a
            // Policy fill a limit the agent set itself).
            let Ok(inputs) = self.try_resolve_inputs_for(&facts.instance) else {
                continue;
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
            let owner_rate = match &facts.owner {
                Some((owner, stored)) => owner_rates.get(owner).copied().unwrap_or(*stored),
                None => resolution.rate,
            };
            let fired = planned_fired(&facts, &resolution, owner_rate);
            if !fired.is_empty() {
                plan.push(PolicyBreachAtOnce {
                    run_id: facts.record.run_id.clone(),
                    instance: Some(facts.instance),
                    fired,
                });
            }
        }
        Ok(plan)
    }
}

/// The open Runs the write re-resolves that it would breach-check (an
/// agent's, and a child only when its agent has an open process-owning Run
/// with a stored resolution), with the facts the plan needs.
fn matched_facts(
    store: &crate::store::SqliteStore,
    matched: &Matched,
) -> Result<Vec<RunFacts>, StoreError> {
    let mut runs: Vec<RunRecord> = Vec::new();
    match matched {
        Matched::EveryRun => runs = store.open_runs()?,
        Matched::Selectors(selectors) => {
            for selector in selectors {
                for run in store.select_runs(selector, usize::MAX)? {
                    let labels = store.run_labels(&run.run_id)?;
                    if selector.matches(&labels, SelectorScope::BoundOnly)
                        && !runs.iter().any(|seen| seen.run_id == run.run_id)
                    {
                        runs.push(run);
                    }
                }
            }
        }
    }
    let mut facts = Vec::new();
    for run in runs {
        if run.is_ended() {
            continue;
        }
        let Some(instance) = run.instance.clone() else {
            continue;
        };
        let Ok(name) = InstanceName::new(&instance) else {
            continue;
        };
        let owner = if run.process_owner {
            None
        } else {
            // The write's evaluation arms the process level from the
            // owner's stored resolution; with none, it checks nothing.
            let Some(owner) = store.open_process_run(&name)? else {
                continue;
            };
            let Some(row) = store.run_policy(&owner.run_id)? else {
                continue;
            };
            Some((owner.run_id, row.resolution.rate))
        };
        let labels = store
            .run_labels(&run.run_id)?
            .iter()
            .filter(|label| label.is_bound())
            .map(|label| (label.key.clone(), label.value.clone()))
            .collect();
        let totals = level_totals(store, Some(&name), &run).map_err(|err| match err {
            RunError::Store(err) => err,
            other => StoreError::Backend(other.to_string()),
        })?;
        let latched = store
            .latches(&run.run_id)?
            .into_iter()
            .map(|(reason, action)| LatchedReason { reason, action })
            .collect();
        facts.push(RunFacts {
            run_limits: store.run_limits(&run.run_id)?,
            caller_limits: store.run_caller_limits(&run.run_id)?,
            kept_on_pause: store.breach_default_kept(&instance)?,
            record: run,
            instance,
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

/// What the write would fire on one Run's own level. The level's dollar
/// arm is priced as the write's evaluation prices it: the process-owning
/// Run by its own Rate; a child by its Policy-, default- or Caller-sourced
/// Rate, else its agent's process-owning Run's (`owner_rate`).
fn planned_fired(
    facts: &RunFacts,
    resolution: &PolicyResolution,
    owner_rate: Option<Rate>,
) -> Vec<GovernanceDecision> {
    let priced = if facts.record.process_owner {
        resolution.rate.is_some()
    } else {
        let own = matches!(
            resolution.sources.rate,
            LimitSource::Policy(_) | LimitSource::Default | LimitSource::Caller
        )
        .then_some(resolution.rate)
        .flatten();
        own.or(owner_rate).is_some()
    };
    governance::rearm(&RearmInput {
        arms: level_arms(&facts.record, resolution),
        action: level_action(&facts.record, resolution, &facts.run_limits),
        priced,
        totals: facts.totals,
        latched: facts.latched.clone(),
    })
    .fired
}

/// The action a Run's own level executes (the pipeline's rule, as the
/// `budget set` plan applies it): the process-owning Run's effective
/// action; a child's Policy- or default-sourced action after its depth
/// fallback, else its own — `warn` when its depth cannot execute it.
fn level_action(
    record: &RunRecord,
    resolution: &PolicyResolution,
    limits: &RunLimits,
) -> BreachAction {
    if record.process_owner
        || matches!(
            resolution.sources.breach_action,
            LimitSource::Policy(_) | LimitSource::Default
        )
    {
        return resolution.effective_action;
    }
    let action = if resolution.sources.breach_action == LimitSource::Caller {
        resolution.action
    } else {
        limits.action()
    };
    if ops::action_refusal(action, record.control_depth, record.wire_path).is_some() {
        BreachAction::Warn
    } else {
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::budget::BreachScope;
    use crate::domain::event::BreachDimension;
    use crate::domain::governance::LatchKey;
    use crate::domain::runs::ControlDepth;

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
            instance: "capped".to_string(),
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
}
