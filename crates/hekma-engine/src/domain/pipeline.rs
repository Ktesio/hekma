//! The AD-7 pipeline as store-writer jobs (story 21-1, spine AD-27).
//!
//! AD-7 says one pipeline commits usage, evaluates budgets in the same commit
//! path and records breaches; AD-27 moves it into the store writer. These are
//! the jobs the writer runs for it. Each runs inside ONE batch SAVEPOINT, so
//! everything it writes commits together or not at all:
//!
//! * [`commit_usage`] — the usage row (dedup, launch generation), both
//!   rollups, the usage outbox row, then [`evaluate`].
//! * [`evaluate`] — read the just-committed totals from the rollups and the
//!   Run's latches, run the pure [`governance::decide`], and for each
//!   decision write the breach row, the latch row and the breach outbox row.
//!   A `block` decision's latch republishes the Run's snapshot entry, whose
//!   disposition the shared proxy reads before the caller is acked (AD-7's
//!   "`block` before the shared proxy", story 23-1).
//!
//! The evaluator's inputs (resolved budget, Rate, cap, actions)
//! travel in the job (D2: the writer reads no engine state). The caller gets
//! the committed events back in commit order and executes pause / stop through
//! the normal lifecycle before releasing its locks.

use std::collections::HashMap;
use std::sync::Arc;

use super::budget::{BreachAction, TokenBudget};
use super::bus::EngineEvent;
use super::cost::{CostCap, EstimateLabel, Micros, Rate};
use super::event::{BreachDimension, BudgetBreachEvent};
use super::governance::{self, GovernanceDecision, LatchKey};
use super::name::InstanceName;
use super::outbox::OUTBOX_MAX_BYTES;
use super::runs::RunLimits;
use super::runs::{self, ops::CommittedRunEvent, ops::RunChanges, snapshot::SnapshotPublisher};
use super::usage::{RecordOutcome, RunId, UsageEvent, UsageUpdateEvent};
use crate::ports::{FoldedRollups, OutboxAppend, Rollup, RunRecords, RunStore, StoreError};
use crate::store::WriterCtx;
use crate::time::now_rfc3339;

/// Optional in-memory hints handed from usage fold into [`evaluate_with_hints`]
/// (Phase 3B / PR 3.3) so the hot proxy/usage path reuses the already-loaded
/// Run chain, already-loaded Policy resolutions, and freshly folded rollups
/// without redundant SQLite round-trips.
#[derive(Default)]
struct EvalHints {
    chain: Option<Vec<crate::domain::RunRecord>>,
    rollups: Option<FoldedRollups>,
    resolutions: HashMap<RunId, Option<crate::domain::runs::PolicyResolution>>,
}

/// Everything [`evaluate`] needs, resolved by the caller under its locks.
#[derive(Clone, Debug)]
pub(crate) struct EvalInput {
    /// The hosting Agent Instance; `None` for a Run with no instance (a
    /// wire Run of the shared proxy, story 23-1), which has no cumulative
    /// scope and no process level.
    pub name: Option<InstanceName>,
    pub run_id: RunId,
    pub metering_source: String,
    pub token_budget: TokenBudget,
    pub token_action: BreachAction,
    pub rate: Option<Rate>,
    pub cost_cap: CostCap,
    pub cost_action: BreachAction,
    /// Whether the instance is currently supervised. An unsupervised
    /// instance commits its usage but fires nothing (the pre-21-1
    /// `apply_breach` declined the same way).
    pub supervised: bool,
    /// The Run snapshot publisher (story 21-2): a breach raises its Run's
    /// `breach` Anomaly, which republishes the Run. `None` only in writer
    /// tests that build an input by hand.
    pub runs: Option<Arc<SnapshotPublisher>>,
    /// cfg(test) seam (19-1 review round 1): fail every totals read so the
    /// degrade-to-zero path is reachable.
    #[cfg(test)]
    pub totals_fault: bool,
}

/// One breach the job committed, with the decision that fired it.
#[derive(Clone, Debug)]
pub(crate) struct CommittedBreach {
    pub event: BudgetBreachEvent,
    pub decision: GovernanceDecision,
    pub outbox: OutboxAppend,
    /// Whether the breach is the process-owning Run's (story 21-2): only
    /// those execute a process Breach Action; a child Run's breach is a
    /// `warn`.
    pub process_level: bool,
}

/// What [`evaluate`] committed, plus the totals reads that degraded to zero
/// (phrased for the caller's diagnostic surface — never silent, AI-18).
#[derive(Clone, Debug, Default)]
pub(crate) struct Evaluation {
    pub breaches: Vec<CommittedBreach>,
    pub degraded_reads: Vec<String>,
    /// The Run events the breaches caused (the `breach` Anomaly), committed
    /// after the breach rows (story 21-2).
    pub run_events: Vec<CommittedRunEvent>,
    /// The Run CHANGES the breaches caused (events + snapshot entries),
    /// returned whether or not they were committed here: a caller that
    /// folds them into its own job (the policy-change job, which passes
    /// `runs: None`) takes them through [`Evaluation::take_run_changes`]
    /// so ONE commit publishes the freshest entries in order.
    pub run_changes: RunChanges,
}

impl Evaluation {
    /// Take the run changes (clearing them here) — for the caller that
    /// commits them in its own job.
    pub(crate) fn take_run_changes(&mut self) -> RunChanges {
        std::mem::take(&mut self.run_changes)
    }
}

/// One usage event for [`commit_usage`].
#[derive(Clone, Debug)]
pub(crate) struct UsageJob {
    pub event: UsageEvent,
    pub generation: u64,
    pub eval: EvalInput,
    /// The Rate the ROW prices at when it differs from the evaluator's
    /// (story 21-3, review round 2): usage attributed to a CHILD Run
    /// prices at the child's own resolved Rate (its Policy's flat Rate),
    /// while the evaluator's Rate stays the process-owning Run's. `None`
    /// prices at `eval.rate` (the owner's own usage).
    pub row_rate: Option<Rate>,
}

/// What [`commit_usage`] committed.
#[derive(Clone, Debug)]
pub(crate) struct UsageCommit {
    /// The usage event and its outbox append, for a fresh row.
    pub update: Option<(UsageUpdateEvent, OutboxAppend)>,
    pub evaluation: Evaluation,
    /// Rich telemetry metric observations (`UsageCost`, `WindowBreach`) for
    /// OTLP export on the self-reported path (Phase 4A / AI-55 H2).
    pub metrics: Vec<super::MetricObservation>,
}

