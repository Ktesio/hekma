//! The insight reads on the facade (since 0.13.0): verb availability and dry
//! runs, burn rates, breach times, Run ids by suffix, the calls summary, an
//! agent's usage over a period and `explain`. Each is read-only and works on
//! a read-only engine (`hekma` reads them with no Service Host). Shapes and
//! arithmetic live in [`crate::domain::insight`].

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::domain::calls::CallError;
use crate::domain::insight::{
    limit_config_key, normalize_run_suffix, parse_bound, planned_status, project, raise_command,
    rate_of, source_name, source_of, CallsGroup, CallsSummary, CallsSummaryQuery, Cause,
    ExplainSubject, Explanation, LatchedSince, Remedy, RunRate, RunSuffixMatches, RunVerbKind,
    RunVerbs, UsagePeriod, VerbAvailability, VerbPlan, VerbTarget, RATE_WINDOW_SECS,
    RUN_SUFFIX_MAX_MATCHES, RUN_VERB_KINDS,
};
use crate::domain::{
    DispositionVerb, InstanceName, Micros, Registry, RunError, RunId, RunRecord, RunStatus,
    RunSummary,
};
use crate::ports::{RunRecords as _, RunStore as _, StateStore as _, StoreError};

use super::{plan_run_verb_in, Blocking, Engine};

/// The hold-family verb a [`RunVerbKind`] is, when it is one. A reroute is
/// planned apart ([`Registry::plan_reroute_unrouted`]): as a reroute ON, the
/// verb that needs a call to act on, with its route checked when it acts.
fn disposition_of(verb: RunVerbKind) -> Option<DispositionVerb> {
    match verb {
        RunVerbKind::Hold => Some(DispositionVerb::Hold),
        RunVerbKind::Release => Some(DispositionVerb::Release),
        RunVerbKind::Reject => Some(DispositionVerb::Reject),
        _ => None,
    }
}

/// `close`'s own refusals, as `close` answers them: a Run that owns a
/// process is stopped through its agent; an ended Run has nothing left to
/// end (the act itself is idempotent, so it is listed as unavailable here
/// rather than offered).
fn plan_close(record: &RunRecord) -> Result<(), RunError> {
    if record.is_ended() {
        return Err(RunError::RunEnded {
            run_id: record.run_id.as_str().to_string(),
        });
    }
    if record.process_owner {
        return Err(RunError::OwnsProcess {
            run_id: record.run_id.as_str().to_string(),
            instance: record.instance.clone().unwrap_or_default(),
        });
    }
    Ok(())
}

/// Plan one verb on one Run with the planner its act uses: the Run's record
/// and the qualifier, or the refusal the act would answer.
fn plan_with_registry(
    registry: &Registry,
    run_id: &RunId,
    verb: RunVerbKind,
) -> Result<(RunRecord, Option<String>), RunError> {
    if let Some(lifecycle) = verb.lifecycle() {
        return plan_run_verb_in(registry, run_id, lifecycle).map(|record| (record, None));
    }
    if verb == RunVerbKind::Reroute {
        return registry.plan_reroute_unrouted(run_id);
    }
    if let Some(disposition) = disposition_of(verb) {
        return registry.plan_disposition(run_id, &disposition);
    }
    let record = registry
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    plan_close(&record)?;
    Ok((record, None))
}

/// Every verb's availability on one Run: `Err` only for a Run that does not
/// exist, or a store failure (never a refusal).
fn verbs_with_registry(registry: &Registry, run_id: &RunId) -> Result<RunVerbs, RunError> {
    registry
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    let mut verbs = RunVerbs::new();
    for &verb in RUN_VERB_KINDS {
        let availability = match plan_with_registry(registry, run_id, verb) {
            Ok(_) => VerbAvailability::available(),
            Err(RunError::Store(err)) => return Err(RunError::Store(err)),
            Err(refusal) => VerbAvailability::refused(&refusal),
        };
        verbs.insert(verb.as_str().to_string(), availability);
    }
    Ok(verbs)
}

