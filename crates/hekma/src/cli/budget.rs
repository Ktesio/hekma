//! `hekma budget show|set` — a Run's own limits (story 21-6, PRD FR-50 /
//! FR-60).
//!
//! `show` reads a Run's resolved limits (each with its source), its usage,
//! headroom and latches — read-only, no host starts; over a Selector (or
//! with no target, over every Run) it pages the Run listing (`--limit`,
//! `--cursor`). `set` writes limits ON THE RUN: a limit
//! set here outranks the agent's configuration and every Policy for that
//! limit, and it BELONGS TO THE RUN — it ends with the Run, and a new start
//! opens a new Run without it. Limits every future Run should carry belong
//! in the agent's `budget.*` configuration or a Policy; every result says
//! so. A raise above the usage re-arms the latch and lifts the matching
//! `block` fence reasons at once; a lowering at or below the usage breaches
//! at once and applies the Breach Action.
//!
//! Writes route to the local Service Host (`PATCH /v0/runs/{id}/limits`,
//! or one `POST /v0/runs/limits` over a selected set); `--dry-run` writes
//! nothing and starts no host to plan. It asks a host that is ALREADY running for
//! its plan (only the host's engine serves the metering proxy that decides
//! whether a Run with no agent breaches at once); with none, it plans on
//! the read-only engine and says on stderr that such a Run's breach is not
//! shown (see `DryRunPlanner`). Before a write, the host plans
//! the change (its own dry run, so a Run with no agent is planned as the
//! host that serves the metering proxy acts): when it would breach at once, the CLI
//! shows what fires and asks on a terminal (`--yes` skips the question; with
//! no terminal it warns on stderr and goes ahead — see `breach_confirm`).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::time::Duration;

use hekma_engine::{
    render_dollars_bare, BreachAction, Engine, LatchKey, LimitActor, LimitSource, ListRunsQuery,
    ListingView, Micros, PolicyResolution, RunLimitChange, RunLimitField, RunLimits,
    RunLimitsOutcome, RunLimitsView, RunRecord, MAX_SELECTED_RUNS,
};
use serde::Serialize;
use serde_json::{json, Value};

use super::agent::{open_read_only_engine, route, state_root, RoutedError};
use super::breach_confirm::{self, FiredRun};
use super::fanout::{self, invalid, ActResult, FanoutFlags, Refusal, SetAct, Target, VerbWords};
use super::host_client::{segment, CallError, HostClient};
use crate::cli::run::run_error_class;
use crate::error::AgentIo;
use crate::ui;

/// The note every `budget set` result carries (human line and `--json`).
pub(crate) const RUN_SCOPED_NOTE: &str = "set on this Run only: it ends with the Run, and a new \
     start opens a new Run without it — for limits every future Run should carry, use the \
     agent's budget.* configuration or a Policy";

/// The `budget show --json` document's schema version.
const SHOW_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// The default and largest `--limit` of a Selector read.
const DEFAULT_PAGE: usize = 50;

/// `hekma budget set` flags.
pub struct SetArgs {
    pub target: Option<String>,
    pub selector: Option<String>,
    pub tokens_per_run: Option<u64>,
    pub tokens_cumulative: Option<u64>,
    pub dollars_per_run: Option<String>,
    pub dollars_cumulative: Option<String>,
    pub breach_action: Option<String>,
    /// `--clear <limit>[,<limit>]` (repeatable).
    pub clear: Vec<String>,
    pub dry_run: bool,
    pub yes: bool,
    pub json: bool,
}

/// `hekma budget show` flags.
pub struct ShowArgs {
    pub target: Option<String>,
    pub selector: Option<String>,
    pub limit: Option<usize>,
    pub cursor: Option<String>,
    pub json: bool,
}

/// How long one Run's limits change may take inside a set act: the write
/// itself, plus — when a lowering breaches at once under a `stop` action —
/// the agent's stop ladder (the default 30 s window and the forced kill),
/// which runs inside the same act.
const BUDGET_PER_RUN: std::time::Duration = std::time::Duration::from_secs(10 + 30 + 5);

const WORDS: VerbWords = VerbWords {
    verb: "budget",
    past: "changed",
    question: "Change the limits of",
    imperative: "change",
};

fn dollars(flag: &str, raw: &str) -> Result<Micros, Box<dyn std::error::Error>> {
    hekma_engine::parse_dollars_to_micros(raw)
        .map_err(|reason| invalid(format!("--{flag}: {reason}")))
}

/// Build the change from the flags (nothing opened yet).
fn change_from(args: &SetArgs) -> Result<RunLimitChange, Box<dyn std::error::Error>> {
    let breach_action = args
        .breach_action
        .as_deref()
        .map(|raw| {
            raw.parse::<BreachAction>().map_err(|_| {
                invalid(format!(
                    "--breach-action: `{raw}` is not a Breach Action (warn, pause, stop or block)"
                ))
            })
        })
        .transpose()?;
    let mut clear = Vec::new();
    for raw in args.clear.iter().flat_map(|value| value.split(',')) {
        let raw = raw.trim();
        let field = RunLimitField::from_wire(raw).ok_or_else(|| {
            invalid(format!(
                "--clear: `{raw}` is not a limit — use tokens-per-run, tokens-cumulative, \
                 dollars-per-run, dollars-cumulative or breach-action"
            ))
        })?;
        if !clear.contains(&field) {
            clear.push(field);
        }
    }
    let change = RunLimitChange {
        set: RunLimits {
            token_per_run: args.tokens_per_run,
            dollar_per_run_micros: args
                .dollars_per_run
                .as_deref()
                .map(|raw| dollars("dollars-per-run", raw))
                .transpose()?,
            token_cumulative: args.tokens_cumulative,
            dollar_cumulative_micros: args
                .dollars_cumulative
                .as_deref()
                .map(|raw| dollars("dollars-cumulative", raw))
                .transpose()?,
            breach_action,
            // Story 22-3: the Operator sets Scent-Check Modes on Policies.
            scent_check: None,
        },
        clear,
    };
    change
        .validate()
        .map_err(|err| run_error_class(&err, err.to_string()))?;
    Ok(change)
}