/// Commit one usage event and evaluate the budgets on the new totals.
pub(crate) fn commit_usage(
    ctx: &mut WriterCtx<'_>,
    job: UsageJob,
) -> Result<UsageCommit, StoreError> {
    let row_rate = job.row_rate.or(job.eval.rate);
    let (outcome, folded) =
        ctx.store()
            .insert_usage_with_rollups(&job.event, row_rate, job.generation)?;
    if outcome == RecordOutcome::DuplicateReplay {
        // Nothing new committed: no event, no evaluation (AC-A).
        return Ok(UsageCommit {
            update: None,
            evaluation: Evaluation::default(),
            metrics: Vec::new(),
        });
    }
    // Story 24-5: the Run's context rides the event (read in this job).
    let context = runs::RunContext::read(ctx.store(), &job.event.run_id)?;
    let update = UsageUpdateEvent::new(job.event.clone()).with_context(&context);
    let append = ctx
        .store()
        .append_outbox(&EngineEvent::UsageUpdate(update.clone()), OUTBOX_MAX_BYTES)?;
    let hints = EvalHints {
        chain: None,
        rollups: Some(folded),
        resolutions: HashMap::new(),
    };
    let mut evaluation = evaluate_with_hints(ctx, &job.eval, &hints)?;

    // Phase 4A (AI-55 C2 + C4 + H2): fold rolling UTC window & binding rollups,
    // evaluate window/binding ceilings (enforcing Block/Pause/Stop + persisting
    // BudgetBreachEvent), and emit ordinary-usage cost & window-breach metrics
    // on the self-reported path as well as the proxied path.
    let mut metrics = Vec::new();
    let row_cost = row_rate.map(|r| {
        super::cost_micros_with_cached(
            job.event.input_tokens,
            job.event.output_tokens,
            job.event.cached_tokens,
            &r,
        )
    });
    if let Some(cost) = row_cost {
        metrics.push(super::MetricObservation::UsageCost {
            run_id: job.event.run_id.as_str().to_string(),
            instance: job.event.instance.clone(),
            control_depth: context.control_depth,
            labels: context.labels.iter().cloned().collect(),
            model: None,
            cost_micros: cost,
            provenance: super::PriceProvenance::Configured,
        });
    }
    let window_obs = fold_and_evaluate_windows(
        ctx,
        &job.eval,
        &job.event.run_id,
        job.eval.name.as_ref(),
        &context,
        job.event.input_tokens,
        job.event.output_tokens,
        job.event.cached_tokens.unwrap_or(0),
        row_cost,
        &job.event.occurred_at,
        job.eval.token_action,
        job.eval.cost_action,
        job.eval.supervised,
        job.eval.runs.as_ref(),
        &mut evaluation,
    )?;
    metrics.extend(window_obs);

    Ok(UsageCommit {
        update: Some((update, append)),
        evaluation,
        metrics,
    })
}

/// Evaluate the budgets over the attributed Run's ancestor chain and commit
/// every breach that fires (see the module docs).
///
/// Story 21-2 (ancestor ceilings, AD-25): the levels run from the attributed
/// Run up to the process-owning Run. Each level decides on its OWN subtree
/// totals (the rollups fold every row into every ancestor) with its OWN
/// latches; the process-owning level carries the instance's configured
/// ceilings and the cumulative scope, a child level the ceilings set on it
/// (per-run only). [`governance::decide_chain`] is the pure core, deepest
/// level first, token before dollar within a level. A breach records on its
/// level's Run under its level's action and raises that Run's `breach`
/// Anomaly; only a process-level breach executes a process action.
///
/// Story 21-3 (review round 1): a child level's own arms come from its own
/// stored Policy resolution (`run_policy`) when one exists — a Policy whose
/// Selector matches the child Run arms ITS level, not only the process
/// level — falling back to its `run_limits` when no resolution is stored
/// yet. The resolution's per-run ceilings, Rate and (for a Policy-sourced
/// action) effective action after the depth fallback ride the level.
///
/// The latch is keyed by action (story 21-1): a `(dimension, scope)` is
/// spent for the Run only under the action that recorded it, so a breach
/// re-fires once when the configured action changes — live and after an
/// adoption alike.
///
/// The Run changes the breaches cause are returned in
/// [`Evaluation::run_changes`] AND committed here (outbox + snapshot) when
/// `input.runs` is set; a caller that folds them into its OWN job's changes
/// passes `runs: None` and commits them itself — one commit, one publish
/// order (the policy-change job's pattern).
pub(crate) fn evaluate(
    ctx: &mut WriterCtx<'_>,
    input: &EvalInput,
) -> Result<Evaluation, StoreError> {
    evaluate_with_hints(ctx, input, &EvalHints::default())
}

fn evaluate_with_hints(
    ctx: &mut WriterCtx<'_>,
    input: &EvalInput,
    hints: &EvalHints,
) -> Result<Evaluation, StoreError> {
    let mut evaluation = Evaluation::default();
    if !input.supervised {
        return Ok(evaluation);
    }
    let store = ctx.store();
    let mut levels = levels_for(store, input, hints)?;
    levels.retain(Level::is_armed);
    if levels.is_empty() {
        return Ok(evaluation);
    }
    let mut inputs = Vec::with_capacity(levels.len());
    for level in &levels {
        inputs.push(level_input(
            store,
            input,
            level,
            hints,
            &mut evaluation.degraded_reads,
        )?);
    }
    let outcomes = governance::decide_chain(&inputs);
    let now = now_rfc3339();
    let mut run_changes = RunChanges::default();
    for (level, outcome) in levels.iter().zip(outcomes) {
        for decision in outcome.decisions {
            let event = breach_event(input, &level.run_id, &decision)
                .with_context(&runs::RunContext::read(ctx.store(), &level.run_id)?);
            let key = LatchKey::new(decision.dimension, decision.scope);
            store.append_breach(&event)?;
            store.latch(&level.run_id, key, decision.action, &event.at)?;
            let outbox =
                store.append_outbox(&EngineEvent::BudgetBreach(event.clone()), OUTBOX_MAX_BYTES)?;
            evaluation.breaches.push(CommittedBreach {
                event,
                decision,
                outbox,
                process_level: level.acts,
            });
        }
        if evaluation
            .breaches
            .iter()
            .any(|breach| breach.event.run_id == level.run_id.as_str())
        {
            let changes = runs::ops::mark_breach(store, &level.run_id, &now)?;
            run_changes.events.extend(changes.events);
            run_changes.entries.extend(changes.entries);
            // Story 23-1: the entry carries the Run's disposition (its
            // `block` and latched reasons) — republish it even when the
            // `breach` Anomaly was already set, so the proxy refuses the
            // next call before this batch acks.
            if let Some(entry) = runs::ops::refreshed_entry(store, &level.run_id)? {
                run_changes.entries.push(entry);
            }
        }
    }
    evaluation.run_changes = run_changes;
    if let Some(publisher) = &input.runs {
        evaluation.run_events = runs::ops::commit(ctx, publisher, evaluation.take_run_changes())?;
    }
    Ok(evaluation)
}

/// One level of the ancestor chain.
struct Level {
    run_id: RunId,
    /// The process-owning Run (instance ceilings + the cumulative scope).
    process: bool,
    /// Whether a breach at this level may act on the process: only the
    /// instance's open process-owning Run's may. An ended owner (a Run a
    /// fresh start replaced) records its breach under its action but acts
    /// on nothing — never on the process that replaced it.
    acts: bool,
    /// A child level's own ceilings.
    limits: RunLimits,
    /// A child level's own resolution-derived per-run ceilings (story
    /// 21-3): the Policy resolution's per-run arms when a `run_policy` row
    /// exists, `None` per field otherwise.
    resolved: Option<ResolvedArms>,
    /// A child level's action (`warn` when its own cannot execute).
    child_action: BreachAction,
}