/// The Runs a verb on `record` reaches: the Run, then every open Run beneath
/// it, oldest first.
fn affected(registry: &Registry, record: &RunRecord) -> Result<Vec<String>, RunError> {
    let mut runs = vec![record.run_id.as_str().to_string()];
    if record.is_ended() {
        return Ok(runs);
    }
    let beneath = registry
        .store
        .snapshot(|store| store.open_descendant_runs(&record.run_id))?;
    runs.extend(
        beneath
            .into_iter()
            .map(|run| run.run_id.as_str().to_string()),
    );
    Ok(runs)
}

/// The dry run of `verb` on `run_id`.
fn plan_verb_with_registry(
    registry: &Registry,
    run_id: &RunId,
    verb: RunVerbKind,
) -> Result<VerbPlan, RunError> {
    let (record, qualifier) = plan_with_registry(registry, run_id, verb)?;
    let mut reasons: Vec<String> = qualifier.into_iter().collect();
    let (would, acts_on, agent) = match verb.lifecycle() {
        Some(lifecycle) => match crate::domain::disposition_for(lifecycle, &record) {
            Some(disposition) => {
                if disposition == DispositionVerb::Release {
                    if let Some(still) = registry.disposition_qualifier(run_id, &disposition)? {
                        reasons.push(still);
                    }
                }
                reasons.push(format!(
                    "on this Run, {} acts on its model calls at the metering proxy; calls \
                     already sent complete and are billed",
                    verb.as_str()
                ));
                (disposition.as_str().to_string(), VerbTarget::Calls, None)
            }
            None => (
                verb.as_str().to_string(),
                VerbTarget::Process,
                record.instance.clone(),
            ),
        },
        None if verb == RunVerbKind::Close => (verb.as_str().to_string(), VerbTarget::Run, None),
        None => (verb.as_str().to_string(), VerbTarget::Calls, None),
    };
    let affected_runs = affected(registry, &record)?;
    if acts_on == VerbTarget::Process {
        if let Some(agent) = &agent {
            reasons.push(format!(
                "{} acts on agent `{agent}`'s process: {} Run{} of that agent",
                verb.as_str(),
                affected_runs.len(),
                if affected_runs.len() == 1 { "" } else { "s" }
            ));
        }
    } else if affected_runs.len() > 1 {
        reasons.push(format!(
            "{} reaches every open Run beneath this one: {} Runs in all",
            verb.as_str(),
            affected_runs.len()
        ));
    }
    Ok(VerbPlan {
        run_id: record.run_id.as_str().to_string(),
        verb,
        would,
        acts_on,
        agent,
        from: record.status,
        to: planned_status(verb, record.status),
        reasons,
        affected_runs,
    })
}

/// The latches of one Run with the time each latched.
fn latched_with_registry(
    registry: &Registry,
    run_id: &RunId,
) -> Result<Vec<LatchedSince>, RunError> {
    registry.store.snapshot(|store| {
        if store.run_record(run_id)?.is_none() {
            return Ok(Err(RunError::NotFound {
                run_id: run_id.as_str().to_string(),
            }));
        }
        let times = store.latch_times(run_id)?;
        let mut latched: Vec<LatchedSince> = store
            .latches(run_id)?
            .into_iter()
            .map(|(key, action)| LatchedSince {
                dimension: key.dimension,
                scope: key.scope,
                action,
                since: times
                    .get(&(
                        key.dimension.as_str().to_string(),
                        key.scope.as_str().to_string(),
                        action.as_str().to_string(),
                    ))
                    .cloned()
                    .unwrap_or_default(),
            })
            .collect();
        latched.sort_by(|a, b| a.since.cmp(&b.since));
        Ok(Ok(latched))
    })?
}

