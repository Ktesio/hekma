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
        // This assumes the write handles the owner before its child: it
        // visits Runs in run-id order, and a ULID minted later sorts later,
        // so only a child minted in the same millisecond as its owner with
        // a smaller id would see the owner's previous Rate in the write.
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
#[path = "policy_breach_plan_tests.rs"]
mod tests;