/// The routed body for `change` (dollars travel as decimal strings).
pub(crate) fn change_body(change: &RunLimitChange) -> Value {
    let mut body = json!({});
    if let Some(tokens) = change.set.token_per_run {
        body["tokens_per_run"] = json!(tokens);
    }
    if let Some(tokens) = change.set.token_cumulative {
        body["tokens_cumulative"] = json!(tokens);
    }
    if let Some(micros) = change.set.dollar_per_run_micros {
        body["dollars_per_run"] = json!(micros_text(micros));
    }
    if let Some(micros) = change.set.dollar_cumulative_micros {
        body["dollars_cumulative"] = json!(micros_text(micros));
    }
    if let Some(action) = change.set.breach_action {
        body["breach_action"] = json!(action.as_str());
    }
    if !change.clear.is_empty() {
        body["clear"] = json!(change
            .clear
            .iter()
            .map(RunLimitField::as_str)
            .collect::<Vec<_>>());
    }
    body
}

/// Exact decimal dollars for the wire (`"3.000001"` — no cent rounding: the
/// host parses back to the same micro-dollars).
pub(crate) fn micros_text(micros: Micros) -> String {
    let raw = micros.get().max(0);
    format!("{}.{:06}", raw / 1_000_000, raw % 1_000_000)
}

/// A budget-job outcome as a result row (the Run-scoped note on every one).
fn outcome_row(outcome: &RunLimitsOutcome) -> ActResult {
    let name = if outcome.dry_run {
        "would-set".to_string()
    } else {
        outcome.direction.as_str().to_string()
    };
    ActResult::ok(outcome.run_id.to_string(), name)
        .with("direction", json!(outcome.direction.as_str()))
        .with("limits", json!(outcome))
        .with("run_scoped", json!(true))
        .with("note", json!(RUN_SCOPED_NOTE))
}

/// `hekma budget set <TARGET|--selector SEL> …`.
pub fn set(args: SetArgs) -> Result<(), Box<dyn std::error::Error>> {
    let change = change_from(&args)?;
    let target = Target::parse(args.target.as_deref(), args.selector.as_deref())?
        .prefer_agent()
        .resolve_suffix()?;
    let flags = FanoutFlags {
        dry_run: args.dry_run,
        yes: args.yes,
        json: args.json,
    };
    if let Target::Selector(selector) = &target {
        let planned = change.clone();
        let planner = DryRunPlanner::default();
        let plan = move |engine: &Engine, run: &RunRecord, _set: &[String]| {
            planner
                .plan(
                    engine,
                    run.run_id.as_str(),
                    run.instance.as_deref(),
                    &planned,
                )
                .map(|outcome| outcome_row(&outcome))
        };
        // The breach-at-once question runs over the exact set the host
        // minted, before the "these N Runs?" question.
        let yes = flags.yes;
        let breach_check = |runs: &[RunRecord]| -> Result<bool, Box<dyn std::error::Error>> {
            breach_confirm::confirm(&plan_set(runs, &change), yes)
        };
        return fanout::run_selector(
            selector,
            &WORDS,
            flags,
            &plan,
            SetAct {
                method: "POST",
                path: "/v0/runs/limits",
                body: change_body(&change),
                per_run: BUDGET_PER_RUN,
                render: &render_set,
                decorate: &|row: &mut ActResult| {
                    row.fields.insert("run_scoped".to_string(), json!(true));
                    row.fields
                        .insert("note".to_string(), json!(RUN_SCOPED_NOTE));
                },
                before_act: Some(&breach_check),
            },
        );
    }
    let engine = open_read_only_engine()?;
    let (run_id, agent) = target_run(&engine, &target)?;
    let answered = if flags.dry_run {
        DryRunPlanner::default()
            .plan(&engine, &run_id, agent.as_deref(), &change)
            .map(|outcome| outcome_row(&outcome))
    } else {
        // Plan first, on the host the write goes to: a lowering that
        // breaches at once is shown (and asked on a terminal) before the
        // write. A planned refusal shows nothing: the write below refuses
        // with the host's own answer.
        drop(engine);
        let mut plan = breach_confirm::Plan::default();
        match planned_fired(&run_id, &change) {
            Ok(fired) => plan.runs.push(FiredRun {
                run_id: run_id.clone(),
                agent,
                fired,
            }),
            Err(reason) => plan.unchecked.push(reason),
        }
        if !breach_confirm::confirm(&plan, flags.yes)? {
            return declined(flags, 1);
        }
        apply(&run_id, &change)
    };
    match answered {
        Ok(row) => fanout::finish(&WORDS, flags, 1, vec![row], None, &render_set),
        Err(refusal) => {
            let row = ActResult::refused(run_id, &refusal);
            fanout::finish(
                &WORDS,
                flags,
                1,
                vec![row],
                Some(refusal.diagnostic),
                &render_set,
            )
        }
    }
}

/// The question was answered no: nothing was written.
fn declined(flags: FanoutFlags, matched: usize) -> Result<(), Box<dyn std::error::Error>> {
    fanout::declined(&WORDS, flags, matched)
}

/// Plan the change on each Run of a selected set (the host's minted set).
/// A Run whose plan cannot be read is kept as unchecked — never as
/// "nothing fires".
fn plan_set(runs: &[RunRecord], change: &RunLimitChange) -> breach_confirm::Plan {
    let mut plan = breach_confirm::Plan::default();
    for run in runs {
        match planned_fired(run.run_id.as_str(), change) {
            Ok(fired) if fired.is_empty() => {}
            Ok(fired) => plan.runs.push(FiredRun {
                run_id: run.run_id.to_string(),
                agent: run.instance.clone(),
                fired,
            }),
            Err(reason) => plan.unchecked.push(reason),
        }
    }
    plan
}

/// What the change would fire on one Run: the local Service Host's own
/// dry run (`PATCH /v0/runs/{id}/limits` with `dry_run`), so the plan is
/// made where the write is — the host knows whether it serves the metering
/// proxy, which decides whether a Run with no agent breaches at once. A
/// refusal fires nothing (the write reports it); `Err` names a plan that
/// could not be read (the host could not be reached, or failed), so the
/// caller says so and asks.
fn planned_fired(
    run_id: &str,
    change: &RunLimitChange,
) -> Result<Vec<hekma_engine::GovernanceDecision>, String> {
    let mut body = change_body(change);
    body["dry_run"] = json!(true);
    match route(
        "PATCH",
        &format!("/v0/runs/{}/limits", segment(run_id)),
        Some(body),
    ) {
        Ok(routed) => routed
            .value
            .and_then(|document| serde_json::from_value::<RunLimitsOutcome>(document).ok())
            .map(|outcome| outcome.fired)
            .ok_or_else(|| {
                format!(
                    "Run {run_id}: the local Service Host (pid {}) sent no plan",
                    routed.host_pid
                )
            }),
        Err(err) => {
            let refusal = Refusal::from_routed(err);
            if host_failed(&refusal.code) {
                Err(format!("Run {run_id}: {}", refusal.message))
            } else {
                Ok(Vec::new())
            }
        }
    }
}