/// The listing rows of `run_ids` that exist (labels, usage, latches and
/// budget headroom, as `hekma ps` reads them).
fn summaries_of(registry: &Registry, run_ids: &[RunId]) -> Result<Vec<RunSummary>, StoreError> {
    registry.store.snapshot(|store| {
        let mut records = Vec::with_capacity(run_ids.len());
        for run_id in run_ids {
            if let Some(record) = store.run_record(run_id)? {
                records.push(record);
            }
        }
        let legacy = store.legacy_run().ok().flatten();
        crate::domain::runs::listing::assemble(store, records, legacy, &registry.leases)
    })
}

/// The burn rate of each Run in `run_ids` over the trailing window, from
/// the ledger rows committed in it (each Run's own rows and every Run's
/// beneath it), projected to its tightest token limit.
fn rates_with_registry(
    registry: &Registry,
    run_ids: &[String],
    now_secs: u64,
) -> Result<BTreeMap<String, Option<RunRate>>, StoreError> {
    let wanted: std::collections::HashSet<&str> = run_ids.iter().map(String::as_str).collect();
    let cutoff = now_secs.saturating_sub(RATE_WINDOW_SECS);
    let mut sums: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    registry.store.snapshot(|store| {
        let (rows, _cut) = store.recent_usage(cutoff)?;
        // Each distinct Run's chain, read once.
        let mut chains: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (run_id, tokens) in rows {
            if !chains.contains_key(&run_id) {
                let chain = store
                    .run_chain(&RunId::from_wire(run_id.clone()))?
                    .into_iter()
                    .map(|record| record.run_id.as_str().to_string())
                    .collect::<Vec<_>>();
                // A row whose Run is gone still counts for itself.
                let chain = if chain.is_empty() {
                    vec![run_id.clone()]
                } else {
                    chain
                };
                chains.insert(run_id.clone(), chain);
            }
            for ancestor in &chains[&run_id] {
                if wanted.contains(ancestor.as_str()) {
                    let entry = sums.entry(ancestor.clone()).or_insert((0, 0));
                    entry.0 += 1;
                    entry.1 = entry.1.saturating_add(tokens);
                }
            }
        }
        Ok(())
    })?;
    let ids: Vec<RunId> = run_ids.iter().map(RunId::from_wire).collect();
    let budgets: BTreeMap<String, crate::domain::BudgetView> = summaries_of(registry, &ids)?
        .into_iter()
        .filter_map(|summary| {
            summary
                .budget
                .map(|budget| (summary.record.run_id.as_str().to_string(), budget.view))
        })
        .collect();
    Ok(run_ids
        .iter()
        .map(|run_id| {
            let (samples, tokens) = sums.get(run_id).copied().unwrap_or((0, 0));
            let rate = rate_of(samples, tokens, RATE_WINDOW_SECS).map(|mut rate| {
                rate.projection = budgets
                    .get(run_id)
                    .and_then(|budget| project(&rate, budget));
                rate
            });
            (run_id.clone(), rate)
        })
        .collect())
}