/// A child level's resolution-derived arms (story 21-3).
struct ResolvedArms {
    token_per_run: Option<u64>,
    dollar_per_run_micros: Option<u64>,
    /// The child's own Rate (a Policy flat Rate), when its resolution
    /// carries one.
    rate: Option<Rate>,
    /// The effective action for a POLICY-sourced action (the depth
    /// fallback already applied); `None` when the action is set directly
    /// (the 21-2 loud-degrade contract keeps the configured action).
    policy_action: Option<BreachAction>,
    /// A Caller's tighter action (story 21-6): set directly, so it keeps
    /// the depth check below like the Run's own action.
    caller_action: Option<BreachAction>,
}

impl Level {
    fn is_armed(&self) -> bool {
        self.process
            || self.limits.is_armed()
            || self.resolved.as_ref().is_some_and(|arms| {
                arms.token_per_run.is_some() || arms.dollar_per_run_micros.is_some()
            })
    }
}

/// The levels from the attributed Run up to its process-owning Run. A run id
/// with no Run row (a legacy id) is one process level, as before Runs.
fn levels_for<S: RunRecords + ?Sized>(
    store: &S,
    input: &EvalInput,
    hints: &EvalHints,
) -> Result<Vec<Level>, StoreError> {
    let chain = match &hints.chain {
        Some(chain) => chain.clone(),
        None => store.run_chain(&input.run_id)?,
    };
    if chain.is_empty() {
        // A run id with no Run row: one process level, as before Runs; the
        // placeholder row gives its latches their reference. An instance-
        // less id with no row governs nothing.
        let Some(name) = &input.name else {
            return Ok(Vec::new());
        };
        store.ensure_run_row(&input.run_id, name)?;
        return Ok(vec![Level {
            run_id: input.run_id.clone(),
            process: true,
            acts: true,
            limits: RunLimits::default(),
            resolved: None,
            child_action: BreachAction::Warn,
        }]);
    }
    let mut levels = Vec::with_capacity(chain.len());
    for record in chain {
        if record.process_owner {
            levels.push(Level {
                acts: !record.is_ended(),
                run_id: record.run_id,
                process: true,
                limits: RunLimits::default(),
                resolved: None,
                child_action: BreachAction::Warn,
            });
            // The process-owning Run is the top of what this process
            // governs; nothing above it applies here.
            break;
        }
        let limits = store.run_limits(&record.run_id)?;
        // Story 21-3: the child's own stored resolution arms its level —
        // a Policy matching the child Run supplies ITS ceilings, Rate and
        // (policy-sourced) effective action. Only RUN- and POLICY-sourced
        // arms ride the child level: the INSTANCE's explicit ceilings arm
        // the process level alone (the owner's resolution, in the
        // EvalInput) — a child level enforcing them too would fire the
        // instance ceiling once per level.
        // A Caller's tighter limit (story 21-6) also arms from the stored
        // resolution: it is not in the Run's own (Operator/Host) row.
        let policy_sourced = |source: &crate::domain::runs::LimitSource| {
            matches!(
                source,
                crate::domain::runs::LimitSource::Policy(_)
                    | crate::domain::runs::LimitSource::Default
                    | crate::domain::runs::LimitSource::Caller
            )
        };
        let stored_resolution = match hints.resolutions.get(&record.run_id) {
            Some(cached) => cached.clone(),
            None => store.run_policy(&record.run_id)?.map(|row| row.resolution),
        };
        let resolution = stored_resolution.map(|resolution| {
            let token_per_run = policy_sourced(&resolution.sources.tokens_per_run)
                .then_some(resolution.tokens.per_run)
                .flatten();
            let dollar_per_run_micros = policy_sourced(&resolution.sources.dollars_per_run)
                .then(|| resolution.dollars.per_run.map(|micros| micros.get() as u64))
                .flatten();
            let rate = policy_sourced(&resolution.sources.rate)
                .then_some(resolution.rate)
                .flatten();
            let action_source = &resolution.sources.breach_action;
            let caller_action = (*action_source == crate::domain::runs::LimitSource::Caller)
                .then_some(resolution.action);
            let policy_action = (caller_action.is_none() && policy_sourced(action_source))
                .then_some(resolution.effective_action);
            ResolvedArms {
                token_per_run,
                dollar_per_run_micros,
                rate,
                policy_action,
                caller_action,
            }
        });
        let action = resolution
            .as_ref()
            .and_then(|arms| arms.policy_action.or(arms.caller_action))
            .unwrap_or_else(|| limits.action());
        let child_action = if resolution
            .as_ref()
            .and_then(|arms| arms.policy_action)
            .is_some()
        {
            // A policy-sourced action already fell back at resolution.
            action
        } else if runs::ops::action_refusal(action, record.control_depth, record.wire_path)
            .is_some()
        {
            BreachAction::Warn
        } else {
            action
        };
        levels.push(Level {
            run_id: record.run_id,
            process: false,
            acts: false,
            limits,
            resolved: resolution,
            child_action,
        });
    }
    Ok(levels)
}

/// Build one level's decision input: its arms over its subtree totals and
/// its latches under its configured actions.
fn level_input(
    store: &crate::store::SqliteStore,
    input: &EvalInput,
    level: &Level,
    hints: &EvalHints,
    degraded: &mut Vec<String>,
) -> Result<governance::GovernanceInput, StoreError> {
    let (token_budget, token_action, cost_cap, cost_action) = if level.process {
        (
            input.token_budget,
            input.token_action,
            input.cost_cap,
            input.cost_action,
        )
    } else {
        let arms = level.resolved.as_ref();
        (
            TokenBudget {
                per_run: arms
                    .and_then(|arms| arms.token_per_run)
                    .or(level.limits.token_per_run),
                cumulative: None,
            },
            level.child_action,
            CostCap {
                per_run: arms
                    .and_then(|arms| arms.dollar_per_run_micros)
                    .map(|micros| Micros(micros as i64))
                    .or(level.limits.dollar_per_run_micros),
                cumulative: None,
            },
            level.child_action,
        )
    };
    // A child level's dollar arm prices through its OWN Rate when its
    // resolution carries one (a Policy flat Rate), else the instance-level
    // Rate that prices its rows.
    let rate = level
        .resolved
        .as_ref()
        .and_then(|arms| arms.rate)
        .or(input.rate);
    let token_armed = token_budget.is_set();
    let dollar_armed = rate.is_some() && cost_cap.is_set();
    let mut read = |scope: &str, result: Result<Rollup, StoreError>| match result {
        Ok(rollup) => rollup,
        Err(err) => {
            degraded.push(format!(
                "the {scope} totals read failed — enforcement degrades it to zero and decides \
                 on the degraded total (a zero ceiling still fires on it): {err}"
            ));
            Rollup::zero()
        }
    };
    // Story 23-1 (v18): the Run rollup is keyed by run id alone; the
    // cumulative scope binds an Agent Instance, so an instance-less chain
    // reads none.
    let instance_read = || match &input.name {
        Some(name) => match hints.rollups.as_ref().and_then(|f| f.instance_rollup) {
            Some(rollup) => Ok(rollup),
            None => store.instance_rollup(name),
        },
        None => Ok(Rollup::zero()),
    };
    let run_rollup_read = || match hints
        .rollups
        .as_ref()
        .and_then(|f| f.by_run.get(level.run_id.as_str()).copied())
    {
        Some(rollup) => Ok(rollup),
        None => store.run_rollup_by_id(&level.run_id),
    };
    #[cfg(test)]
    let (run_read, cumulative_read) = if input.totals_fault {
        let fault = || {
            Err(StoreError::Backend(
                "injected totals-read fault (test seam)".to_string(),
            ))
        };
        (fault(), fault())
    } else {
        (run_rollup_read(), instance_read())
    };
    #[cfg(not(test))]
    let (run_read, cumulative_read) = (run_rollup_read(), instance_read());
    let run = read("per-run", run_read);
    let cumulative = if level.process {
        read("cumulative", cumulative_read)
    } else {
        Rollup::zero()
    };
    let token = token_armed.then_some(governance::TokenArm {
        run_total: run.totals.total_tokens(),
        cumulative_total: cumulative.totals.total_tokens(),
        budget: token_budget,
        action: token_action,
    });
    let dollar = dollar_armed.then_some(governance::DollarArm {
        run_cost: run.cost,
        cumulative_cost: cumulative.cost,
        cap: cost_cap,
        action: cost_action,
    });
    let latched: Vec<LatchKey> = store
        .latches(&level.run_id)?
        .into_iter()
        .filter(|(key, action)| {
            *action
                == match key.dimension {
                    BreachDimension::Tokens => token_action,
                    BreachDimension::Dollars => cost_action,
                }
        })
        .map(|(key, _action)| key)
        .collect();
    Ok(governance::GovernanceInput {
        token,
        dollar,
        latched,
    })
}