/// The run id a single target names, and its agent (read first: an unknown
/// id or agent is refused before any host starts).
fn target_run(
    engine: &Engine,
    target: &Target,
) -> Result<(String, Option<String>), Box<dyn std::error::Error>> {
    let view = match target {
        Target::Run(id) => engine.blocking().run(id),
        Target::Instance(name) => engine.blocking().instance_run(name),
        Target::Selector(_) => unreachable!("a Selector is not one target"),
    }
    .map_err(|err| run_error_class(&err, err.to_string()))?;
    Ok((view.record.run_id.to_string(), view.record.instance.clone()))
}

/// Whether a refusal's code says the HOST failed (it could not be reached,
/// or its store or engine broke), not that the change was refused.
fn host_failed(code: &str) -> bool {
    matches!(code, "store" | "internal" | "service-host")
}

/// How long a dry run waits for a running host's plan.
const DRY_RUN_PLAN_BOUND: Duration = Duration::from_secs(10);

/// What a dry run could not show for a Run with no agent, said after the
/// reason the host was not used.
const NO_AGENT_OMISSION: &str = "a Run with no agent is planned without the metering proxy, so a \
     breach it would fire is not shown";

/// What a running host answered a dry run with.
enum HostAnswer {
    /// Its plan.
    Plan(Box<RunLimitsOutcome>),
    /// It refused the change (the write would refuse the same way).
    Refused(Refusal),
    /// It could not give a plan: the reason.
    Unusable(String),
}

/// Read the host's answer to a planned (`dry_run`) limits change.
fn host_answer(answered: Result<Option<Value>, CallError>) -> HostAnswer {
    match answered {
        Ok(document) => document
            .and_then(|document| serde_json::from_value::<RunLimitsOutcome>(document).ok())
            .map_or_else(
                || HostAnswer::Unusable("it sent no plan".to_string()),
                |outcome| HostAnswer::Plan(Box::new(outcome)),
            ),
        Err(err) => {
            let refusal = Refusal::from_routed(RoutedError::Call(err));
            if host_failed(&refusal.code) {
                HostAnswer::Unusable(refusal.message)
            } else {
                HostAnswer::Refused(refusal)
            }
        }
    }
}

/// Where a `--dry-run` gets each Run's plan.
///
/// Only the Service Host's engine serves the metering proxy, and that is
/// what decides whether a lowering breaches a Run with no agent at once; the
/// read-only engine has no proxy and clears such a Run's `fired`. So the
/// dry run asks a host that is ALREADY running (found, never started to
/// plan: the dry run writes nothing) for its plan, as the question before a
/// write does. When it cannot — no host is running, or the host fails or
/// does not know the route — the plan comes from the read-only engine, and
/// for a Run with no agent, whose breach that plan cannot show, one stderr
/// note says so and why (a Run with an agent is planned the same either
/// way, so it gets none). A host that failed once is not asked again for
/// the rest of the command (a failing or busy host would otherwise make
/// every Run of a Selector wait its bound). Never silent: the omission is
/// on the surface the operator watches.
#[derive(Default)]
struct DryRunPlanner {
    /// The host, found on the first plan (once per command), or why it is
    /// no longer asked.
    host: RefCell<Option<Host>>,
    /// The notes already printed (one per reason: the reasons carry no Run).
    noted: RefCell<BTreeSet<String>>,
}

/// The host a dry run may ask, or why it will not.
enum Host {
    /// A running host, bounded.
    Ask(HostClient),
    /// The reason none is asked.
    Absent(String),
}

impl Host {
    /// Find the running host of the state root; never start one.
    fn find() -> Self {
        match state_root().ok().and_then(|root| HostClient::find(&root)) {
            Some(host) => {
                // Like every command that talks to a host: one note when it
                // is from another version (it is asked as-is).
                host.note_version_skew();
                Host::Ask(host.planning(DRY_RUN_PLAN_BOUND))
            }
            None => Host::Absent("no Service Host is running".to_string()),
        }
    }
}

/// Why a host that answered could not give a plan (no Run in it: it is
/// said once per command). A transport failure's own message already
/// names the host.
fn unusable_reason(pid: u32, why: &str) -> String {
    if why.starts_with("the local Service Host") {
        why.to_string()
    } else {
        format!("the local Service Host (pid {pid}) could not give a plan ({why})")
    }
}

impl DryRunPlanner {
    /// One Run's dry run: the running host's plan, else the read-only
    /// engine's (with the note when it leaves a breach out). `agent` is the
    /// Run's agent, `None` for a Run with no agent.
    fn plan(
        &self,
        engine: &Engine,
        run_id: &str,
        agent: Option<&str>,
        change: &RunLimitChange,
    ) -> Result<RunLimitsOutcome, Refusal> {
        let reason = {
            let mut slot = self.host.borrow_mut();
            let host = slot.get_or_insert_with(Host::find);
            let failed = match host {
                Host::Ask(client) => {
                    let mut body = change_body(change);
                    body["dry_run"] = json!(true);
                    let path = format!("/v0/runs/{}/limits", segment(run_id));
                    match host_answer(client.call("PATCH", &path, Some(&body))) {
                        HostAnswer::Plan(outcome) => return Ok(*outcome),
                        HostAnswer::Refused(refusal) => return Err(refusal),
                        // The host's message may name the route, and so the
                        // Run: the note is said once for the command.
                        HostAnswer::Unusable(why) => {
                            unusable_reason(client.pid, &why.replace(run_id, "<run-id>"))
                        }
                    }
                }
                Host::Absent(reason) => reason.clone(),
            };
            *host = Host::Absent(failed.clone());
            failed
        };
        let outcome = plan_outcome(engine, run_id, change)?;
        if agent.is_none() {
            let note = format!("{reason}: {NO_AGENT_OMISSION}");
            if self.noted.borrow_mut().insert(note.clone()) {
                ui::note(note);
            }
        }
        Ok(outcome)
    }
}