/// Sort a summary's groups: most calls first, then by key (no key last).
fn sort_groups(groups: &mut [CallsGroup]) {
    groups.sort_by(|a, b| {
        b.calls.cmp(&a.calls).then_with(|| match (&a.key, &b.key) {
            (Some(a), Some(b)) => a.cmp(b),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
    });
}

/// The summary's totals: every group summed.
fn totals_of(groups: &[CallsGroup]) -> CallsGroup {
    let mut totals = CallsGroup::default();
    for group in groups {
        totals.calls += group.calls;
        totals.problems += group.problems;
        totals.tokens.input = totals.tokens.input.saturating_add(group.tokens.input);
        totals.tokens.output = totals.tokens.output.saturating_add(group.tokens.output);
        totals.tokens.cached = totals.tokens.cached.saturating_add(group.tokens.cached);
        totals.unknown_token_calls += group.unknown_token_calls;
        totals.unpriced_calls += group.unpriced_calls;
        if let Some(cost) = &group.cost {
            totals.add_cost(Some(cost.micros));
        }
    }
    totals
}

/// The explanation of one Run's listing row (`agent` names its agent when
/// the target was one).
fn explain_summary(
    registry: &Registry,
    summary: &RunSummary,
    agent: Option<&str>,
) -> Result<(Vec<Cause>, Vec<Remedy>), RunError> {
    let record = &summary.record;
    let run_id = record.run_id.as_str();
    let mut causes = Vec::new();
    let mut remedies = Vec::new();
    let latched = latched_with_registry(registry, &record.run_id)?;
    for latch in &latched {
        let source = summary
            .budget
            .as_ref()
            .map(|budget| source_of(&budget.sources, latch.dimension, latch.scope));
        causes.push(Cause {
            kind: "breach".to_string(),
            detail: format!(
                "the {} {} limit was crossed; its breach action is {}",
                latch.scope.as_str(),
                latch.dimension.as_str(),
                latch.action.as_str()
            ),
            config_key: Some(limit_config_key(latch.dimension, latch.scope).to_string()),
            source: source.map(source_name),
            since: (!latch.since.is_empty()).then(|| latch.since.clone()),
        });
        remedies.push(Remedy {
            action: "raise".to_string(),
            command: raise_command(
                source,
                latch.dimension,
                latch.scope,
                run_id,
                record.instance.as_deref().filter(|_| record.process_owner),
            ),
            available: !record.is_ended(),
            reason: record.is_ended().then(|| "the Run has ended".to_string()),
        });
    }
    for disposition in &summary.dispositions {
        let (kind, detail) = if disposition == "hold" {
            (
                "hold",
                "an Operator hold parks its model calls at the metering proxy".to_string(),
            )
        } else if disposition == "reject" {
            (
                "reject",
                "an Operator reject refuses its model calls at the metering proxy".to_string(),
            )
        } else {
            (
                "reroute",
                format!("its model calls are sent elsewhere ({disposition})"),
            )
        };
        causes.push(Cause {
            kind: kind.to_string(),
            detail,
            config_key: None,
            source: None,
            since: None,
        });
    }
    let own_hold = summary.dispositions.iter().any(|d| d == "hold");
    if record.status == RunStatus::Held && !own_hold {
        if record.process_owner {
            causes.push(Cause {
                kind: "paused".to_string(),
                detail: match &record.instance {
                    Some(name) => format!("its agent `{name}` is paused"),
                    None => "its agent is paused".to_string(),
                },
                config_key: None,
                source: None,
                since: Some(record.updated_at.clone()),
            });
        } else if let Some(holder) = registry.held_ancestor(record)? {
            causes.push(Cause {
                kind: "held-by-parent".to_string(),
                detail: format!(
                    "it is held because the Run above it, `{}`, is held",
                    holder.run_id.as_str()
                ),
                config_key: None,
                source: None,
                since: Some(holder.updated_at.clone()),
            });
        }
    }
    for anomaly in &record.anomalies {
        if *anomaly == crate::domain::Anomaly::Breach && !latched.is_empty() {
            continue;
        }
        causes.push(Cause {
            kind: "anomaly".to_string(),
            detail: format!("the `{}` anomaly is set on the Run", anomaly.as_str()),
            config_key: None,
            source: None,
            since: None,
        });
    }
    if record.is_ended() {
        causes.push(Cause {
            kind: "ended".to_string(),
            detail: match &record.end_cause {
                Some(cause) => format!("the Run ended ({cause})"),
                None => "the Run ended".to_string(),
            },
            config_key: None,
            source: None,
            since: record.ended_at.clone(),
        });
        if let (true, Some(name)) = (record.process_owner, record.instance.as_deref()) {
            remedies.push(Remedy {
                action: "start".to_string(),
                command: format!("hekma agent start {name}"),
                available: true,
                reason: None,
            });
        }
    }
    if record.status == RunStatus::Held {
        let verbs = verbs_with_registry(registry, &record.run_id)?;
        let target = agent
            .map(str::to_string)
            .or_else(|| record.instance.clone().filter(|_| record.process_owner))
            .unwrap_or_else(|| run_id.to_string());
        for (verb, command) in [
            ("resume", format!("hekma agent resume {target}")),
            ("release", format!("hekma release {run_id}")),
        ] {
            if let Some(availability) = verbs.get(verb) {
                remedies.push(Remedy {
                    action: verb.to_string(),
                    command,
                    available: availability.available,
                    reason: availability.reason.clone(),
                });
            }
        }
    }
    remedies.sort_by_key(|remedy| !remedy.available);
    Ok((causes, remedies))
}

/// Explain `target`: a Run id (`run_…`, or a legacy `run-…`), else an agent.
fn explain_with_registry(
    registry: &Registry,
    target: &str,
    fleet: Option<crate::domain::FleetEntry>,
) -> Result<Explanation, RunError> {
    let is_run = target.starts_with("run_") || target.starts_with("run-");
    if is_run {
        let run_id = RunId::from_wire(target);
        let summary = summaries_of(registry, std::slice::from_ref(&run_id))?
            .into_iter()
            .next()
            .ok_or_else(|| RunError::NotFound {
                run_id: target.to_string(),
            })?;
        let (causes, remedies) = explain_summary(registry, &summary, None)?;
        let record = &summary.record;
        return Ok(Explanation {
            target: target.to_string(),
            subject: ExplainSubject::Run,
            run_id: Some(record.run_id.as_str().to_string()),
            state: record.status.as_str().to_string(),
            since: record
                .ended_at
                .clone()
                .or_else(|| Some(record.updated_at.clone())),
            causes,
            remedies,
        });
    }
    let name = InstanceName::new(target).map_err(|err| RunError::Invalid {
        field: "target".to_string(),
        reason: err.to_string(),
    })?;
    let (entry, open) = registry
        .store
        .snapshot(|store| {
            let Some(instance) = store.get_instance(&name)? else {
                return Ok(None);
            };
            Ok(Some((instance, store.open_process_run(&name)?)))
        })?
        .ok_or_else(|| RunError::InstanceNotFound {
            instance: target.to_string(),
        })?;
    let state = fleet.as_ref().map(|row| row.state).unwrap_or(entry.state);
    let mut causes = Vec::new();
    let mut remedies = Vec::new();
    let mut since = None;
    let mut run_id = None;
    if let Some(cause) = fleet.as_ref().and_then(|row| row.failed_cause.clone()) {
        causes.push(Cause {
            kind: "failed".to_string(),
            detail: cause,
            config_key: None,
            source: None,
            since: None,
        });
    }
    if let Some(record) = open {
        let summary = summaries_of(registry, std::slice::from_ref(&record.run_id))?
            .into_iter()
            .next();
        if let Some(summary) = summary {
            let (run_causes, run_remedies) = explain_summary(registry, &summary, Some(target))?;
            causes.extend(run_causes);
            remedies.extend(run_remedies);
            since = Some(summary.record.updated_at.clone());
            run_id = Some(summary.record.run_id.as_str().to_string());
        }
    }
    if matches!(
        state,
        crate::domain::LifecycleState::Failed
            | crate::domain::LifecycleState::Stopped
            | crate::domain::LifecycleState::Registered
    ) {
        remedies.push(Remedy {
            action: "start".to_string(),
            command: format!("hekma agent start {target}"),
            available: true,
            reason: None,
        });
    }
    remedies.sort_by_key(|remedy| !remedy.available);
    Ok(Explanation {
        target: target.to_string(),
        subject: ExplainSubject::Agent,
        run_id,
        state: state.as_str().to_string(),
        since,
        causes,
        remedies,
    })
}

impl Engine {
    /// Every verb's availability on Run `run_id` (since 0.13.0): for each of
    /// `pause`, `hold`, `stop`, `resume`, `drain`, `release`, `reject`,
    /// `reroute` and `close`, whether its planner accepts it now, and the
    /// refusal (code and sentence) the verb would answer when not. The same
    /// planners the verbs act through, so a refusal here is the act's own
    /// `409`. An act can still meet a refusal the plan cannot see (a
    /// capability, a race). Unknown Run: [`RunError::NotFound`].
    pub async fn run_verbs(&self, run_id: &str) -> Result<RunVerbs, RunError> {
        let inner = Arc::clone(&self.inner);
        let run_id = RunId::from_wire(run_id);
        self.run_blocking(move || {
            let registry = inner.registry.critical();
            verbs_with_registry(&registry, &run_id)
        })
        .await
    }

    /// The dry run of `verb` on Run `run_id` (since 0.13.0): what the act
    /// would do (`would`, what it acts on, the agent), the Run's status now
    /// and after, the qualifying sentences, and every Run the act reaches
    /// (the blast radius). A verb the act would refuse answers that refusal.
    /// Reads only.
    pub async fn plan_verb(&self, run_id: &str, verb: RunVerbKind) -> Result<VerbPlan, RunError> {
        let inner = Arc::clone(&self.inner);
        let run_id = RunId::from_wire(run_id);
        self.run_blocking(move || {
            let registry = inner.registry.critical();
            plan_verb_with_registry(&registry, &run_id, verb)
        })
        .await
    }

    /// The burn rate of each Run in `run_ids` (since 0.13.0): tokens per
    /// second over the trailing [`RATE_WINDOW_SECS`], from the Usage
    /// Ledger's commit times (each Run's own rows and every Run's beneath
    /// it), with the time to its tightest token limit. `None` for a Run with
    /// fewer than two ledger rows in the window (or no such Run).
    pub async fn run_rates(
        &self,
        run_ids: &[String],
    ) -> Result<BTreeMap<String, Option<RunRate>>, RunError> {
        let inner = Arc::clone(&self.inner);
        let run_ids = run_ids.to_vec();
        let now = crate::time::now_unix_secs();
        self.run_blocking(move || {
            inner
                .registry
                .gate(|registry| rates_with_registry(registry, &run_ids, now))
                .map_err(RunError::Store)
        })
        .await
    }

    /// The breaches latched on Run `run_id` with the time each latched
    /// (since 0.13.0), oldest first. The listing's `latched[]` carries no
    /// time; this does. Unknown Run: [`RunError::NotFound`].
    pub async fn latched_since(&self, run_id: &str) -> Result<Vec<LatchedSince>, RunError> {
        let inner = Arc::clone(&self.inner);
        let run_id = RunId::from_wire(run_id);
        self.run_blocking(move || {
            inner
                .registry
                .gate(|registry| latched_with_registry(registry, &run_id))
        })
        .await
    }

    /// The Runs whose id ends in `suffix` (since 0.13.0): the random end of
    /// the ULID, 6 to 26 characters, any case. Every match is listed (newest
    /// first, at most [`RUN_SUFFIX_MAX_MATCHES`]); `unique` says whether
    /// exactly one Run matched. A malformed suffix is [`RunError::Invalid`].
    pub async fn resolve_run_suffix(&self, suffix: &str) -> Result<RunSuffixMatches, RunError> {
        let suffix = normalize_run_suffix(suffix)?;
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || {
            let mut matches = inner.registry.gate(|registry| {
                registry
                    .store
                    .snapshot(|store| store.runs_with_suffix(&suffix, RUN_SUFFIX_MAX_MATCHES))
            })?;
            let truncated = matches.len() > RUN_SUFFIX_MAX_MATCHES;
            matches.truncate(RUN_SUFFIX_MAX_MATCHES);
            Ok(RunSuffixMatches {
                unique: matches.len() == 1,
                suffix,
                matches,
                truncated,
            })
        })
        .await
    }

    /// The per-call records summed by model, Run, binding or UTC day (since
    /// 0.13.0), over the half-open call-start window and the Run and binding
    /// filters. Each group counts its calls and problems, sums the known
    /// token counts, and carries the estimated cost of its priced calls
    /// (micro-dollars, priced from the Rate stored on each call's ledger
    /// row; `null` when none was priced). The walk is lock-free over the
    /// calls files, stops at
    /// [`CALLS_SUMMARY_SCAN_BUDGET`](crate::domain::insight::CALLS_SUMMARY_SCAN_BUDGET)
    /// records and says so; unreadable files are named.
    pub async fn calls_summary(&self, query: CallsSummaryQuery) -> Result<CallsSummary, CallError> {
        let dir = self.inner.calls_dir.clone();
        let inner = Arc::clone(&self.inner);
        self.run_blocking(move || {
            let scan = crate::store::calls_summary::scan(&dir, &query)?;
            let from_secs = query
                .from
                .as_deref()
                .and_then(crate::time::parse_rfc3339)
                .map(|(secs, _)| secs.saturating_sub(3600));
            let mut groups = scan.groups;
            if !scan.keys.is_empty() {
                let costs = inner
                    .registry
                    .gate(|registry| registry.store.snapshot(|store| store.call_costs(from_secs)))
                    .map_err(|err| CallError::Unavailable {
                        detail: format!("the Usage Ledger could not be read ({err})"),
                    })?;
                for (call_id, key) in &scan.keys {
                    if let (Some(cost), Some(group)) = (costs.get(call_id), groups.get_mut(key)) {
                        group.add_cost(*cost);
                    }
                }
            }
            let mut groups: Vec<CallsGroup> = groups.into_values().collect();
            sort_groups(&mut groups);
            let totals = totals_of(&groups);
            Ok(CallsSummary {
                by: query.by,
                from: query.from,
                to: query.to,
                groups,
                totals,
                scan_limited: scan.scan_limited,
                skipped_files: scan.skipped_files,
            })
        })
        .await
    }

    /// Agent `instance`'s usage over `[from, to)` (since 0.13.0): the Usage
    /// Ledger rows committed inside it, summed, with the estimated cost of
    /// the priced rows. What a self-reported agent spent since a time (its
    /// Fleet usage is cumulative and per Run only). `from`/`to` are RFC
    /// 3339; a bad one, or a `to` at or before `from`, is
    /// [`RunError::Invalid`]; an unknown agent [`RunError::InstanceNotFound`].
    pub async fn usage_for_period(
        &self,
        instance: &str,
        from: &str,
        to: Option<&str>,
    ) -> Result<UsagePeriod, RunError> {
        let from_secs = parse_bound("from", from)?;
        let to_secs = to.map(|raw| parse_bound("to", raw)).transpose()?;
        if to_secs.is_some_and(|to| to <= from_secs) {
            return Err(RunError::Invalid {
                field: "to".to_string(),
                reason: "`to` must be after `from`".to_string(),
            });
        }
        let name = InstanceName::new(instance).map_err(|err| RunError::Invalid {
            field: "instance".to_string(),
            reason: err.to_string(),
        })?;
        let inner = Arc::clone(&self.inner);
        let (instance, from, to) = (
            instance.to_string(),
            from.to_string(),
            to.map(str::to_string),
        );
        self.run_blocking(move || {
            let rows = inner
                .registry
                .gate(|registry| {
                    registry
                        .store
                        .snapshot(|store| store.instance_usage_between(&name, from_secs, to_secs))
                })?
                .ok_or_else(|| RunError::InstanceNotFound {
                    instance: instance.clone(),
                })?;
            let mut period = UsagePeriod {
                instance,
                from,
                to,
                events: 0,
                input_tokens: 0,
                output_tokens: 0,
                cached_tokens: Some(0),
                cost_micros: None,
                estimate_label: None,
                unpriced_events: 0,
            };
            for row in rows {
                period.events += 1;
                period.input_tokens = period.input_tokens.saturating_add(row.input);
                period.output_tokens = period.output_tokens.saturating_add(row.output);
                period.cached_tokens = match (period.cached_tokens, row.cached) {
                    (Some(total), Some(cached)) => Some(total.saturating_add(cached)),
                    _ => None,
                };
                match row.cost() {
                    Some(cost) => {
                        period.cost_micros = Some(
                            period
                                .cost_micros
                                .unwrap_or(Micros::ZERO)
                                .saturating_add(cost),
                        );
                        period.estimate_label = Some(crate::domain::EstimateLabel::Estimated);
                    }
                    None => period.unpriced_events += 1,
                }
            }
            Ok(period)
        })
        .await
    }

    /// Why `target` (an agent name, or a Run id) is in its state, and what
    /// undoes it (since 0.13.0): the state word and since when, the causes
    /// (a breach names the config key that sets the crossed limit and where
    /// the limit came from; a hold, a paused agent, a held parent, an end,
    /// an anomaly), and the remedies, each with the command that does it
    /// and, for a verb, whether its planner accepts it now. Reads only.
    pub async fn explain(&self, target: &str) -> Result<Explanation, RunError> {
        // An agent's Fleet row (its state and failure cause) is read first,
        // through the same read `hekma agent show` uses.
        let fleet = if target.starts_with("run_") || target.starts_with("run-") {
            None
        } else {
            self.fleet_entry(target).await.ok()
        };
        let inner = Arc::clone(&self.inner);
        let target = target.to_string();
        self.run_blocking(move || {
            let registry = inner.registry.critical();
            explain_with_registry(&registry, &target, fleet)
        })
        .await
    }
}

impl Blocking<'_> {
    /// Blocking [`Engine::run_verbs`].
    pub fn run_verbs(&self, run_id: &str) -> Result<RunVerbs, RunError> {
        self.engine.rt.block_on(self.engine.run_verbs(run_id))
    }

    /// Blocking [`Engine::plan_verb`].
    pub fn plan_verb(&self, run_id: &str, verb: RunVerbKind) -> Result<VerbPlan, RunError> {
        self.engine.rt.block_on(self.engine.plan_verb(run_id, verb))
    }

    /// Blocking [`Engine::run_rates`].
    pub fn run_rates(
        &self,
        run_ids: &[String],
    ) -> Result<BTreeMap<String, Option<RunRate>>, RunError> {
        self.engine.rt.block_on(self.engine.run_rates(run_ids))
    }

    /// Blocking [`Engine::latched_since`].
    pub fn latched_since(&self, run_id: &str) -> Result<Vec<LatchedSince>, RunError> {
        self.engine.rt.block_on(self.engine.latched_since(run_id))
    }

    /// Blocking [`Engine::resolve_run_suffix`].
    pub fn resolve_run_suffix(&self, suffix: &str) -> Result<RunSuffixMatches, RunError> {
        self.engine
            .rt
            .block_on(self.engine.resolve_run_suffix(suffix))
    }

    /// Blocking [`Engine::calls_summary`].
    pub fn calls_summary(&self, query: CallsSummaryQuery) -> Result<CallsSummary, CallError> {
        self.engine.rt.block_on(self.engine.calls_summary(query))
    }

    /// Blocking [`Engine::usage_for_period`].
    pub fn usage_for_period(
        &self,
        instance: &str,
        from: &str,
        to: Option<&str>,
    ) -> Result<UsagePeriod, RunError> {
        self.engine
            .rt
            .block_on(self.engine.usage_for_period(instance, from, to))
    }

    /// Blocking [`Engine::explain`].
    pub fn explain(&self, target: &str) -> Result<Explanation, RunError> {
        self.engine.rt.block_on(self.engine.explain(target))
    }
}

#[cfg(test)]
#[path = "insight_tests.rs"]
mod tests;