/// Build the breach record for one decision (token counts, or integer
/// micro-dollars plus the estimate label — never a `$` string, AD-14).
fn breach_event(
    input: &EvalInput,
    run_id: &RunId,
    decision: &GovernanceDecision,
) -> BudgetBreachEvent {
    let instance = input
        .name
        .as_ref()
        .map(|name| name.as_str())
        .unwrap_or_default();
    let event = match decision.dimension {
        BreachDimension::Tokens => BudgetBreachEvent::new(
            instance,
            run_id.as_str(),
            decision.scope,
            decision.limit,
            decision.observed,
            decision.action,
            &input.metering_source,
            now_rfc3339(),
        ),
        BreachDimension::Dollars => BudgetBreachEvent::new_cost(
            instance,
            run_id.as_str(),
            decision.scope,
            Micros(decision.limit as i64),
            Micros(decision.observed as i64),
            EstimateLabel::Estimated,
            decision.action,
            &input.metering_source,
            now_rfc3339(),
        ),
    };
    if input.name.is_some() {
        event
    } else {
        event.without_instance()
    }
}

#[cfg(test)]
/// Record one already-built breach event the way [`evaluate`] does — the
/// breach row, the latch under its action and the outbox row — for the
/// paths that record a breach outside a usage commit (tests seed history
/// through it).
pub(crate) fn record_breach(
    ctx: &mut WriterCtx<'_>,
    event: &BudgetBreachEvent,
) -> Result<OutboxAppend, StoreError> {
    let store = ctx.store();
    store.append_breach(event)?;
    if let Some(Ok(instance)) = event.instance.as_deref().map(InstanceName::new) {
        store.ensure_run_row(&RunId::from_wire(event.run_id.clone()), &instance)?;
    }
    store.latch(
        &RunId::from_wire(event.run_id.clone()),
        LatchKey::new(event.dimension, event.scope),
        event.action,
        &event.at,
    )?;
    store.append_outbox(&EngineEvent::BudgetBreach(event.clone()), OUTBOX_MAX_BYTES)
}

// ---------------------------------------------------------------------------
// Story 23-1: the shared Metering Proxy's per-call jobs.
// ---------------------------------------------------------------------------

/// The usage a proxied call's response reported (the OpenAI / Anthropic /
/// Gemini JSON and SSE parse seams).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProxiedUsage {
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    pub cache_write: Option<u64>,
    pub reasoning: Option<u64>,
}

/// A proxied call's close: its record and, when it reported one, its usage.
#[derive(Clone, Debug)]
pub(crate) struct ProxiedClose {
    pub record: crate::domain::calls::CallRecord,
    pub usage: Option<ProxiedUsage>,
    /// Story 22-3: the call was attributed without a credential Hekma
    /// issued while its Run's chain resolved `shadow` — the close raises
    /// the `unscented` Anomaly on the attributed Run (set once).
    pub unscented: bool,
}

/// What one committed proxied close hands the Supervisor (through the
/// evaluation inbox, drained on the reaper tick): the usage event to
/// publish, then the evaluation exactly as `apply_evaluation` takes it.
#[derive(Debug)]
pub(crate) struct ProxiedCommit {
    pub instance: Option<InstanceName>,
    pub update: (UsageUpdateEvent, OutboxAppend),
    pub evaluation: Evaluation,
}

/// The Supervisor's evaluation inbox (story 23-1): a writer post-commit
/// hook pushes each committed proxied evaluation (cheap, no engine lock);
/// the reaper tick drains it in commit order and publishes and acts under
/// its locks.
#[derive(Debug)]
pub(crate) struct EvaluationInbox {
    tx: std::sync::Mutex<std::sync::mpsc::Sender<InboxItem>>,
    rx: std::sync::Mutex<std::sync::mpsc::Receiver<InboxItem>>,
}

/// One inbox item, in commit order.
#[derive(Debug)]
pub(crate) enum InboxItem {
    /// A committed proxied close's usage and evaluation.
    Proxied(Box<ProxiedCommit>),
    /// Run events a proxy job committed (a wire Run's `created`).
    RunEvents(Vec<runs::ops::CommittedRunEvent>),
    /// Rich telemetry metric observations emitted by proxy/usage jobs (Phase 4A / PR 4.3).
    Metrics(Vec<super::MetricObservation>),
}

impl Default for EvaluationInbox {
    fn default() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            tx: std::sync::Mutex::new(tx),
            rx: std::sync::Mutex::new(rx),
        }
    }
}

impl EvaluationInbox {
    /// Push one committed evaluation (a post-commit hook).
    pub(crate) fn push(&self, commit: ProxiedCommit) {
        let tx = self.tx.lock().unwrap_or_else(|p| p.into_inner());
        let _ = tx.send(InboxItem::Proxied(Box::new(commit)));
    }

    /// Push the Run events a proxy job committed.
    pub(crate) fn push_run_events(&self, events: Vec<runs::ops::CommittedRunEvent>) {
        if events.is_empty() {
            return;
        }
        let tx = self.tx.lock().unwrap_or_else(|p| p.into_inner());
        let _ = tx.send(InboxItem::RunEvents(events));
    }

    /// Push rich telemetry metric observations (Phase 4A / PR 4.3).
    pub(crate) fn push_metrics(&self, observations: Vec<super::MetricObservation>) {
        if observations.is_empty() {
            return;
        }
        let tx = self.tx.lock().unwrap_or_else(|p| p.into_inner());
        let _ = tx.send(InboxItem::Metrics(observations));
    }

    /// Take everything queued, in push (commit) order.
    pub(crate) fn drain(&self) -> Vec<InboxItem> {
        let rx = self.rx.lock().unwrap_or_else(|p| p.into_inner());
        rx.try_iter().collect()
    }
}

/// The call-start job (unacked): the `open_calls` row.
pub(crate) fn record_call_start(
    ctx: &mut WriterCtx<'_>,
    start: &crate::domain::calls::CallStart,
) -> Result<(), StoreError> {
    ctx.store().insert_open_call(start)
}

