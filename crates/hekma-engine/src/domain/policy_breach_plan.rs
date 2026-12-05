//! What a Policy create or change would breach AT ONCE (the CLI's
//! confirmation reads it before the write; ruling dec-svksnr).
//!
//! A Policy write re-resolves every matched open Run and fires a breach
//! where a lowered ceiling now sits at or below the Run's usage. The write's
//! own dry run ([`crate::PolicyOutcome`]) counts the matched Runs; this plan
//! names the ones that would breach, each with what would fire. It reads
//! only, and it applies the same rule the `budget set` dry run plans with:
//! [`governance::rearm`] over the Run's own level, against its committed
//! totals and its latches, under the resolution the planned Policy set
//! produces. Like the write itself today, it breach-checks only Runs that
//! belong to an agent, and skips an agent whose configuration cannot be
//! read. It cannot know which engine supervises an agent, so it plans as
//! if the write's engine does (the local Service Host supervises the
//! agents it started); a write by an engine that does not leaves the
//! breach to the supervising engine's next evaluation.

use serde::{Deserialize, Serialize};

use crate::domain::budget::BreachAction;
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
}

impl Registry {
    /// Plan which open Runs `change` would breach at once (reads only).
    /// The change is validated and merged exactly as the write's dry run
    /// does it, so a refused change is refused here too.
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
        let prior_selector = existing
            .as_ref()
            .filter(|prior| prior.name == record.name)
            .and_then(|prior| prior.selector.clone());
        let (set, _degraded) = self.policies.current_or_last_good();
        let mut policies = set.as_ref().clone();
        match policies
            .iter()
            .position(|policy| policy.name == record.name)
        {
            Some(at) => policies[at] = record.clone(),
            None => policies.push(record.clone()),
        }
        policies.sort_by(|a, b| a.name.cmp(&b.name));

        let facts = self
            .store
            .snapshot(|store| matched_facts(store, &record, prior_selector.as_ref()))
            .map_err(RunError::Store)?;
        let mut plan = Vec::new();
        for facts in facts {
            // An agent whose configuration cannot be read is skipped, as the
            // write skips it (resolving it as "nothing set" would let a
            // Policy fill a limit the agent set itself).
            let Ok(inputs) = self.try_resolve_inputs_for(&facts.instance) else {
                continue;
            };
            let fired = planned_fired(&facts, inputs, &policies);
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

/// The open Runs the write re-resolves (every open Run for `default`, else
/// the old and new Selectors' bound-label matches) that belong to an agent,
/// with the facts the plan needs.
fn matched_facts(
    store: &crate::store::SqliteStore,
    record: &PolicyRecord,
    prior_selector: Option<&Selector>,
) -> Result<Vec<RunFacts>, StoreError> {
    let mut runs: Vec<RunRecord> = Vec::new();
    if record.is_default() {
        runs = store.open_runs()?;
    } else {
        let selectors: Vec<&Selector> = prior_selector
            .into_iter()
            .chain(record.selector.as_ref())
            .collect();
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
        let labels = store
            .run_labels(&run.run_id)?
            .iter()
            .filter(|label| label.is_bound())
            .map(|label| (label.key.clone(), label.value.clone()))
            .collect();
        let totals = level_totals(store, &name, &run).map_err(|err| match err {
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
        });
    }
    Ok(facts)
}

/// What the write would fire on one Run under the planned set.
fn planned_fired(
    facts: &RunFacts,
    inputs: ResolveInputs,
    policies: &[PolicyRecord],
) -> Vec<GovernanceDecision> {
    let resolution = policy::resolve(&policy::ResolutionInput {
        depth: facts.record.control_depth,
        wire_path: facts.record.wire_path,
        bound_labels: facts.labels.clone(),
        run_limits: facts.run_limits,
        inputs,
        caller_limits: policy::caller_policy_limits(&facts.caller_limits),
        kept_on_pause: facts.kept_on_pause,
        policies: policies.to_vec(),
    });
    governance::rearm(&RearmInput {
        arms: level_arms(&facts.record, &resolution),
        action: level_action(&facts.record, &resolution, &facts.run_limits),
        priced: resolution.rate.is_some(),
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
        }
    }

    fn set(policy: PolicyRecord) -> Vec<PolicyRecord> {
        vec![PolicyRecord::default_policy(), policy]
    }

    #[test]
    fn a_policy_ceiling_lowered_to_or_below_the_usage_fires_under_its_action() {
        // Cites int-9er2nz#ac5
        let fired = planned_fired(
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
        let fired = planned_fired(
            &facts(300, Vec::new()),
            ResolveInputs::default(),
            &set(policy_with(300, BreachAction::Warn)),
        );
        assert_eq!(fired.len(), 1, "{fired:?}");
    }

    #[test]
    fn a_ceiling_above_the_usage_or_one_already_latched_fires_nothing() {
        // Cites int-9er2nz#ac3
        let fired = planned_fired(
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
        let fired = planned_fired(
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
        let fired = planned_fired(
            &facts(300, Vec::new()),
            inputs,
            &set(policy_with(100, BreachAction::Warn)),
        );
        assert!(fired.is_empty(), "{fired:?}");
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