/// One Run's dry run on the read-only engine.
fn plan_outcome(
    engine: &Engine,
    run_id: &str,
    change: &RunLimitChange,
) -> Result<RunLimitsOutcome, Refusal> {
    let mut answered = engine
        .blocking()
        .set_run_limits(
            vec![run_id.to_string()],
            change.clone(),
            LimitActor::Operator,
            true,
        )
        .map_err(Refusal::from_run_error)?;
    match answered.pop() {
        Some((_, Ok(outcome))) => Ok(outcome),
        Some((_, Err(err))) => Err(Refusal::from_run_error(err)),
        None => Err(Refusal::from_run_error(hekma_engine::RunError::NotFound {
            run_id: run_id.to_string(),
        })),
    }
}

/// One Run's write: `PATCH /v0/runs/{id}/limits` through the local host.
fn apply(run_id: &str, change: &RunLimitChange) -> Result<ActResult, Refusal> {
    let routed = route(
        "PATCH",
        &format!("/v0/runs/{}/limits", segment(run_id)),
        Some(change_body(change)),
    )
    .map_err(Refusal::from_routed)?;
    let host_pid = routed.host_pid;
    routed
        .value
        .and_then(|document| serde_json::from_value::<RunLimitsOutcome>(document).ok())
        .map(|outcome| outcome_row(&outcome))
        .ok_or_else(|| {
            let message = format!(
                "the local Service Host (pid {host_pid}) applied the change but sent no outcome \
                 in its answer; check the Run with: hekma budget show {run_id}"
            );
            Refusal {
                code: "service-host".to_string(),
                diagnostic: AgentIo {
                    message: message.clone(),
                    ..Default::default()
                }
                .into(),
                message,
            }
        })
}

fn key_text(key: &LatchKey) -> String {
    format!("{} {}", key.dimension.as_str(), key.scope.as_str())
}

/// The Run's own limits, rendered (`tokens per-run 500000, breach action
/// pause`), or `no Run-level limit`.
fn limits_text(limits: &RunLimits) -> String {
    let mut parts = Vec::new();
    if let Some(tokens) = limits.token_per_run {
        parts.push(format!("tokens per-run {tokens}"));
    }
    if let Some(tokens) = limits.token_cumulative {
        parts.push(format!("tokens cumulative {tokens}"));
    }
    if let Some(micros) = limits.dollar_per_run_micros {
        parts.push(format!("dollars per-run {}", render_dollars_bare(micros)));
    }
    if let Some(micros) = limits.dollar_cumulative_micros {
        parts.push(format!(
            "dollars cumulative {}",
            render_dollars_bare(micros)
        ));
    }
    if let Some(action) = limits.breach_action {
        parts.push(format!("breach action {}", action.as_str()));
    }
    if let Some(mode) = limits.scent_check {
        parts.push(format!("scent-check {}", mode.as_str()));
    }
    if parts.is_empty() {
        "no Run-level limit".to_string()
    } else {
        parts.join(", ")
    }
}

/// One human line per changed (or planned) Run. The Run-scoped note every
/// row carries in `--json` is said once, after the rows
/// (`fanout::finish`).
fn render_set(result: &ActResult) -> Option<String> {
    let outcome: RunLimitsOutcome = serde_json::from_value(result.field("limits")?.clone()).ok()?;
    let verb = if outcome.dry_run {
        format!("would be {}", outcome.direction.as_str())
    } else {
        outcome.direction.as_str().to_string()
    };
    let mut line = format!(
        "Run {} {verb}: {}",
        result.run_id,
        limits_text(&outcome.limits)
    );
    if !outcome.re_armed.is_empty() {
        let keys: Vec<String> = outcome.re_armed.iter().map(key_text).collect();
        line.push_str(&format!("; re-armed {}", keys.join(", ")));
    }
    if !outcome.fence_cleared.is_empty() {
        let keys: Vec<String> = outcome.fence_cleared.iter().map(key_text).collect();
        line.push_str(&format!("; fence lifted for {}", keys.join(", ")));
    }
    for fired in &outcome.fired {
        let (limit, observed) = match fired.dimension {
            hekma_engine::BreachDimension::Tokens => {
                (fired.limit.to_string(), fired.observed.to_string())
            }
            hekma_engine::BreachDimension::Dollars => (
                render_dollars_bare(Micros(fired.limit as i64)),
                render_dollars_bare(Micros(fired.observed as i64)),
            ),
        };
        line.push_str(&format!(
            "; {}breach: {} {} at {observed} (ceiling {limit}, {})",
            if outcome.dry_run { "would " } else { "" },
            fired.dimension.as_str(),
            fired.scope.as_str(),
            fired.action.as_str(),
        ));
    }
    Some(if outcome.dry_run {
        line
    } else {
        ui::success_text(line)
    })
}

/// One `budget show` item.
#[derive(Serialize)]
struct ShowDocument<'a> {
    schema_version: u32,
    items: &'a [RunLimitsView],
    #[serde(skip_serializing_if = "Option::is_none")]
    next_cursor: Option<String>,
}