/// The Rate a proxied row prices at (story 23-1, D2 and "pricing wire
/// Runs"): a Run under a supervised process keeps its process-owning Run's
/// instance-resolved Rate (the instance's configured model); a Run with no
/// process owner prices at its own resolution's Rate (a Policy flat Rate)
/// if one resolves, else the default Policy's model-keyed entry for the
/// call's model; neither → unpriced.
/// Resolve extended [`RateTiers`] (base rate + optional cache-write / reasoning
/// tiers + [`PriceProvenance`]) for a proxied usage row (Phase 4A / PR 4.2).
fn proxied_row_rate_tiers(
    store: &crate::store::SqliteStore,
    own: Option<&crate::domain::PolicyResolution>,
    owner: Option<&crate::domain::PolicyResolution>,
    instance_tiers: (Option<u64>, Option<u64>),
    model: Option<&str>,
) -> Result<Option<super::RateTiers>, StoreError> {
    use crate::ports::PolicyRecords as _;
    let apply_instance_tiers = |mut tiers: super::RateTiers| {
        if let Some(cw) = instance_tiers.0 {
            tiers = tiers.with_cache_write(cw);
        }
        if let Some(r) = instance_tiers.1 {
            tiers = tiers.with_reasoning(r);
        }
        tiers
    };
    if let Some(owner) = owner {
        if let Some(rate) = own.and_then(|own| own.rate).or(owner.rate) {
            return Ok(Some(apply_instance_tiers(super::RateTiers::from_rate(
                rate,
            ))));
        }
        return Ok(None);
    }
    if let Some(rate) = own.and_then(|own| own.rate) {
        return Ok(Some(apply_instance_tiers(super::RateTiers::from_rate(
            rate,
        ))));
    }
    let Some(model) = model else {
        return Ok(None);
    };
    let Some(policy) = store.policy(super::runs::DEFAULT_POLICY_NAME)? else {
        return Ok(None);
    };
    let tiers_map = store.get_policy_rate_tiers(super::runs::DEFAULT_POLICY_NAME, &policy.rates)?;
    Ok(super::resolve_model_rate_tiers(&policy.rates, &tiers_map, model).map(|(_, tiers)| tiers))
}

/// Resolve one optional window ceiling across matching non-default policies
/// using FR-60 per-field Selector dominance (a strict term-set superset wins
/// over a less-specific selector even when granting a higher ceiling;
/// incomparable maximal selectors tighten to their minimum — AI-55 H1).
fn resolve_window_field_u64(
    matched: &[(&crate::domain::Selector, &super::WindowBudget)],
    extract: impl Fn(&super::WindowBudget) -> Option<u64>,
) -> Option<u64> {
    let candidates: Vec<(&crate::domain::Selector, u64)> = matched
        .iter()
        .filter_map(|(sel, wb)| extract(wb).map(|v| (*sel, v)))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates
        .iter()
        .filter(|(sel, _)| {
            !candidates
                .iter()
                .any(|(other, _)| runs::policy::dominates(other, sel))
        })
        .map(|(_, v)| *v)
        .min()
}

fn resolve_window_field_micros(
    matched: &[(&crate::domain::Selector, &super::WindowBudget)],
    extract: impl Fn(&super::WindowBudget) -> Option<Micros>,
) -> Option<Micros> {
    resolve_window_field_u64(matched, |wb| {
        extract(wb).and_then(|m| u64::try_from(m.get()).ok())
    })
    .map(|v| Micros(v.min(i64::MAX as u64) as i64))
}

/// Resolve the effective [`WindowBudget`] from all stored policy window limits
/// matching `bound_labels` (strictly `BoundOnly` labels per FR-60, per-field
/// Selector dominance, falling back to `default` — AI-55 H1).
fn resolve_policy_window_budget(
    store: &crate::store::SqliteStore,
    bound_labels: &[(String, String)],
) -> Result<super::WindowBudget, StoreError> {
    use crate::ports::PolicyRecords as _;
    let all_windows = store.all_policy_window_limits()?;
    if all_windows.is_empty() {
        return Ok(super::WindowBudget::none());
    }
    let policies = store.policies()?;
    let mut matched: Vec<(&crate::domain::Selector, &super::WindowBudget)> = Vec::new();
    for policy in &policies {
        if policy.is_default() {
            continue;
        }
        let Some(wb) = all_windows.get(&policy.name) else {
            continue;
        };
        if !wb.is_set() {
            continue;
        }
        if let Some(sel) = &policy.selector {
            if sel.matches_pairs(bound_labels) {
                matched.push((sel, wb));
            }
        }
    }
    let mut resolved = super::WindowBudget::none();
    if !matched.is_empty() {
        resolved.hourly_tokens = resolve_window_field_u64(&matched, |w| w.hourly_tokens);
        resolved.daily_tokens = resolve_window_field_u64(&matched, |w| w.daily_tokens);
        resolved.monthly_tokens = resolve_window_field_u64(&matched, |w| w.monthly_tokens);
        resolved.hourly_dollars_micros =
            resolve_window_field_micros(&matched, |w| w.hourly_dollars_micros);
        resolved.daily_dollars_micros =
            resolve_window_field_micros(&matched, |w| w.daily_dollars_micros);
        resolved.monthly_dollars_micros =
            resolve_window_field_micros(&matched, |w| w.monthly_dollars_micros);
        resolved.binding_cumulative_tokens =
            resolve_window_field_u64(&matched, |w| w.binding_cumulative_tokens);
        resolved.binding_cumulative_dollars_micros =
            resolve_window_field_micros(&matched, |w| w.binding_cumulative_dollars_micros);
    }
    if let Some(default_wb) = all_windows.get(super::runs::DEFAULT_POLICY_NAME) {
        resolved = resolved.merge_fallback(default_wb);
    }
    Ok(resolved)
}

/// Shared rolling UTC window & binding-cumulative fold + evaluation + full
/// enforcement helper called by BOTH `commit_usage` and `commit_run_usage`
/// (AI-55 C1 + C2 + C4 + H1 + H2).
#[allow(clippy::too_many_arguments)]
fn fold_and_evaluate_windows(
    ctx: &mut WriterCtx<'_>,
    eval_input: &EvalInput,
    run_id: &RunId,
    instance: Option<&InstanceName>,
    context: &runs::RunContext,
    input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    row_cost: Option<Micros>,
    occurred_at: &str,
    token_action: BreachAction,
    cost_action: BreachAction,
    process_level: bool,
    runs_publisher: Option<&Arc<SnapshotPublisher>>,
    evaluation: &mut Evaluation,
) -> Result<Vec<super::MetricObservation>, StoreError> {
    let mut metrics_obs = Vec::new();
    let Some(buckets) = super::UtcBuckets::from_rfc3339(occurred_at) else {
        return Ok(metrics_obs);
    };
    let store = ctx.store();
    // Strictly BoundOnly labels for FR-60 Policy matching (AI-55 H1).
    let bound_pairs: Vec<(String, String)> = store
        .run_labels(run_id)?
        .into_iter()
        .filter(|l| l.is_bound())
        .map(|l| (l.key, l.value))
        .collect();
    let policy_window = resolve_policy_window_budget(store, &bound_pairs)?;
    let instance_window = match instance {
        Some(inst) => store.get_instance_finops_config(inst.as_str())?.0,
        None => super::WindowBudget::none(),
    };
    // Instance config overrides Policy per field, matching tokens/dollars precedence (AI-55 C4).
    let effective_window = instance_window.merge_fallback(&policy_window);

    let cost_delta = row_cost.unwrap_or(Micros::ZERO);
    let mut scope_checks: Vec<(super::WindowScopeKind, String, super::WindowTotals)> = Vec::new();
    if let Some(inst) = instance {
        let inst_totals = store.fold_window_usage(
            super::WindowScopeKind::Instance,
            inst.as_str(),
            &buckets,
            input_tokens,
            output_tokens,
            cached_tokens,
            cost_delta,
        )?;
        scope_checks.push((
            super::WindowScopeKind::Instance,
            inst.as_str().to_string(),
            inst_totals,
        ));
    }
    let binding_name = store.run_binding_name(run_id)?;
    if let Some(ref bname) = binding_name {
        let bind_totals = store.fold_window_usage(
            super::WindowScopeKind::Binding,
            bname,
            &buckets,
            input_tokens,
            output_tokens,
            cached_tokens,
            cost_delta,
        )?;
        scope_checks.push((super::WindowScopeKind::Binding, bname.clone(), bind_totals));
    }
    if !effective_window.is_set() {
        return Ok(metrics_obs);
    }

    let instance_name_str = instance.map(|i| i.as_str().to_string());
    let labels_map: std::collections::BTreeMap<String, String> =
        context.labels.iter().cloned().collect();
    let now = now_rfc3339();
    let mut run_changes = RunChanges::default();
    let mut tripped_run = false;
    let mut tripped_bindings: Vec<(String, BreachDimension, String, BreachAction)> = Vec::new();

    for (scope_kind, scope_key, totals) in scope_checks {
        let breaches = super::WindowBudgetEvaluator::evaluate_windows(
            scope_kind,
            &scope_key,
            &buckets,
            &totals,
            &effective_window,
            token_action,
            cost_action,
            row_cost.is_some(),
        );
        for wb in breaches {
            let latch_key = wb.latch_scope_key();
            if store.has_window_latch(run_id, wb.dimension, &latch_key, wb.action)? {
                continue;
            }
            store.insert_window_latch(run_id, wb.dimension, &latch_key, wb.action, occurred_at)?;
            // Persist real BudgetBreachEvent (FR-21) + outbox + CommittedBreach
            // so Warn/Block/Pause/Stop all record and enforce honestly (AI-55 C2).
            let decision = GovernanceDecision {
                dimension: wb.dimension,
                scope: super::BreachScope::Cumulative,
                action: wb.action,
                limit: wb.limit,
                observed: wb.observed,
            };
            let event = breach_event(eval_input, run_id, &decision).with_context(context);
            store.append_breach(&event)?;
            let outbox =
                store.append_outbox(&EngineEvent::BudgetBreach(event.clone()), OUTBOX_MAX_BYTES)?;
            evaluation.breaches.push(CommittedBreach {
                event,
                decision,
                outbox,
                process_level,
            });
            tripped_run = true;
            if scope_kind == super::WindowScopeKind::Binding
                && matches!(
                    wb.action,
                    BreachAction::Block | BreachAction::Pause | BreachAction::Stop
                )
            {
                tripped_bindings.push((scope_key.clone(), wb.dimension, latch_key, wb.action));
            }
            metrics_obs.push(super::MetricObservation::WindowBreach {
                run_id: run_id.as_str().to_string(),
                instance: instance_name_str.clone(),
                control_depth: context.control_depth,
                labels: labels_map.clone(),
                breach: wb,
            });
        }
    }

    if tripped_run {
        let changes = runs::ops::mark_breach(store, run_id, &now)?;
        run_changes.events.extend(changes.events);
        run_changes.entries.extend(changes.entries);
        if let Some(entry) = runs::ops::refreshed_entry(store, run_id)? {
            run_changes.entries.push(entry);
        }
    }
    // Fence sibling open Runs sharing a breached Binding (AI-55 C2).
    for (bname, dim, latch_key, action) in tripped_bindings {
        for sibling in store.open_runs_for_binding(&bname)? {
            if sibling == *run_id {
                continue;
            }
            store.insert_window_latch(&sibling, dim, &latch_key, action, occurred_at)?;
            if let Some(entry) = runs::ops::refreshed_entry(store, &sibling)? {
                run_changes.entries.push(entry);
            }
        }
    }
    if !run_changes.events.is_empty() || !run_changes.entries.is_empty() {
        if let Some(publisher) = runs_publisher {
            let committed = runs::ops::commit(ctx, publisher, run_changes)?;
            evaluation.run_events.extend(committed);
        } else {
            evaluation.run_changes.events.extend(run_changes.events);
            evaluation.run_changes.entries.extend(run_changes.entries);
        }
    }
    Ok(metrics_obs)
}