/// `hekma budget show [<TARGET>|--selector SEL] [--limit] [--cursor] [--json]`.
///
/// One Run by id or agent name; otherwise a listing read: with a Selector,
/// the Runs it matches, and with neither, every Run — both paged through
/// the Run listing (`hekma ps --all`'s view: every open Run plus the Runs
/// that ended inside the ended-Run window), so no read loads the whole Run
/// set.
pub fn show(args: ShowArgs) -> Result<(), Box<dyn std::error::Error>> {
    let target = match (args.target.as_deref(), args.selector.as_deref()) {
        (None, None) => None,
        (target, selector) => Some(
            Target::parse(target, selector)?
                .prefer_agent()
                .resolve_suffix()?,
        ),
    };
    let limit = args.limit.unwrap_or(DEFAULT_PAGE);
    if limit == 0 || limit > MAX_SELECTED_RUNS {
        return Err(invalid(format!(
            "--limit must be from 1 to {MAX_SELECTED_RUNS}"
        )));
    }
    let single = target
        .as_ref()
        .filter(|target| !matches!(target, Target::Selector(_)));
    if args.cursor.is_some() && single.is_some() {
        return Err(invalid(
            "--cursor pages a listing read (a --selector, or no target); a single Run has one \
             page"
                .to_string(),
        ));
    }
    let engine = open_read_only_engine()?;
    let facade = engine.blocking();
    let (ids, next_cursor) = if let Some(single) = single {
        (vec![target_run(&engine, single)?.0], None)
    } else {
        let selector = match &target {
            Some(Target::Selector(selector)) => Some(selector.clone()),
            _ => None,
        };
        let listing = facade
            .list_runs(ListRunsQuery {
                view: ListingView::All,
                selector: selector.clone(),
                after: args.cursor.clone(),
                limit,
            })
            .map_err(|err| run_error_class(&err, err.to_string()))?;
        let ids: Vec<String> = listing
            .items
            .iter()
            .map(|run| run.record.run_id.to_string())
            .collect();
        if ids.is_empty() && args.cursor.is_none() {
            ui::note(match &selector {
                Some(selector) => format!("No Run matches `{selector}`."),
                None => "No Run to show.".to_string(),
            });
        }
        (ids, listing.next_cursor)
    };
    let mut views = Vec::with_capacity(ids.len());
    for id in &ids {
        views.push(
            facade
                .run_limits_view(id)
                .map_err(|err| run_error_class(&err, err.to_string()))?,
        );
    }
    if args.json {
        let document = ShowDocument {
            schema_version: SHOW_DOCUMENT_SCHEMA_VERSION,
            items: &views,
            next_cursor,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    for (index, view) in views.iter().enumerate() {
        if index > 0 {
            println!();
        }
        print!("{}", render_view(view));
    }
    if let Some(cursor) = next_cursor {
        ui::note(format!("more Runs match; the next page: --cursor {cursor}"));
    }
    Ok(())
}

fn source_text(source: &LimitSource) -> String {
    match source {
        LimitSource::Run => "run".to_string(),
        LimitSource::Caller => "caller".to_string(),
        LimitSource::Instance => "instance".to_string(),
        LimitSource::Policy(name) => format!("policy:{name}"),
        LimitSource::Default => "default".to_string(),
        LimitSource::Unset => "unset".to_string(),
    }
}

/// One Run's budget card (plan PR 2.5a): the Run and its state, the
/// limits block (use, meter, what is left and where each ceiling came from,
/// then the Breach Action), what the Run used where no limit is set, the
/// latched limits and the Run's and the Caller's own layers.
fn render_view(view: &RunLimitsView) -> String {
    let look = ui::Look::stdout();
    let mut out = budget_card(look, view)
        .render(look, ui::display_width())
        .join("\n");
    out.push('\n');
    out
}

/// The card [`render_view`] prints.
fn budget_card(look: ui::Look, view: &RunLimitsView) -> ui::card::Card {
    use hekma_engine::{BreachDimension, BreachScope, ScopeUsage};

    let run = &view.run;
    let resolution: &PolicyResolution = &view.resolution;
    let sources = &resolution.sources;
    let heading = ui::card::heading(
        look,
        &format!("Run {}", run.run_id),
        Some(run.status.as_str()),
    );
    let dash = || look.paint(ui::palette::Role::Quiet, look.glyphs.dash());
    let about = vec![
        (
            "AGENT".to_string(),
            run.instance.clone().unwrap_or_else(dash),
        ),
        (
            "CONTROL".to_string(),
            run.control_depth.display_with_wire(run.wire_path),
        ),
    ];
    let usage = ScopeUsage::of_run(&view.usage, view.cumulative_usage.as_ref());
    let uses = view
        .budget
        .as_ref()
        .map(|budget| budget.limit_uses_with(&usage))
        .unwrap_or_default();
    let source_of = |dimension: BreachDimension, scope: BreachScope| {
        let source = match (dimension, scope) {
            (BreachDimension::Tokens, BreachScope::PerRun) => &sources.tokens_per_run,
            (BreachDimension::Tokens, BreachScope::Cumulative) => &sources.tokens_cumulative,
            (BreachDimension::Dollars, BreachScope::PerRun) => &sources.dollars_per_run,
            (BreachDimension::Dollars, BreachScope::Cumulative) => &sources.dollars_cumulative,
        };
        source_text(source)
    };
    let rows: Vec<super::limits::LimitRow> = uses
        .iter()
        .map(|limit| super::limits::LimitRow {
            limit: *limit,
            source: Some(source_of(limit.dimension, limit.scope)),
        })
        .collect();
    let (columns, cells) = super::limits::limits_table(look, &rows);
    // What the Run used, per scope: the block above shows it against each
    // set limit; this line keeps it visible where no limit is set.
    let tokens = |usage: &hekma_engine::RunUsage| {
        format!(
            "{} tokens, {}",
            usage.input_tokens.saturating_add(usage.output_tokens),
            render_dollars_bare(usage.cost_micros)
        )
    };
    let used = format!(
        "this Run {} {} cumulative {}",
        tokens(&view.usage),
        look.glyphs.dot(),
        view.cumulative_usage
            .as_ref()
            .map(tokens)
            .unwrap_or_else(dash)
    );
    let mut layers = vec![
        (
            "ON BREACH".to_string(),
            super::limits::on_breach_text(
                resolution.effective_action.as_str(),
                Some(&source_text(&sources.breach_action)),
            ),
        ),
        ("USED (est. $)".to_string(), used),
    ];
    // Each limit the grid does not draw is either unset (no layer resolves
    // a ceiling) or set but not metered on this Run: a dollar cap with no
    // Rate to price it, or an agent-level limit on a child Run, which the
    // agent's own Run meters. Never call a resolved ceiling "no limit".
    let resolved = |dimension: BreachDimension, scope: BreachScope| match (dimension, scope) {
        (BreachDimension::Tokens, BreachScope::PerRun) => {
            resolution.tokens.per_run.map(|v| v.to_string())
        }
        (BreachDimension::Tokens, BreachScope::Cumulative) => {
            resolution.tokens.cumulative.map(|v| v.to_string())
        }
        (BreachDimension::Dollars, BreachScope::PerRun) => {
            resolution.dollars.per_run.map(render_dollars_bare)
        }
        (BreachDimension::Dollars, BreachScope::Cumulative) => {
            resolution.dollars.cumulative.map(render_dollars_bare)
        }
    };
    let (mut unset, mut not_metered) = (Vec::new(), Vec::new());
    for (dimension, scope) in [
        (BreachDimension::Tokens, BreachScope::PerRun),
        (BreachDimension::Tokens, BreachScope::Cumulative),
        (BreachDimension::Dollars, BreachScope::PerRun),
        (BreachDimension::Dollars, BreachScope::Cumulative),
    ] {
        if uses
            .iter()
            .any(|limit| limit.dimension == dimension && limit.scope == scope)
        {
            continue;
        }
        let label = super::limits::limit_label(dimension, scope);
        match resolved(dimension, scope) {
            Some(ceiling) => not_metered.push(format!(
                "{label} {ceiling} ({})",
                source_of(dimension, scope)
            )),
            None => unset.push(label),
        }
    }
    let separator = format!(" {} ", look.glyphs.dot());
    if !not_metered.is_empty() {
        layers.push(("NOT METERED".to_string(), not_metered.join(&separator)));
    }
    if !unset.is_empty() {
        layers.push(("NO LIMIT".to_string(), unset.join(&separator)));
    }
    layers.push((
        "LATCHED".to_string(),
        if view.latched.is_empty() {
            "none".to_string()
        } else {
            view.latched
                .iter()
                .map(|latched| {
                    format!(
                        "{} ({})",
                        key_text(&latched.reason),
                        latched.action.as_str()
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        },
    ));
    layers.push(("SET ON THIS RUN".to_string(), limits_text(&view.limits)));
    if view.caller_limits.is_any_set() {
        layers.push((
            "SET BY THE CALLER".to_string(),
            format!(
                "{} (applies only where tighter)",
                limits_text(&view.caller_limits)
            ),
        ));
    }
    let notes = view
        .notes
        .iter()
        .map(|note| {
            format!(
                "{} note: {note}",
                look.paint(ui::palette::Role::Quiet, look.glyphs.bullet())
            )
        })
        .collect();
    let card = ui::card::Card::new(heading).fields(about);
    let card = if cells.is_empty() {
        card
    } else {
        card.grid(columns, cells)
    };
    card.fields(layers).lines(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_args() -> SetArgs {
        SetArgs {
            target: Some("my-agent".into()),
            selector: None,
            tokens_per_run: None,
            tokens_cumulative: None,
            dollars_per_run: None,
            dollars_cumulative: None,
            breach_action: None,
            clear: Vec::new(),
            dry_run: false,
            yes: false,
            json: false,
        }
    }

    #[test]
    fn the_flags_build_one_change_and_bad_ones_are_usage_errors() {
        let change = change_from(&SetArgs {
            tokens_per_run: Some(500_000),
            dollars_cumulative: Some("3.000001".into()),
            breach_action: Some("block".into()),
            clear: vec!["tokens-cumulative,dollars-per-run".into()],
            ..set_args()
        })
        .unwrap();
        assert_eq!(change.set.token_per_run, Some(500_000));
        assert_eq!(change.set.dollar_cumulative_micros, Some(Micros(3_000_001)));
        assert_eq!(change.set.breach_action, Some(BreachAction::Block));
        assert_eq!(
            change.clear,
            vec![
                RunLimitField::TokensCumulative,
                RunLimitField::DollarsPerRun
            ]
        );
        let body = change_body(&change);
        assert_eq!(body["dollars_cumulative"], "3.000001");
        assert_eq!(
            body["clear"],
            json!(["tokens-cumulative", "dollars-per-run"])
        );
        assert_eq!(body["breach_action"], "block");
        for bad in [
            set_args(),
            SetArgs {
                breach_action: Some("explode".into()),
                ..set_args()
            },
            SetArgs {
                clear: vec!["rate".into()],
                ..set_args()
            },
            SetArgs {
                dollars_per_run: Some("-1".into()),
                ..set_args()
            },
            SetArgs {
                tokens_per_run: Some(5),
                clear: vec!["tokens-per-run".into()],
                ..set_args()
            },
        ] {
            let err = change_from(&bad).unwrap_err();
            assert_eq!(crate::exit_code::classify(&*err).code(), 2, "{err}");
        }
        assert_eq!(micros_text(Micros(1_500_000)), "1.500000");
    }

    #[test]
    fn a_hosts_answer_to_a_dry_run_is_a_plan_a_refusal_or_a_reason_it_gave_none() {
        // Cites int-p4x0zk#ac5.
        let unusable = |answer: HostAnswer| match answer {
            HostAnswer::Unusable(reason) => reason,
            HostAnswer::Plan(_) => panic!("a plan"),
            HostAnswer::Refused(refusal) => panic!("refused: {}", refusal.message),
        };
        assert_eq!(unusable(host_answer(Ok(None))), "it sent no plan");
        assert_eq!(
            unusable(host_answer(Ok(Some(json!({"not": "a plan"}))))),
            "it sent no plan"
        );
        assert!(unusable(host_answer(Err(CallError::Unavailable(
            "the host stopped answering".into()
        ))))
        .contains("the host stopped answering"));
        assert_eq!(
            unusable(host_answer(Err(CallError::Coded {
                code: "store".into(),
                message: "the store is locked".into(),
            }))),
            "the store is locked"
        );
        // A refusal of the change itself is the answer, not a failed host.
        match host_answer(Err(CallError::Coded {
            code: "run-not-found".into(),
            message: "no such Run".into(),
        })) {
            HostAnswer::Refused(refusal) => assert_eq!(refusal.code, "run-not-found"),
            _ => panic!("a refusal"),
        }
        assert!(host_failed("service-host") && !host_failed("run-not-found"));
    }

    #[test]
    fn a_hosts_failure_is_named_once_and_carries_no_run() {
        // Cites int-p4x0zk#ac5.
        assert_eq!(
            unusable_reason(77, "the store is on fire"),
            "the local Service Host (pid 77) could not give a plan (the store is on fire)"
        );
        // A transport failure's own message already names the host.
        let own = "the local Service Host (pid 77) stopped answering: broken pipe";
        assert_eq!(unusable_reason(77, own), own);
    }

    #[test]
    fn a_set_wait_covers_a_breach_that_runs_the_stop_ladder() {
        // A lowering that breaches under `stop` runs the 30 s window and
        // the forced kill inside the act: the per-Run bound covers it.
        assert!(BUDGET_PER_RUN >= std::time::Duration::from_secs(30 + 5));
        assert_eq!(
            fanout::set_wait(2, BUDGET_PER_RUN),
            std::time::Duration::from_secs(10 + 2 * 45)
        );
    }

    #[test]
    fn every_set_result_says_the_limit_is_run_scoped() {
        let outcome = RunLimitsOutcome {
            run_id: hekma_engine::RunId::from_wire("run_A"),
            direction: hekma_engine::LimitsDirection::Raised,
            prior_limits: RunLimits::default(),
            limits: RunLimits {
                token_per_run: Some(500),
                dollar_per_run_micros: Some(Micros(2_000_000)),
                token_cumulative: Some(9),
                dollar_cumulative_micros: Some(Micros(1)),
                breach_action: Some(BreachAction::Pause),
                scent_check: None,
            },
            resolution: hekma_engine::PolicyResolution {
                tokens: hekma_engine::TokenBudget::none(),
                dollars: hekma_engine::CostCap::none(),
                action: BreachAction::Warn,
                effective_action: BreachAction::Warn,
                scent_check: hekma_engine::ScentCheckMode::Off,
                rate: None,
                sources: hekma_engine::LimitSources {
                    tokens_per_run: LimitSource::Run,
                    tokens_cumulative: LimitSource::Unset,
                    dollars_per_run: LimitSource::Unset,
                    dollars_cumulative: LimitSource::Unset,
                    breach_action: LimitSource::Default,
                    scent_check: LimitSource::Default,
                    rate: LimitSource::Unset,
                },
                fallback: None,
                unpriced: None,
                fail_closed: None,
            },
            fired: vec![hekma_engine::GovernanceDecision {
                dimension: hekma_engine::BreachDimension::Dollars,
                scope: hekma_engine::BreachScope::PerRun,
                action: BreachAction::Pause,
                limit: 2_000_000,
                observed: 2_500_000,
            }],
            re_armed: vec![hekma_engine::FENCE_REASON_ORDER[0]],
            fence_cleared: vec![hekma_engine::FENCE_REASON_ORDER[0]],
            notes: Vec::new(),
            dry_run: false,
            run_scoped: true,
        };
        let row = outcome_row(&outcome);
        assert_eq!(row.outcome, "raised");
        assert_eq!(row.field("run_scoped"), Some(&json!(true)));
        assert_eq!(row.field("note"), Some(&json!(RUN_SCOPED_NOTE)));
        let line = render_set(&row).unwrap();
        for needle in [
            "Run run_A raised",
            "tokens per-run 500",
            "dollars per-run $2.00",
            "tokens cumulative 9",
            "breach action pause",
            "re-armed tokens per-run",
            "fence lifted for tokens per-run",
            "breach: dollars per-run at $2.50",
        ] {
            assert!(line.contains(needle), "{needle}: {line}");
        }
        // The Run-scoped note rides the row; `fanout::finish` says it once,
        // after the rows, not on each line.
        assert!(!line.contains("set on this Run only"), "{line}");
        let planned = outcome_row(&RunLimitsOutcome {
            dry_run: true,
            ..outcome
        });
        assert_eq!(planned.outcome, "would-set");
        assert!(render_set(&planned)
            .unwrap()
            .contains("Run run_A would be raised"));
        assert!(render_set(&planned).unwrap().contains("would breach"));
        assert_eq!(limits_text(&RunLimits::default()), "no Run-level limit");
        assert_eq!(
            source_text(&LimitSource::Policy("team".into())),
            "policy:team"
        );
        assert_eq!(source_text(&LimitSource::Caller), "caller");
        for source in [
            LimitSource::Instance,
            LimitSource::Default,
            LimitSource::Unset,
        ] {
            assert!(!source_text(&source).is_empty());
        }
    }

    #[test]
    fn the_show_renderer_marks_absent_cumulative_scopes_the_caller_layer_and_notes() {
        use hekma_engine::{CostCap, LimitSources, RunStatus, ScentCheckMode, TokenBudget};
        let view = RunLimitsView {
            run: RunRecord {
                run_id: hekma_engine::RunId::from_wire("run_A"),
                control_depth: hekma_engine::ControlDepth::Supervised,
                wire_path: false,
                status: RunStatus::Active,
                anomalies: Vec::new(),
                parent_run_id: None,
                instance: Some("money".to_string()),
                process_owner: true,
                end_cause: None,
                created_at: "t".to_string(),
                updated_at: "t".to_string(),
                ended_at: None,
            },
            limits: RunLimits::default(),
            caller_limits: RunLimits {
                token_per_run: Some(7_000_000),
                ..RunLimits::default()
            },
            resolution: PolicyResolution {
                tokens: TokenBudget::none(),
                dollars: CostCap::none(),
                action: BreachAction::Pause,
                effective_action: BreachAction::Pause,
                scent_check: ScentCheckMode::Off,
                rate: None,
                sources: LimitSources {
                    tokens_per_run: LimitSource::Unset,
                    tokens_cumulative: LimitSource::Unset,
                    dollars_per_run: LimitSource::Unset,
                    dollars_cumulative: LimitSource::Unset,
                    breach_action: LimitSource::Unset,
                    scent_check: LimitSource::Unset,
                    rate: LimitSource::Unset,
                },
                fallback: None,
                unpriced: None,
                fail_closed: None,
            },
            usage: hekma_engine::RunUsage::default(),
            cumulative_usage: None,
            budget: None,
            latched: Vec::new(),
            notes: vec!["the dollar cap has no price".to_string()],
        };
        let rendered = render_view(&view);
        // No limit armed: every limit is named as unset, and the cumulative
        // use with no instance total is the dash.
        let unset = line_of(&rendered, "NO LIMIT");
        assert!(
            unset.contains("tokens cumulative") && unset.contains("dollars cumulative"),
            "{rendered}"
        );
        assert!(
            line_of(&rendered, "USED (est. $)").ends_with("cumulative —"),
            "{rendered}"
        );
        // The Breach Action and its source still show.
        assert!(
            line_of(&rendered, "ON BREACH").contains("pause (from"),
            "{rendered}"
        );
        // A set Caller layer names itself and where it applies.
        let caller_line = line_of(&rendered, "SET BY THE CALLER");
        assert!(
            caller_line.contains("(applies only where tighter)"),
            "{rendered}"
        );
        // …and its line carries the CALLER's own limits, never the Run's
        // (the Run here sets none).
        assert!(
            caller_line.contains("tokens per-run 7000000"),
            "the Caller line carries the Caller's limit"
        );
        assert!(
            !caller_line.contains("no Run-level limit"),
            "the Caller line never shows the Run's own limits"
        );
        assert!(
            line_of(&rendered, "SET ON THIS RUN").contains("no Run-level limit"),
            "{rendered}"
        );
        // The read's notes ride along as note lines.
        assert!(
            rendered.contains("• note: the dollar cap has no price"),
            "{rendered}"
        );
        // No Caller layer: no Caller line at all — printing one would read
        // as a limit the Caller never set.
        let rendered = render_view(&RunLimitsView {
            caller_limits: RunLimits::default(),
            ..view.clone()
        });
        assert!(
            !rendered.contains("SET BY THE CALLER"),
            "an unset Caller layer prints no line"
        );
        // A dollar cap that resolves but has no Rate to price it is not
        // armed (the view carries no budget), yet it is set: it reads as not
        // metered, never as "no limit".
        let mut unpriced = view.clone();
        unpriced.resolution.dollars.per_run = Some(Micros(3_000_000));
        unpriced.resolution.sources.dollars_per_run = LimitSource::Run;
        let rendered = render_view(&unpriced);
        let not_metered = line_of(&rendered, "NOT METERED");
        assert!(
            not_metered.contains("dollars per run $3.00 ("),
            "{rendered}"
        );
        assert!(
            !line_of(&rendered, "NO LIMIT").contains("dollars per run"),
            "{rendered}"
        );
        assert!(!render_view(&view).contains("NOT METERED"));
        // An armed limit draws its row: use, meter, left and source.
        let rendered = render_view(&RunLimitsView {
            usage: hekma_engine::RunUsage {
                input_tokens: 400,
                output_tokens: 100,
                ..Default::default()
            },
            budget: Some(hekma_engine::BudgetView {
                per_run_limit: Some(1000),
                per_run_remaining: Some(500),
                cumulative_limit: None,
                cumulative_remaining: None,
                per_run_cost_cap: None,
                per_run_dollars_remaining: None,
                cumulative_cost_cap: None,
                cumulative_dollars_remaining: None,
                estimate_label: None,
                breach_action: BreachAction::Pause,
                policies: Vec::new(),
            }),
            ..view.clone()
        });
        let row = line_of(&rendered, "tokens per run");
        assert!(row.contains("500 / 1000"), "{rendered}");
        assert!(row.contains("█████░░░░░│   50%"), "{rendered}");
        assert!(!line_of(&rendered, "NO LIMIT").contains("tokens per run"));
    }

    /// The line of `rendered` that starts with `label`.
    fn line_of<'a>(rendered: &'a str, label: &str) -> &'a str {
        rendered
            .lines()
            .find(|line| line.starts_with(label))
            .unwrap_or_else(|| panic!("no {label} line: {rendered}"))
    }

    /// The card `budget show` prints, plain Unicode at 132 columns.
    fn render_view(view: &RunLimitsView) -> String {
        let look = ui::testing::plain();
        budget_card(look, view).render(look, 132).join("\n")
    }

    #[test]
    fn a_dollars_per_run_flag_carries_its_micros_text_in_the_change_body() {
        // A value whose micros text needs its zero padding: five cents is
        // 50000 micros, and written unpadded that reads back as "0.50000"
        // — half a dollar of cap the caller never asked for.
        let change = change_from(&SetArgs {
            dollars_per_run: Some("0.05".into()),
            ..set_args()
        })
        .unwrap();
        let body = change_body(&change);
        assert_eq!(body["dollars_per_run"], "0.050000");
        // A value that needs no padding carries through unchanged.
        let change = change_from(&SetArgs {
            dollars_per_run: Some("0.5".into()),
            ..set_args()
        })
        .unwrap();
        assert_eq!(change_body(&change)["dollars_per_run"], "0.500000");
    }

    #[test]
    fn a_planned_change_on_a_ghost_run_is_refused_as_run_not_found() {
        // Cites int-c1szt6#ac1.
        // The dry-run answer carries a per-run Err when the engine does
        // not know the id — plan_outcome surfaces it as a refusal naming the
        // Run. The None fallback builds the same refusal, so this pins
        // the outcome, not the arm: the Some(Err) arm's pass-through is
        // pinned by a_planned_change_on_an_ended_run_keeps_the_engines_refusal.
        let tmp = tempfile::TempDir::new().unwrap();
        let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
        let change = change_from(&SetArgs {
            tokens_per_run: Some(500_000),
            ..set_args()
        })
        .unwrap();
        let refusal = plan_outcome(&engine, "run_ghost", &change).unwrap_err();
        assert_eq!(refusal.code, "run-not-found");
        assert_eq!(refusal.message, "no Run has the id `run_ghost`");
    }

    #[test]
    fn a_planned_change_on_an_ended_run_keeps_the_engines_refusal() {
        // Cites int-c1szt6#ac2.
        // The Some((_, Err(err))) arm hands the ENGINE's own refusal
        // through, code and wording alike — a refusal the None fallback
        // cannot produce (it builds run-not-found). An announced Run owns
        // no process, so it closes without a stop; a change planned on
        // the ended Run comes back as the engine's run-ended refusal.
        let tmp = tempfile::TempDir::new().unwrap();
        let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
        let facade = engine.blocking();
        facade
            .create_binding(hekma_engine::BindingSpec {
                name: "planned".to_string(),
                prefix: "/planned".to_string(),
                upstream: "http://127.0.0.1:9".to_string(),
                labels: Vec::new(),
                custodied_key: None,
                identity_headers: None,
            })
            .unwrap();
        let issued = facade
            .issue_binding_credential("planned", hekma_engine::BindingCredentialClass::Announce)
            .unwrap();
        let credential = match facade
            .announce_credential(issued.token.expose_secret())
            .unwrap()
        {
            hekma_engine::AnnounceCredentialState::Active(credential) => credential,
            other => panic!("the issued credential is not active: {other:?}"),
        };
        let announced = facade
            .announce(credential, "external-1", Vec::new())
            .unwrap();
        let run_id = announced.view.record.run_id.to_string();
        facade.close_run(&run_id).unwrap();
        let change = change_from(&SetArgs {
            tokens_per_run: Some(500_000),
            ..set_args()
        })
        .unwrap();
        let refusal = plan_outcome(&engine, &run_id, &change).unwrap_err();
        assert_eq!(refusal.code, "run-ended");
        assert_eq!(
            refusal.message,
            format!("Run `{run_id}` has ended, so it cannot change")
        );
    }
}