/// The proxied close job (unacked): the calls-store record and the
/// `open_calls` delete, then — when the call reported usage — the usage row
/// keyed (run, call id), both rollups, the outbox row and the evaluation
/// over the Run's ancestor chain, all in this job's SAVEPOINT. The
/// evaluator's inputs come from state the writer owns (D2): the process-
/// owning ancestor's stored resolution for the process level, each level's
/// own stored resolution for its own. A replayed close changes nothing: the
/// usage row's (run, call id) key dedups it. An existing calls-store record
/// alone does not prove the usage landed, because the calls store is its
/// own file and a commit is atomic per file, so the job goes on to the
/// usage row either way. The post-commit hooks republish the changed
/// entries (the `block` reasons ride them) and push the committed
/// evaluation into the Supervisor's inbox.
pub(crate) fn commit_proxied_call(
    ctx: &mut WriterCtx<'_>,
    close: ProxiedClose,
    runs: &Arc<SnapshotPublisher>,
    inbox: &Arc<EvaluationInbox>,
    leases: &runs::lease::LeaseOptions,
    reservations: Option<&Arc<crate::metering::proxy::reservation::SpendReservations>>,
) -> Result<(), StoreError> {
    let store = ctx.store();
    store.insert_call_record(&close.record)?;
    // Story 23-4: a held call that ended without a release names how on
    // its Run (`last_hold_end`).
    if let Some(end) = close.record.hold_end.as_deref() {
        if !matches!(end, "released" | "rerouted" | "rejected") {
            store.set_last_hold_end(&close.record.run_id, end)?;
        }
    }
    // Story 23-2: every identified call is activity on its Run — a refused
    // one too (a client still trying is alive): `last_activity_at` moves,
    // a held Lease extends, a `silent` Run returns to `active`.
    {
        let mut changes = RunChanges::default();
        let now = crate::time::now_unix_secs();
        runs::lease::note_call_activity(store, &mut changes, &close.record.run_id, leases, now)?;
        if !changes.events.is_empty() || !changes.entries.is_empty() {
            let events = runs::ops::commit(ctx, runs, changes)?;
            let inbox = Arc::clone(inbox);
            ctx.after_commit(move || inbox.push_run_events(events));
        }
    }
    let store = ctx.store();
    // Story 22-3: the first unscented call under `shadow` raises the
    // `unscented` Anomaly on the attributed Run, in this transaction (one
    // `anomalies-changed` event; further calls are no-ops).
    if close.unscented {
        let mut changes = RunChanges::default();
        if let Some(record) = store.run_chain(&close.record.run_id)?.first().cloned() {
            if !record.is_ended() && !record.anomalies.contains(&runs::Anomaly::UnscentedCall) {
                let mut anomalies = record.anomalies.clone();
                anomalies.push(runs::Anomaly::UnscentedCall);
                let status = record.status;
                runs::ops::move_to(
                    store,
                    &mut changes,
                    record,
                    status,
                    anomalies,
                    None,
                    &crate::time::now_rfc3339(),
                )?;
            }
        }
        if !changes.events.is_empty() || !changes.entries.is_empty() {
            let events = runs::ops::commit(ctx, runs, changes)?;
            let inbox = Arc::clone(inbox);
            ctx.after_commit(move || inbox.push_run_events(events));
        }
    }
    // Phase 4A (PR 4.3): emit proxy operation duration and call disposition
    // observations for OTLP export (after commit, zero impact on frozen EngineEvent).
    {
        let context = runs::RunContext::read(ctx.store(), &close.record.run_id).ok();
        let instance = ctx
            .store()
            .run_chain(&close.record.run_id)
            .ok()
            .and_then(|chain| chain.first().and_then(|r| r.instance.clone()));
        let control_depth = context.as_ref().and_then(|c| c.control_depth);
        let labels: std::collections::BTreeMap<String, String> = context
            .as_ref()
            .map(|c| c.labels.iter().cloned().collect())
            .unwrap_or_default();
        let obs = vec![
            super::MetricObservation::OperationDuration {
                run_id: close.record.run_id.as_str().to_string(),
                instance: instance.clone(),
                control_depth,
                labels: labels.clone(),
                model: close.record.model.clone(),
                duration_secs: close.record.latency_us as f64 / 1_000_000.0,
            },
            super::MetricObservation::CallDisposition {
                run_id: close.record.run_id.as_str().to_string(),
                instance,
                control_depth,
                labels,
                disposition: close.record.disposition.as_str().to_string(),
                held: close.record.hold_end.is_some(),
            },
        ];
        let inbox = Arc::clone(inbox);
        ctx.after_commit(move || inbox.push_metrics(obs));
    }
    let Some(usage) = close.usage else {
        return Ok(());
    };
    commit_run_usage_inner(
        ctx,
        RunUsageRow {
            run_id: close.record.run_id.clone(),
            usage,
            source: "engine-observed",
            call_id: Some(close.record.call_id.clone()),
            model: close.record.model.clone(),
            occurred_at: close.record.ended_at.clone(),
        },
        runs,
        inbox,
        reservations,
    )
}

/// One usage row to commit against a Run (the proxied close, or inbound
/// telemetry — story 23-3).
pub(crate) struct RunUsageRow {
    pub run_id: RunId,
    pub usage: ProxiedUsage,
    /// The ledger's `metering_source` (`engine-observed` for a proxied
    /// call, `telemetry-reported` for inbound telemetry).
    pub source: &'static str,
    /// The call id (a proxied call); `None` for telemetry, whose dedup is
    /// its counter diff.
    pub call_id: Option<String>,
    /// The model the usage reported, for pricing only (never stored).
    pub model: Option<String>,
    pub occurred_at: String,
}

/// Commit one usage row on a Run with no process of its own in the chain
/// or under one (story 23-1, shared with 23-3): the row priced per the
/// wire-Run rule, both rollups, the outbox row, and the evaluation over the
/// Run's ancestor chain, all in the caller's job; the committed evaluation
/// reaches the Supervisor through the inbox. A replayed proxied row (same
/// run and call id) changes nothing.
pub(crate) fn commit_run_usage(
    ctx: &mut WriterCtx<'_>,
    row: RunUsageRow,
    runs: &Arc<SnapshotPublisher>,
    inbox: &Arc<EvaluationInbox>,
) -> Result<(), StoreError> {
    commit_run_usage_inner(ctx, row, runs, inbox, None)
}

fn commit_run_usage_inner(
    ctx: &mut WriterCtx<'_>,
    row: RunUsageRow,
    runs: &Arc<SnapshotPublisher>,
    inbox: &Arc<EvaluationInbox>,
    reservations: Option<&Arc<crate::metering::proxy::reservation::SpendReservations>>,
) -> Result<(), StoreError> {
    use crate::ports::PolicyRecords as _;
    let store = ctx.store();
    let usage = row.usage;
    let run_id = row.run_id.clone();
    let chain = store.run_chain(&run_id)?;
    let Some(record) = chain.first().cloned() else {
        // The Run's row is not committed yet (a call on a pending Run route
        // that beat its launch job): fail the job so the record pump
        // re-queues it — the record and the usage commit together, later.
        return Err(StoreError::Backend(format!(
            "the Run {} of call {} is not recorded yet",
            run_id.as_str(),
            row.call_id.as_deref().unwrap_or("(telemetry)")
        )));
    };
    let instance = record
        .instance
        .as_deref()
        .and_then(|name| InstanceName::new(name).ok());
    let owner = chain.iter().find(|run| run.process_owner);
    let has_owner = owner.is_some();
    let owner_resolution = match owner {
        Some(owner) => store.run_policy(&owner.run_id)?.map(|row| row.resolution),
        None => None,
    };
    let own_resolution = if owner.is_some_and(|o| o.run_id == run_id) {
        owner_resolution.clone()
    } else {
        store.run_policy(&run_id)?.map(|row| row.resolution)
    };
    let instance_tiers = match &instance {
        Some(inst) => {
            let (_, cw, reasoning, _) = store.get_instance_finops_config(inst.as_str())?;
            (cw, reasoning)
        }
        None => (None, None),
    };
    let rate_tiers = proxied_row_rate_tiers(
        store,
        own_resolution.as_ref(),
        owner_resolution.as_ref().filter(|_| owner.is_some()),
        instance_tiers,
        row.model.as_deref(),
    )?;
    let rate = rate_tiers.map(|t| t.base);
    let cached_clamped = usage.cached.min(usage.input);
    let row_cost = rate_tiers.map(|t| {
        super::cost_micros_tiered(
            usage.input,
            usage.output,
            Some(cached_clamped),
            usage.cache_write,
            usage.reasoning,
            &t,
        )
    });
    // Align usage_events / usage_rollup_run / usage_rollup_instance cost with
    // tiered cost (cache_write + reasoning surcharges) — AI-55 H3.
    let extra_cost = match (row_cost, rate) {
        (Some(tiered), Some(base_rate)) => {
            let base_cost = super::cost_micros_with_cached(
                usage.input,
                usage.output,
                Some(cached_clamped),
                &base_rate,
            );
            Micros(tiered.get().saturating_sub(base_cost.get()).max(0))
        }
        _ => Micros::ZERO,
    };
    let generation = match &instance {
        Some(name) => store.launch_generation(name).unwrap_or(0),
        None => 0,
    };
    let event = UsageEvent {
        instance: instance.as_ref().map(|name| name.as_str().to_string()),
        run_id: run_id.clone(),
        call_id: row.call_id.clone(),
        input_tokens: usage.input,
        output_tokens: usage.output,
        cached_tokens: Some(cached_clamped),
        metering_source: row.source.to_string(),
        sequence: 0,
        occurred_at: row.occurred_at.clone(),
    };
    let (outcome, folded) =
        store.insert_usage_with_rollups_and_extra_cost(&event, rate, extra_cost, generation)?;
    if outcome == RecordOutcome::DuplicateReplay {
        return Ok(());
    }
    let context = runs::RunContext::read(store, &event.run_id)?;
    let update = UsageUpdateEvent::new(event.clone()).with_context(&context);
    let append =
        store.append_outbox(&EngineEvent::UsageUpdate(update.clone()), OUTBOX_MAX_BYTES)?;

    // Update strict-reservation observed spend atomically in `after_commit`
    // BEFORE the in-flight ReservationGuard drops (AI-55 C3).
    if let (Some(res_tracker), Some(cost)) = (reservations, row_cost) {
        let tracker = Arc::clone(res_tracker);
        let chain_ids: Vec<String> = chain
            .iter()
            .map(|r| r.run_id.as_str().to_string())
            .collect();
        ctx.after_commit(move || {
            for cid in chain_ids {
                tracker.record_observed_cost(&cid, cost);
            }
        });
    }

    let mut metrics_obs: Vec<super::MetricObservation> = Vec::new();
    let instance_name_str = instance.as_ref().map(|i| i.as_str().to_string());
    let labels_map: std::collections::BTreeMap<String, String> =
        context.labels.iter().cloned().collect();
    if let (Some(cost), Some(tiers)) = (row_cost, rate_tiers) {
        metrics_obs.push(super::MetricObservation::UsageCost {
            run_id: run_id.as_str().to_string(),
            instance: instance_name_str.clone(),
            control_depth: context.control_depth,
            labels: labels_map.clone(),
            model: row.model.clone(),
            cost_micros: cost,
            provenance: tiers.provenance,
        });
    }
    // The process level's arms: the process-owning ancestor's stored
    // resolution (none for an instance-less chain — its levels arm from
    // their own resolutions).
    let (token_budget, cost_cap, action) = match &owner_resolution {
        Some(arms) => (arms.tokens, arms.dollars, arms.effective_action),
        None => (
            TokenBudget::default(),
            CostCap::default(),
            BreachAction::Warn,
        ),
    };
    let window_action = owner_resolution
        .as_ref()
        .or(own_resolution.as_ref())
        .map(|r| r.effective_action)
        .unwrap_or(BreachAction::Warn);
    let input = EvalInput {
        name: owner.and(instance.clone()),
        run_id: run_id.clone(),
        metering_source: row.source.to_string(),
        token_budget,
        token_action: action,
        rate: owner_resolution.as_ref().and_then(|r| r.rate),
        cost_cap,
        cost_action: action,
        supervised: true,
        runs: Some(Arc::clone(runs)),
        #[cfg(test)]
        totals_fault: false,
    };
    let mut resolutions = HashMap::new();
    resolutions.insert(run_id.clone(), own_resolution);
    let hints = EvalHints {
        chain: Some(chain),
        rollups: Some(folded),
        resolutions,
    };
    let mut evaluation = evaluate_with_hints(ctx, &input, &hints)?;
    let window_obs = fold_and_evaluate_windows(
        ctx,
        &input,
        &run_id,
        instance.as_ref(),
        &context,
        usage.input,
        usage.output,
        cached_clamped,
        row_cost,
        &row.occurred_at,
        window_action,
        window_action,
        has_owner,
        Some(runs),
        &mut evaluation,
    )?;
    metrics_obs.extend(window_obs);
    if !metrics_obs.is_empty() {
        let inbox_metrics = Arc::clone(inbox);
        ctx.after_commit(move || inbox_metrics.push_metrics(metrics_obs));
    }
    let inbox = Arc::clone(inbox);
    let commit = ProxiedCommit {
        instance,
        update: (update, append),
        evaluation,
    };
    ctx.after_commit(move || inbox.push(commit));
    Ok(())
}

#[cfg(test)]
mod window_policy_tests {
    use super::*;
    use crate::domain::{Micros, PolicyLimits, PolicyRecord, Selector, WindowBudget};
    use crate::ports::PolicyRecords as _;

    #[test]
    fn resolve_policy_window_budget_honors_dominance_incomparable_min_and_default_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::store::SqliteStore::open(&dir.path().join("state.db")).unwrap();

        // Empty window table returns unset WindowBudget.
        assert!(!resolve_policy_window_budget(&store, &[]).unwrap().is_set());

        // Seed default + broad `env=prod` + specific `env=prod,team=core` + incomparable `tier=gold`.
        let mut def_wb = WindowBudget::none();
        def_wb.monthly_tokens = Some(1_000_000);
        def_wb.monthly_dollars_micros = Some(Micros(100_000_000));
        store.set_policy_window_limits("default", &def_wb).unwrap();

        let p_prod = PolicyRecord {
            name: "prod".to_string(),
            selector: Some("env=prod".parse::<Selector>().unwrap()),
            limits: PolicyLimits::default(),
            rates: std::collections::BTreeMap::new(),
        };
        let p_core = PolicyRecord {
            name: "prod-core".to_string(),
            selector: Some("env=prod,team=core".parse::<Selector>().unwrap()),
            limits: PolicyLimits::default(),
            rates: std::collections::BTreeMap::new(),
        };
        let p_gold = PolicyRecord {
            name: "gold".to_string(),
            selector: Some("tier=gold".parse::<Selector>().unwrap()),
            limits: PolicyLimits::default(),
            rates: std::collections::BTreeMap::new(),
        };
        store.put_policy(&p_prod).unwrap();
        store.put_policy(&p_core).unwrap();
        store.put_policy(&p_gold).unwrap();

        let mut wb_prod = WindowBudget::none();
        wb_prod.hourly_tokens = Some(10_000);
        wb_prod.daily_tokens = Some(50_000);
        store.set_policy_window_limits("prod", &wb_prod).unwrap();

        // Specific selector `env=prod,team=core` dominates `env=prod` even when granting a higher hourly cap.
        let mut wb_core = WindowBudget::none();
        wb_core.hourly_tokens = Some(25_000);
        wb_core.daily_dollars_micros = Some(Micros(20_000_000));
        store
            .set_policy_window_limits("prod-core", &wb_core)
            .unwrap();

        // Incomparable `tier=gold` tightens daily_dollars_micros to min(20M, 12M) = 12M.
        let mut wb_gold = WindowBudget::none();
        wb_gold.daily_dollars_micros = Some(Micros(12_000_000));
        wb_gold.binding_cumulative_tokens = Some(500_000);
        store.set_policy_window_limits("gold", &wb_gold).unwrap();

        let labels = vec![
            ("env".to_string(), "prod".to_string()),
            ("team".to_string(), "core".to_string()),
            ("tier".to_string(), "gold".to_string()),
        ];
        let resolved = resolve_policy_window_budget(&store, &labels).unwrap();
        assert_eq!(resolved.hourly_tokens, Some(25_000));
        assert_eq!(resolved.daily_tokens, Some(50_000));
        assert_eq!(resolved.daily_dollars_micros, Some(Micros(12_000_000)));
        assert_eq!(resolved.binding_cumulative_tokens, Some(500_000));
        // Unset monthly fields fall back to default.
        assert_eq!(resolved.monthly_tokens, Some(1_000_000));
        assert_eq!(resolved.monthly_dollars_micros, Some(Micros(100_000_000)));
    }
}
