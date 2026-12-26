//! `hekma policy` — Policies (story 21-3, PRD FR-60).
//!
//! A Policy is a set of limits — Token Budgets, Cost Caps, a Breach Action —
//! the Operator sets for every Run its Selector matches by bound label.
//! Limits set explicitly on an agent or a Run outrank every Policy; the
//! stored `default` Policy fills whatever nothing else sets (its Breach
//! Action is `warn`), and it carries the model-keyed Rate table.
//!
//! Results go to stdout (human lines or the `--json` document), diagnostics
//! and refusals to stderr (AD-12). Reads and `--dry-run` open `state.db`
//! read-only and start no Service Host; each write is one `/v0/policies`
//! call routed to the state root's local Service Host (AD-20). Before a
//! create, change or delete, the write is planned read-only: when it would breach a
//! matched Run at once, the CLI shows what fires and asks on a terminal
//! (`--yes` skips the question; with no terminal it warns on stderr and
//! goes ahead — see `breach_confirm`).

use std::collections::BTreeMap;

use hekma_engine::{
    parse_dollars_to_micros, render_dollars_bare, BreachAction, Micros, PolicyBreachAtOnce,
    PolicyChange, PolicyLimits, PolicyOutcome, PolicyRecord, Rate, RunError, Selector,
};
use serde_json::{json, Value};

use super::agent::{open_read_only_engine, route, RoutedError};
use super::breach_confirm::{self, FiredRun};
use super::host_client::{segment, CallError};
use crate::cli::run::{map_run_code, run_error_class};
use crate::error::RunInvalid;
use crate::ui;

/// The `--json` document's schema version (the policy family).
const POLICY_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// The limit flags shared by `create` and `change`.
#[derive(Clone, Debug, Default)]
pub struct LimitFlags {
    pub tokens_per_run: Option<u64>,
    pub tokens_cumulative: Option<u64>,
    /// Dollars, as typed (`3.00`, `$3`).
    pub dollars_per_run: Option<String>,
    pub dollars_cumulative: Option<String>,
    pub breach_action: Option<String>,
    /// Story 22-3: `off`, `shadow` or `enforce`.
    pub scent_check: Option<String>,
    /// Dollars per 1M tokens, as typed.
    pub rate_input: Option<String>,
    pub rate_output: Option<String>,
    pub rate_cached: Option<String>,
    pub rate_cache_write: Option<String>,
    pub rate_reasoning: Option<String>,
    pub tokens_hourly: Option<u64>,
    pub tokens_daily: Option<u64>,
    pub tokens_monthly: Option<u64>,
    pub dollars_hourly: Option<String>,
    pub dollars_daily: Option<String>,
    pub dollars_monthly: Option<String>,
    pub binding_tokens_cumulative: Option<u64>,
    pub binding_dollars_cumulative: Option<String>,
}

/// `hekma policy create|change` arguments.
pub struct WriteArgs {
    pub name: String,
    pub selector: Option<String>,
    pub limits: LimitFlags,
    /// `change` only: limits to clear (`tokens-per-run`, …, `rate`,
    /// `rate:<model>`).
    pub clear: Vec<String>,
    /// `change default` only: the model the `--rate-*` flags price.
    pub rate_for: Option<String>,
    pub dry_run: bool,
    /// Go ahead without asking when the write breaches a Run at once.
    pub yes: bool,
    pub json: bool,
}

fn invalid(message: impl Into<String>) -> Box<dyn std::error::Error> {
    RunInvalid {
        message: message.into(),
        ..Default::default()
    }
    .into()
}

fn dollars(flag: &str, value: &str) -> Result<u64, Box<dyn std::error::Error>> {
    let micros =
        parse_dollars_to_micros(value).map_err(|err| invalid(format!("--{flag}: {err}")))?;
    u64::try_from(micros.0).map_err(|_| invalid(format!("--{flag}: must not be negative")))
}

fn parse_action(value: &str) -> Result<BreachAction, Box<dyn std::error::Error>> {
    serde_json::from_value(Value::String(value.to_string())).map_err(|_| {
        invalid(format!(
            "--breach-action: `{value}` is not a Breach Action (warn, pause, stop or block)"
        ))
    })
}

/// The Rate the `--rate-*` flags describe, if any were given. Input and
/// output are both required: a half-set Rate would price nothing.
fn rate_from(flags: &LimitFlags) -> Result<Option<Rate>, Box<dyn std::error::Error>> {
    match (&flags.rate_input, &flags.rate_output) {
        (None, None) if flags.rate_cached.is_none() => Ok(None),
        (Some(input), Some(output)) => Ok(Some(Rate {
            input_micros_per_1m: dollars("rate-input", input)?,
            output_micros_per_1m: dollars("rate-output", output)?,
            cached_micros_per_1m: flags
                .rate_cached
                .as_deref()
                .map(|cached| dollars("rate-cached", cached))
                .transpose()?,
        })),
        _ => Err(invalid(
            "a Rate needs both --rate-input and --rate-output (dollars per 1M tokens)",
        )),
    }
}

/// Build the engine request from the flags, before anything is opened.
fn change_from(args: &WriteArgs, create: bool) -> Result<PolicyChange, Box<dyn std::error::Error>> {
    let selector = args
        .selector
        .as_deref()
        .map(|raw| Selector::parse(raw).map_err(|err| invalid(format!("--selector: {err}"))))
        .transpose()?;
    if create && selector.is_none() {
        return Err(invalid(
            "a Policy needs a --selector naming the bound labels of the Runs it governs \
             (key=value[,key=value...]); to set limits for every Run, change the default \
             Policy: hekma policy change default ...",
        ));
    }
    let flags = &args.limits;
    let rate = rate_from(flags)?;
    let mut rates = BTreeMap::new();
    let mut flat_rate = rate;
    if let Some(model) = &args.rate_for {
        let Some(rate) = rate else {
            return Err(invalid(
                "--rate-for needs --rate-input and --rate-output (dollars per 1M tokens)",
            ));
        };
        rates.insert(model.clone(), Some(rate));
        flat_rate = None;
    }
    let mut clear = Vec::new();
    for entry in args.clear.iter().flat_map(|raw| raw.split(',')) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        match entry.strip_prefix("rate:") {
            Some(model) if !model.is_empty() => {
                rates.insert(model.to_string(), None);
            }
            _ => {
                // A known limit name or a refusal (exit 2): a typo would
                // otherwise report success while clearing nothing.
                if !matches!(
                    entry,
                    "tokens-per-run"
                        | "tokens-cumulative"
                        | "dollars-per-run"
                        | "dollars-cumulative"
                        | "breach-action"
                        | "scent-check"
                        | "rate"
                ) {
                    return Err(invalid(format!(
                        "--clear: `{entry}` is not a limit field (tokens-per-run, \
                         tokens-cumulative, dollars-per-run, dollars-cumulative, \
                         breach-action, scent-check, rate, rate:<model>)"
                    )));
                }
                clear.push(entry.to_string());
            }
        }
    }
    Ok(PolicyChange {
        name: args.name.clone(),
        selector,
        set: PolicyLimits {
            tokens_per_run: flags.tokens_per_run,
            tokens_cumulative: flags.tokens_cumulative,
            dollars_per_run_micros: flags
                .dollars_per_run
                .as_deref()
                .map(|value| dollars("dollars-per-run", value))
                .transpose()?,
            dollars_cumulative_micros: flags
                .dollars_cumulative
                .as_deref()
                .map(|value| dollars("dollars-cumulative", value))
                .transpose()?,
            breach_action: flags
                .breach_action
                .as_deref()
                .map(parse_action)
                .transpose()?,
            scent_check: flags
                .scent_check
                .as_deref()
                .map(|value| {
                    hekma_engine::ScentCheckMode::from_wire(value).ok_or_else(|| {
                        invalid(format!(
                            "--scent-check: `{value}` is not a Scent-Check Mode (off, shadow or \
                             enforce)"
                        ))
                    })
                })
                .transpose()?,
            rate: flat_rate,
        },
        clear,
        rates,
    })
}

/// A routed refusal as the CLI's exit class.
fn routed_error(err: RoutedError) -> Box<dyn std::error::Error> {
    match err {
        RoutedError::Call(CallError::Coded { code, message }) => map_run_code(&code, message),
        other => other.into_diagnostic(),
    }
}

fn engine_error(err: RunError) -> Box<dyn std::error::Error> {
    let message = err.to_string();
    run_error_class(&err, message)
}

/// A micro-dollar amount as `$X.XX`, through the engine's one currency
/// module (callers carry the estimate qualifier: `est.` or `(estimated)`).
fn render_micros(micros: u64) -> String {
    render_dollars_bare(Micros(i64::try_from(micros).unwrap_or(i64::MAX)))
}

pub(crate) fn limits_summary(limits: &PolicyLimits) -> String {
    let mut parts = Vec::new();
    if let Some(tokens) = limits.tokens_per_run {
        parts.push(format!("tokens/run {tokens}"));
    }
    if let Some(tokens) = limits.tokens_cumulative {
        parts.push(format!("tokens cumulative {tokens}"));
    }
    if let Some(micros) = limits.dollars_per_run_micros {
        parts.push(format!("est. {}/run", render_micros(micros)));
    }
    if let Some(micros) = limits.dollars_cumulative_micros {
        parts.push(format!("est. {} cumulative", render_micros(micros)));
    }
    if let Some(action) = limits.breach_action {
        parts.push(format!("on breach {}", action_str(action)));
    }
    if let Some(mode) = limits.scent_check {
        parts.push(format!("scent-check {}", mode.as_str()));
    }
    if let Some(rate) = limits.rate {
        if let Some(cached) = rate.cached_micros_per_1m {
            parts.push(format!(
                "rate {}/{}/{} per 1M in/out/cached",
                render_micros(rate.input_micros_per_1m),
                render_micros(rate.output_micros_per_1m),
                render_micros(cached),
            ));
        } else {
            parts.push(format!(
                "rate {}/{} per 1M in/out",
                render_micros(rate.input_micros_per_1m),
                render_micros(rate.output_micros_per_1m)
            ));
        }
    }
    if parts.is_empty() {
        "no limits".to_string()
    } else {
        parts.join(", ")
    }
}

fn action_str(action: BreachAction) -> String {
    serde_json::to_value(action)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn policy_line(policy: &PolicyRecord) -> String {
    let selector = policy
        .selector
        .as_ref()
        .map(|selector| selector.to_string())
        .unwrap_or_else(|| "(every Run)".to_string());
    format!(
        "{}  {}  {}",
        policy.name,
        selector,
        limits_summary(&policy.limits)
    )
}

/// `hekma policy list`.
pub fn list(json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let policies = engine.blocking().policies().map_err(engine_error)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "schema_version": POLICY_DOCUMENT_SCHEMA_VERSION,
                "policies": policies,
            }))?
        );
        return Ok(());
    }
    for policy in &policies {
        println!("{}", policy_line(policy));
    }
    Ok(())
}

/// `hekma policy show <name>`.
pub fn show(name: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let policy = engine.blocking().policy(name).map_err(engine_error)?;
    let window_limits = engine
        .blocking()
        .get_policy_window_limits(name)
        .unwrap_or_else(|_| hekma_engine::WindowBudget::none());
    let rate_tiers = engine
        .blocking()
        .get_policy_rate_tiers(name)
        .unwrap_or_default();
    if json {
        let mut doc = json!({
            "schema_version": POLICY_DOCUMENT_SCHEMA_VERSION,
            "policy": policy,
        });
        if window_limits.is_set() {
            doc["window_limits"] = serde_json::to_value(window_limits)?;
        }
        if !rate_tiers.is_empty() {
            doc["rate_tiers"] = serde_json::to_value(rate_tiers)?;
        }
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(());
    }
    policy_card_with_finops(ui::Look::stdout(), &policy, &window_limits, &rate_tiers).print();
    Ok(())
}

/// A Rate as `$2.00 in / $8.00 out per 1M tokens (estimated)`, including the
/// cached-input rate when configured.
fn rate_text(
    input_micros_per_1m: u64,
    output_micros_per_1m: u64,
    cached_micros_per_1m: Option<u64>,
) -> String {
    match cached_micros_per_1m {
        Some(cached) => format!(
            "{} in / {} out / {} cached per 1M tokens (estimated)",
            render_micros(input_micros_per_1m),
            render_micros(output_micros_per_1m),
            render_micros(cached),
        ),
        None => format!(
            "{} in / {} out per 1M tokens (estimated)",
            render_micros(input_micros_per_1m),
            render_micros(output_micros_per_1m)
        ),
    }
}

/// `hekma policy show` (plan PR 2.5b): one card, a line per set limit.
#[cfg(test)]
fn policy_card(look: ui::Look, policy: &PolicyRecord) -> ui::card::Card {
    policy_card_with_finops(
        look,
        policy,
        &hekma_engine::WindowBudget::none(),
        &std::collections::BTreeMap::new(),
    )
}

fn policy_card_with_finops(
    look: ui::Look,
    policy: &PolicyRecord,
    window_limits: &hekma_engine::WindowBudget,
    rate_tiers: &std::collections::BTreeMap<String, hekma_engine::RateTiers>,
) -> ui::card::Card {
    let limits = &policy.limits;
    let mut fields = vec![(
        "SELECTOR".to_string(),
        policy
            .selector
            .as_ref()
            .map(|selector| selector.to_string())
            .unwrap_or_else(|| "(every Run)".to_string()),
    )];
    let mut field = |label: &str, value: Option<String>| {
        if let Some(value) = value {
            fields.push((label.to_string(), value));
        }
    };
    field(
        "TOKENS PER RUN",
        limits.tokens_per_run.map(|tokens| tokens.to_string()),
    );
    field(
        "TOKENS CUMULATIVE",
        limits.tokens_cumulative.map(|tokens| tokens.to_string()),
    );
    field(
        "DOLLARS PER RUN (est.)",
        limits.dollars_per_run_micros.map(render_micros),
    );
    field(
        "DOLLARS CUMULATIVE (est.)",
        limits.dollars_cumulative_micros.map(render_micros),
    );
    field(
        "TOKENS HOURLY",
        window_limits.hourly_tokens.map(|t| t.to_string()),
    );
    field(
        "TOKENS DAILY",
        window_limits.daily_tokens.map(|t| t.to_string()),
    );
    field(
        "TOKENS MONTHLY",
        window_limits.monthly_tokens.map(|t| t.to_string()),
    );
    field(
        "DOLLARS HOURLY (est.)",
        window_limits
            .hourly_dollars_micros
            .and_then(|m| u64::try_from(m.get()).ok())
            .map(render_micros),
    );
    field(
        "DOLLARS DAILY (est.)",
        window_limits
            .daily_dollars_micros
            .and_then(|m| u64::try_from(m.get()).ok())
            .map(render_micros),
    );
    field(
        "DOLLARS MONTHLY (est.)",
        window_limits
            .monthly_dollars_micros
            .and_then(|m| u64::try_from(m.get()).ok())
            .map(render_micros),
    );
    field(
        "BINDING TOKENS CUMULATIVE",
        window_limits
            .binding_cumulative_tokens
            .map(|t| t.to_string()),
    );
    field(
        "BINDING DOLLARS CUMULATIVE (est.)",
        window_limits
            .binding_cumulative_dollars_micros
            .and_then(|m| u64::try_from(m.get()).ok())
            .map(render_micros),
    );
    let _ = rate_tiers;
    field("ON BREACH", limits.breach_action.map(action_str));
    field(
        "SCENT-CHECK",
        limits.scent_check.map(|mode| mode.as_str().to_string()),
    );
    field(
        "RATE",
        limits.rate.map(|rate| {
            rate_text(
                rate.input_micros_per_1m,
                rate.output_micros_per_1m,
                rate.cached_micros_per_1m,
            )
        }),
    );
    for (model, rate) in &policy.rates {
        fields.push((
            format!("RATE {model}"),
            rate_text(
                rate.input_micros_per_1m,
                rate.output_micros_per_1m,
                rate.cached_micros_per_1m,
            ),
        ));
    }
    if fields.len() == 1 {
        fields.push(("LIMITS".to_string(), "no limits".to_string()));
    }
    ui::card::Card::new(ui::card::heading(
        look,
        &format!("Policy {}", policy.name),
        None,
    ))
    .fields(fields)
}

/// Print a write's outcome. A dry run also names the open Runs the write
/// would breach at once (`breaches`: one line each on stdout, and the
/// `breaches` array in `--json`).
fn print_outcome(
    verb: &str,
    name: &str,
    outcome: &PolicyOutcome,
    breaches: &[PolicyBreachAtOnce],
    dry_run: bool,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if json {
        let mut document = json!({
            "schema_version": POLICY_DOCUMENT_SCHEMA_VERSION,
            "policy": outcome.record,
            "matched": outcome.matched,
            "fallbacks": outcome.fallbacks,
            "notes": outcome.notes,
            "dry_run": dry_run,
        });
        if dry_run {
            document["breaches"] = serde_json::to_value(breaches)?;
        }
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    let line = |lead: String| {
        format!(
            "{lead}: {} open Run(s) matched, {} fall back to `warn` at their Control Depth",
            outcome.matched, outcome.fallbacks
        )
    };
    if dry_run {
        println!("{}", line(format!("would {verb} Policy `{name}`")));
    } else {
        // A write that happened leads with the `✓` (plan PR 2.5b).
        println!(
            "{}",
            ui::success_text(line(format!("{verb}d Policy `{name}`")))
        );
    }
    for breach in breaches {
        let who = match &breach.instance {
            Some(agent) => format!("Run {} (agent {agent})", breach.run_id.as_str()),
            None => format!("Run {}", breach.run_id.as_str()),
        };
        for fired in &breach.fired {
            println!(
                "  {who} would breach at once: {}",
                breach_confirm::breach_text(fired)
            );
        }
    }
    for note in &outcome.notes {
        eprintln!("note: {note}");
    }
    Ok(())
}

fn outcome_from(document: Option<Value>) -> PolicyOutcome {
    let document = document.unwrap_or(Value::Null);
    PolicyOutcome {
        record: document
            .get("policy")
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok()),
        matched: document
            .get("matched")
            .and_then(Value::as_u64)
            .unwrap_or_default() as usize,
        fallbacks: document
            .get("fallbacks")
            .and_then(Value::as_u64)
            .unwrap_or_default() as usize,
        notes: document
            .get("notes")
            .cloned()
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default(),
    }
}

/// The Policy write a plan is for.
#[derive(Clone, Copy)]
enum Write<'a> {
    Create(&'a PolicyChange),
    Change(&'a PolicyChange),
    Delete(&'a str),
}

/// The open Runs `write` would breach at once, planned read-only. A write
/// its own dry run refuses plans nothing: the write reports the refusal.
/// A plan that cannot be read (a state directory that will not open, a
/// store error) is kept as unchecked, never as "nothing fires".
fn plan_write(write: Write<'_>) -> breach_confirm::Plan {
    let engine = match open_read_only_engine() {
        Ok(engine) => engine,
        Err(err) => return breach_confirm::Plan::unchecked(err),
    };
    let facade = engine.blocking();
    let dry = match write {
        Write::Create(change) => facade.create_policy(change.clone(), true).map(drop),
        Write::Change(change) => facade.change_policy(change.clone(), true).map(drop),
        Write::Delete(name) => facade.delete_policy(name, true).map(drop),
    };
    match dry {
        Ok(()) => {}
        Err(err @ RunError::Store(_)) => return breach_confirm::Plan::unchecked(err),
        Err(_) => return breach_confirm::Plan::default(),
    }
    let planned = match write {
        Write::Create(change) | Write::Change(change) => {
            facade.plan_policy_breaches(change.clone())
        }
        Write::Delete(name) => facade.plan_policy_delete_breaches(name),
    };
    match planned {
        Ok(planned) => breach_confirm::Plan {
            runs: planned
                .into_iter()
                .map(|run| FiredRun {
                    run_id: run.run_id.to_string(),
                    agent: run.instance,
                    fired: run.fired,
                })
                .collect(),
            unchecked: Vec::new(),
        },
        Err(err) => breach_confirm::Plan::unchecked(err),
    }
}

/// Confirm `write` when it would breach a matched Run at once (or its
/// plan could not be read). `false`: the question was answered no, and
/// the declined result is printed.
fn confirm_write(
    write: Write<'_>,
    verb: &str,
    name: &str,
    yes: bool,
    json: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    if breach_confirm::confirm(&plan_write(write), yes)? {
        return Ok(true);
    }
    crate::ui::note("Nothing was changed.");
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&declined_document(verb, name))?
        );
    }
    Ok(false)
}

/// The `--json` document of a write the question declined: nothing was
/// written, so `policy` is null and nothing matched.
fn declined_document(verb: &str, name: &str) -> Value {
    json!({
        "schema_version": POLICY_DOCUMENT_SCHEMA_VERSION,
        "verb": verb,
        "name": name,
        "declined": true,
        "policy": Value::Null,
        "matched": 0,
        "fallbacks": 0,
        "notes": [],
        "dry_run": false,
    })
}

/// `hekma policy create <name> --selector ...`.
pub fn create(args: WriteArgs) -> Result<(), Box<dyn std::error::Error>> {
    if args.rate_for.is_some() {
        return Err(invalid(
            "--rate-for edits the default Policy's Rate table: hekma policy change default \
             --rate-for <model> ...",
        ));
    }
    let change = change_from(&args, true)?;
    let finops_patch = parse_window_and_tier_flags(args.rate_for.as_deref(), &args.limits)?;
    if !args.dry_run
        && !confirm_write(
            Write::Create(&change),
            "create",
            &args.name,
            args.yes,
            args.json,
        )?
    {
        return Ok(());
    }
    let (outcome, breaches) = if args.dry_run {
        let engine = open_read_only_engine()?;
        let outcome = engine
            .blocking()
            .create_policy(change.clone(), true)
            .map_err(engine_error)?;
        let breaches = engine
            .blocking()
            .plan_policy_breaches(change)
            .map_err(engine_error)?;
        (outcome, breaches)
    } else {
        let limits = serde_json::to_value(&change.set)?;
        let mut body = json!({
            "name": change.name,
            "selector": change.selector.as_ref().map(|selector| selector.to_string()),
        });
        if let (Value::Object(body), Value::Object(limits)) = (&mut body, limits) {
            body.extend(limits);
        }
        let outcome = outcome_from(
            route("POST", "/v0/policies", Some(body))
                .map_err(routed_error)?
                .value,
        );
        apply_parsed_window_and_tier_flags(&args.name, &finops_patch, false)?;
        (outcome, Vec::new())
    };
    print_outcome(
        "create",
        &args.name,
        &outcome,
        &breaches,
        args.dry_run,
        args.json,
    )
}

/// `hekma policy change <name> ...`.
pub fn change(args: WriteArgs) -> Result<(), Box<dyn std::error::Error>> {
    let change = change_from(&args, false)?;
    let finops_patch = parse_window_and_tier_flags(args.rate_for.as_deref(), &args.limits)?;
    if !args.dry_run
        && !confirm_write(
            Write::Change(&change),
            "change",
            &args.name,
            args.yes,
            args.json,
        )?
    {
        return Ok(());
    }
    let (outcome, breaches) = if args.dry_run {
        let engine = open_read_only_engine()?;
        let outcome = engine
            .blocking()
            .change_policy(change.clone(), true)
            .map_err(engine_error)?;
        let breaches = engine
            .blocking()
            .plan_policy_breaches(change)
            .map_err(engine_error)?;
        (outcome, breaches)
    } else {
        let mut set_rates = serde_json::Map::new();
        let mut remove_rates = Vec::new();
        for (model, rate) in &change.rates {
            match rate {
                Some(rate) => {
                    set_rates.insert(model.clone(), serde_json::to_value(rate)?);
                }
                None => remove_rates.push(model.clone()),
            }
        }
        let body = json!({
            "selector": change.selector.as_ref().map(|selector| selector.to_string()),
            "set": change.set,
            "clear": change.clear,
            "rates": { "set": set_rates, "remove": remove_rates },
        });
        let body = match body {
            Value::Object(mut map) => {
                if map.get("selector").is_some_and(Value::is_null) {
                    map.remove("selector");
                }
                Value::Object(map)
            }
            other => other,
        };
        let outcome = outcome_from(
            route(
                "PATCH",
                &format!("/v0/policies/{}", segment(&args.name)),
                Some(body),
            )
            .map_err(routed_error)?
            .value,
        );
        apply_parsed_window_and_tier_flags(&args.name, &finops_patch, true)?;
        (outcome, Vec::new())
    };
    print_outcome(
        "change",
        &args.name,
        &outcome,
        &breaches,
        args.dry_run,
        args.json,
    )
}

/// `hekma policy delete <name>` (a delete can breach at once too: the
/// Runs it governed fall to a lower ceiling).
pub fn delete(
    name: &str,
    dry_run: bool,
    yes: bool,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if !dry_run && !confirm_write(Write::Delete(name), "delete", name, yes, json)? {
        return Ok(());
    }
    let (outcome, breaches) = if dry_run {
        let engine = open_read_only_engine()?;
        let outcome = engine
            .blocking()
            .delete_policy(name, true)
            .map_err(engine_error)?;
        let breaches = engine
            .blocking()
            .plan_policy_delete_breaches(name)
            .map_err(engine_error)?;
        (outcome, breaches)
    } else {
        route("DELETE", &format!("/v0/policies/{}", segment(name)), None).map_err(routed_error)?;
        (PolicyOutcome::default(), Vec::new())
    };
    if !dry_run && !json {
        println!("deleted Policy `{name}`");
        return Ok(());
    }
    print_outcome("delete", name, &outcome, &breaches, dry_run, json)
}

struct ParsedRateTier {
    model: String,
    cache_write: Option<u64>,
    reasoning: Option<u64>,
    base: Option<hekma_engine::Rate>,
}

/// Validated window-budget & extended-rate-tier patch parsed BEFORE any
/// Policy mutation or `--dry-run` (AI-55 H5).
struct ParsedFinopsFlags {
    window: hekma_engine::WindowBudget,
    rate_tier: Option<ParsedRateTier>,
}

fn parse_window_and_tier_flags(
    rate_for: Option<&str>,
    flags: &LimitFlags,
) -> Result<ParsedFinopsFlags, Box<dyn std::error::Error>> {
    let mut window = hekma_engine::WindowBudget::none();
    window.hourly_tokens = flags.tokens_hourly;
    window.daily_tokens = flags.tokens_daily;
    window.monthly_tokens = flags.tokens_monthly;
    window.hourly_dollars_micros = flags
        .dollars_hourly
        .as_deref()
        .map(|v| dollars("dollars-hourly", v).map(|m| Micros(m as i64)))
        .transpose()?;
    window.daily_dollars_micros = flags
        .dollars_daily
        .as_deref()
        .map(|v| dollars("dollars-daily", v).map(|m| Micros(m as i64)))
        .transpose()?;
    window.monthly_dollars_micros = flags
        .dollars_monthly
        .as_deref()
        .map(|v| dollars("dollars-monthly", v).map(|m| Micros(m as i64)))
        .transpose()?;
    window.binding_cumulative_tokens = flags.binding_tokens_cumulative;
    window.binding_cumulative_dollars_micros = flags
        .binding_dollars_cumulative
        .as_deref()
        .map(|v| dollars("binding-dollars-cumulative", v).map(|m| Micros(m as i64)))
        .transpose()?;
    let rate_tier = if flags.rate_cache_write.is_some() || flags.rate_reasoning.is_some() {
        let Some(model) = rate_for else {
            return Err(invalid(
                "--rate-cache-write and --rate-reasoning require --rate-for <MODEL>",
            ));
        };
        let cw = flags
            .rate_cache_write
            .as_deref()
            .map(|v| dollars("rate-cache-write", v))
            .transpose()?;
        let reasoning = flags
            .rate_reasoning
            .as_deref()
            .map(|v| dollars("rate-reasoning", v))
            .transpose()?;
        let base = rate_from(flags)?;
        Some(ParsedRateTier {
            model: model.to_string(),
            cache_write: cw,
            reasoning,
            base,
        })
    } else {
        None
    };
    Ok(ParsedFinopsFlags { window, rate_tier })
}

/// Persist validated rolling UTC window / binding-cumulative ceilings and
/// extended rate tiers onto `name`, merging with existing values on `change`
/// so omitted sibling fields are never wiped (AI-55 H5).
fn apply_parsed_window_and_tier_flags(
    name: &str,
    parsed: &ParsedFinopsFlags,
    merge_existing: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if parsed.window.is_set() {
        let effective = if merge_existing {
            let existing = route(
                "GET",
                &format!("/v0/policies/{}/window-limits", segment(name)),
                None,
            )
            .ok()
            .and_then(|r| r.value)
            .and_then(|v| serde_json::from_value::<hekma_engine::WindowBudget>(v).ok())
            .unwrap_or_else(hekma_engine::WindowBudget::none);
            parsed.window.merge_fallback(&existing)
        } else {
            parsed.window
        };
        route(
            "PUT",
            &format!("/v0/policies/{}/window-limits", segment(name)),
            Some(serde_json::to_value(effective)?),
        )
        .map_err(routed_error)?;
    }
    if let Some(ParsedRateTier {
        model,
        cache_write: cw,
        reasoning,
        base,
    }) = &parsed.rate_tier
    {
        let existing_tier = if merge_existing {
            route(
                "GET",
                &format!("/v0/policies/{}/rate-tiers", segment(name)),
                None,
            )
            .ok()
            .and_then(|r| r.value)
            .and_then(|v| {
                serde_json::from_value::<std::collections::BTreeMap<String, hekma_engine::RateTiers>>(
                    v,
                )
                .ok()
            })
            .and_then(|map| map.get(model).copied())
        } else {
            None
        };
        let mut tiers = existing_tier
            .unwrap_or_else(|| hekma_engine::RateTiers::from_rate(base.unwrap_or_default()));
        if let Some(b) = base {
            tiers.base = *b;
        }
        if let Some(v) = cw {
            tiers = tiers.with_cache_write(*v);
        }
        if let Some(v) = reasoning {
            tiers = tiers.with_reasoning(*v);
        }
        route(
            "PUT",
            &format!(
                "/v0/policies/{}/rate-tiers/{}",
                segment(name),
                segment(model)
            ),
            Some(serde_json::to_value(tiers)?),
        )
        .map_err(routed_error)?;
    }
    Ok(())
}

/// `hekma policy load-catalog <name> <catalog> [--overwrite] [--dry-run] [--json]`
/// (Phase 4A / PR 4.2, Ruling A3).
pub fn load_catalog(
    name: &str,
    catalog: &str,
    overwrite: bool,
    dry_run: bool,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let outcome: hekma_engine::CatalogLoadOutcome = if dry_run {
        let engine = open_read_only_engine()?;
        engine
            .blocking()
            .load_pricing_catalog(name, catalog, overwrite, true)
            .map_err(engine_error)?
    } else {
        let val = route(
            "POST",
            &format!("/v0/policies/{}/load-catalog", segment(name)),
            Some(json!({
                "catalog": catalog,
                "overwrite": overwrite,
                "dry_run": false,
            })),
        )
        .map_err(routed_error)?
        .value
        .ok_or_else(|| invalid("empty response from Service Host"))?;
        serde_json::from_value(val)?
    };
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "schema_version": POLICY_DOCUMENT_SCHEMA_VERSION,
                "outcome": outcome,
            }))?
        );
        return Ok(());
    }
    let verb = if outcome.dry_run {
        "would load"
    } else {
        "loaded"
    };
    println!(
        "{verb} pricing catalog `{}` ({}) into Policy `{}`: {} added, {} updated, {} skipped",
        outcome.catalog,
        outcome.catalog_version,
        outcome.policy,
        outcome.added,
        outcome.updated,
        outcome.skipped,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(limits: LimitFlags, clear: Vec<String>, rate_for: Option<String>) -> WriteArgs {
        WriteArgs {
            name: "cap".to_string(),
            selector: Some("team=core".to_string()),
            limits,
            clear,
            rate_for,
            dry_run: true,
            yes: false,
            json: false,
        }
    }

    #[test]
    fn the_policy_card_names_each_set_limit_and_each_model_rate() {
        let look = crate::ui::testing::plain();
        let mut policy = PolicyRecord::default_policy();
        policy.limits.tokens_per_run = Some(2_000_000);
        let text = policy_card(look, &policy).render(look, 132).join("\n");
        assert!(text.starts_with("▸ Policy default"), "{text}");
        assert!(text.contains("SELECTOR        (every Run)"), "{text}");
        assert!(text.contains("TOKENS PER RUN  2000000"), "{text}");
        assert!(text.contains("ON BREACH       warn"), "{text}");
        assert!(!text.contains("RATE"), "{text}");
        let bare = PolicyRecord {
            limits: PolicyLimits::default(),
            ..policy.clone()
        };
        let text = policy_card(look, &bare).render(look, 132).join("\n");
        assert!(text.contains("LIMITS    no limits"), "{text}");
        let mut priced = policy;
        priced.rates.insert(
            "gpt-demo".to_string(),
            serde_json::from_value(json!({
                "input_micros_per_1m": 2_000_000,
                "output_micros_per_1m": 8_000_000
            }))
            .unwrap(),
        );
        let text = policy_card(look, &priced).render(look, 132).join("\n");
        assert!(
            text.contains("RATE gpt-demo   $2.00 in / $8.00 out per 1M tokens (estimated)"),
            "{text}"
        );
    }

    #[test]
    fn a_half_configured_rate_is_refused_before_anything_is_opened() {
        let err = change_from(
            &args(
                LimitFlags {
                    rate_input: Some("1.00".to_string()),
                    ..LimitFlags::default()
                },
                Vec::new(),
                None,
            ),
            true,
        )
        .unwrap_err();
        assert!(err.to_string().contains("both --rate-input"), "{err}");
    }

    #[test]
    fn a_model_without_its_rate_flags_is_refused() {
        let err = change_from(
            &args(LimitFlags::default(), Vec::new(), Some("model".to_string())),
            false,
        )
        .unwrap_err();
        assert!(err.to_string().contains("--rate-for needs"), "{err}");
    }

    #[test]
    fn an_unknown_clear_field_is_refused() {
        let err = change_from(
            &args(
                LimitFlags::default(),
                vec!["tokens-per-rn".to_string()],
                None,
            ),
            false,
        )
        .unwrap_err();
        assert!(err.to_string().contains("--clear"), "{err}");
        // A rate-entry removal is parsed, not cleared.
        let change = change_from(
            &args(
                LimitFlags::default(),
                vec!["rate:gpt-demo".to_string()],
                None,
            ),
            false,
        )
        .unwrap();
        assert_eq!(change.clear, Vec::<String>::new());
        assert!(change.rates.contains_key("gpt-demo"));
    }

    #[test]
    fn the_flags_build_the_engine_request() {
        let change = change_from(
            &args(
                LimitFlags {
                    tokens_per_run: Some(100),
                    dollars_per_run: Some("3.00".to_string()),
                    breach_action: Some("stop".to_string()),
                    rate_input: Some("1.00".to_string()),
                    rate_output: Some("2.00".to_string()),
                    ..LimitFlags::default()
                },
                Vec::new(),
                None,
            ),
            true,
        )
        .unwrap();
        assert_eq!(change.set.tokens_per_run, Some(100));
        assert_eq!(change.set.dollars_per_run_micros, Some(3_000_000));
        assert_eq!(change.set.breach_action, Some(BreachAction::Stop));
        assert_eq!(
            change.set.rate,
            Some(Rate {
                input_micros_per_1m: 1_000_000,
                output_micros_per_1m: 2_000_000,
                cached_micros_per_1m: None,
            })
        );
    }

    #[test]
    fn the_human_line_renders_every_limit_and_the_absence() {
        let limits = PolicyLimits {
            tokens_per_run: Some(100),
            tokens_cumulative: Some(1_000),
            dollars_per_run_micros: Some(3_000_000),
            dollars_cumulative_micros: Some(30_000_000),
            breach_action: Some(BreachAction::Pause),
            rate: Some(Rate::new(1_000_000, 2_000_000)),
            ..PolicyLimits::default()
        };
        let line = limits_summary(&limits);
        for needle in [
            "tokens/run 100",
            "tokens cumulative 1000",
            "est. $3.00/run",
            "est. $30.00 cumulative",
            "on breach pause",
            "rate $1.00/$2.00 per 1M in/out",
        ] {
            assert!(line.contains(needle), "{needle}: {line}");
        }
        assert_eq!(limits_summary(&PolicyLimits::default()), "no limits");
        let record = PolicyRecord {
            name: "cap".to_string(),
            selector: Some("team=core".parse().unwrap()),
            limits,
            rates: Default::default(),
        };
        let line = policy_line(&record);
        assert!(line.starts_with("cap  team=core"), "{line}");
        let bare = PolicyRecord {
            name: "default".to_string(),
            selector: None,
            limits: PolicyLimits::default(),
            rates: Default::default(),
        };
        let line = policy_line(&bare);
        assert!(line.contains("(every Run)"), "{line}");
    }

    #[test]
    fn a_create_without_a_selector_is_refused_before_anything_is_opened() {
        let err = change_from(
            &WriteArgs {
                name: "cap".to_string(),
                selector: None,
                limits: LimitFlags::default(),
                clear: Vec::new(),
                rate_for: None,
                dry_run: true,
                yes: false,
                json: false,
            },
            true,
        )
        .unwrap_err();
        assert!(err.to_string().contains("--selector"), "{err}");
        assert!(
            err.to_string().contains("change the default"),
            "the error points at the default Policy: {err}"
        );
    }

    #[test]
    fn an_empty_clear_entry_is_skipped_not_refused() {
        // A trailing comma (`--clear rate:gpt-demo,`) yields an empty
        // entry that is skipped, not a refusal; `rate:` with an empty
        // model is a refusal (an unknown clear name), never a clear of
        // the whole flat Rate.
        let change = change_from(
            &args(
                LimitFlags::default(),
                vec!["rate:gpt-demo,".to_string(), ",,tokens-per-run".to_string()],
                None,
            ),
            false,
        )
        .unwrap();
        assert_eq!(change.clear, vec!["tokens-per-run".to_string()]);
        assert!(change.rates.contains_key("gpt-demo"));
        let err = change_from(
            &args(LimitFlags::default(), vec!["rate:".to_string()], None),
            false,
        )
        .unwrap_err();
        assert!(err.to_string().contains("--clear"), "{err}");
    }

    #[test]
    fn a_declined_write_has_a_json_document_that_says_so() {
        // Cites int-9er2nz#ac6
        let document = declined_document("change", "cap");
        assert_eq!(document["declined"], true);
        assert_eq!(document["verb"], "change");
        assert_eq!(document["name"], "cap");
        assert!(document["policy"].is_null());
        assert_eq!(document["matched"], 0);
        assert_eq!(document["dry_run"], false);
        assert_eq!(document["schema_version"], POLICY_DOCUMENT_SCHEMA_VERSION);
    }

    #[test]
    fn print_outcome_renders_the_human_and_json_shapes() {
        // The human line names the counts and echoes the notes on stderr;
        // the --json document carries the record, counts, notes and the
        // dry-run flag.
        let outcome = PolicyOutcome {
            record: Some(PolicyRecord {
                name: "cap".to_string(),
                selector: Some("team=core".parse().unwrap()),
                limits: PolicyLimits::default(),
                rates: Default::default(),
            }),
            matched: 3,
            fallbacks: 1,
            notes: vec!["a note".to_string()],
        };
        print_outcome("change", "cap", &outcome, &[], false, false).unwrap();
        print_outcome("delete", "cap", &PolicyOutcome::default(), &[], true, false).unwrap();
        print_outcome("create", "cap", &outcome, &[], true, true).unwrap();
        print_outcome(
            "delete",
            "cap",
            &PolicyOutcome::default(),
            &[],
            false,
            false,
        )
        .unwrap();
    }

    #[test]
    fn an_outcome_is_read_from_a_routed_document_or_its_absence() {
        let document = serde_json::json!({
            "policy": {"name": "cap", "limits": {}, "rates": {}},
            "matched": 3,
            "fallbacks": 1,
            "notes": ["a note"],
        });
        let outcome = outcome_from(Some(document));
        assert_eq!(outcome.matched, 3);
        assert_eq!(outcome.fallbacks, 1);
        assert_eq!(outcome.notes, vec!["a note".to_string()]);
        assert_eq!(outcome.record.as_ref().unwrap().name, "cap");
        // A body-less answer (a delete) or a torn one degrades honestly.
        let empty = outcome_from(None);
        assert_eq!(empty.matched, 0);
        assert!(empty.record.is_none());
    }

    #[test]
    fn a_rate_for_on_create_is_refused_before_anything_is_opened() {
        // The verb surface routes --rate-for to `change default` only; a
        // WriteArgs carrying it into create is refused before any engine
        // or host is opened, pointing at the default Policy's Rate table.
        let err = create(args(
            LimitFlags {
                rate_input: Some("1.00".to_string()),
                rate_output: Some("2.00".to_string()),
                ..LimitFlags::default()
            },
            Vec::new(),
            Some("gpt-demo".to_string()),
        ))
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("--rate-for edits the default Policy's Rate table"),
            "{err}"
        );
        assert!(err.to_string().contains("change default"), "{err}");
    }

    #[test]
    fn the_cached_rate_leg_prices_the_cached_column() {
        let change = change_from(
            &args(
                LimitFlags {
                    rate_input: Some("1.00".to_string()),
                    rate_output: Some("2.00".to_string()),
                    rate_cached: Some("0.25".to_string()),
                    ..LimitFlags::default()
                },
                Vec::new(),
                None,
            ),
            true,
        )
        .unwrap();
        assert_eq!(
            change.set.rate,
            Some(Rate {
                input_micros_per_1m: 1_000_000,
                output_micros_per_1m: 2_000_000,
                cached_micros_per_1m: Some(250_000),
            })
        );
    }

    #[test]
    fn a_cached_rate_on_its_own_is_refused_before_anything_is_opened() {
        // `--rate-cached` has no `requires` of its own in the verb surface:
        // this guard is the only check that a cached price never rides in
        // without the input and output legs it is priced against — a
        // cached-only change is refused, never silently accepted as "no
        // Rate change".
        let err = change_from(
            &args(
                LimitFlags {
                    rate_cached: Some("0.25".to_string()),
                    ..LimitFlags::default()
                },
                Vec::new(),
                None,
            ),
            true,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("both --rate-input"),
            "a cached rate given on its own must be refused with the message naming both legs"
        );
    }

    #[test]
    fn the_dollars_cumulative_flag_parses_into_the_ceiling() {
        let change = change_from(
            &args(
                LimitFlags {
                    dollars_cumulative: Some("40".to_string()),
                    ..LimitFlags::default()
                },
                Vec::new(),
                None,
            ),
            true,
        )
        .unwrap();
        assert_eq!(change.set.dollars_cumulative_micros, Some(40_000_000));
    }

    #[test]
    fn rate_text_renders_cached_leg_when_configured() {
        let without = rate_text(2_000_000, 8_000_000, None);
        assert!(without.contains("in /") && without.contains("out per 1M tokens"));
        assert!(!without.contains("cached"));

        let with = rate_text(2_000_000, 8_000_000, Some(250_000));
        assert!(
            with.contains("in /")
                && with.contains("out /")
                && with.contains("cached per 1M tokens"),
            "{with}"
        );

        let limits = hekma_engine::PolicyLimits {
            rate: Some(Rate {
                input_micros_per_1m: 2_000_000,
                output_micros_per_1m: 8_000_000,
                cached_micros_per_1m: Some(250_000),
            }),
            ..hekma_engine::PolicyLimits::default()
        };
        let summary = limits_summary(&limits);
        assert!(
            summary.contains("in/out/cached"),
            "limits_summary must render cached rate: {summary}"
        );

        let mut rates = std::collections::BTreeMap::new();
        rates.insert(
            "gpt-4o".to_string(),
            Rate {
                input_micros_per_1m: 2_500_000,
                output_micros_per_1m: 10_000_000,
                cached_micros_per_1m: Some(1_250_000),
            },
        );
        let record = PolicyRecord {
            name: "default".to_string(),
            selector: None,
            limits,
            rates,
        };
        let look = ui::Look::stdout();
        let card = policy_card(look, &record);
        let rendered = card.render(look, 120).join("\n");
        assert!(
            rendered.contains("RATE gpt-4o") && rendered.contains("cached per 1M tokens"),
            "{rendered}"
        );

        // Exercise parse_window_and_tier_flags across all 8 window fields & extended rate tiers.
        let full_flags = LimitFlags {
            tokens_hourly: Some(1_000),
            tokens_daily: Some(10_000),
            tokens_monthly: Some(100_000),
            dollars_hourly: Some("1.50".to_string()),
            dollars_daily: Some("15".to_string()),
            dollars_monthly: Some("150.25".to_string()),
            binding_tokens_cumulative: Some(500_000),
            binding_dollars_cumulative: Some("250".to_string()),
            rate_input: Some("3.00".to_string()),
            rate_output: Some("15.00".to_string()),
            rate_cached: Some("0.30".to_string()),
            rate_cache_write: Some("3.75".to_string()),
            rate_reasoning: Some("30.00".to_string()),
            ..LimitFlags::default()
        };
        let parsed = parse_window_and_tier_flags(Some("claude-sonnet-4"), &full_flags).unwrap();
        assert_eq!(parsed.window.hourly_tokens, Some(1_000));
        assert_eq!(parsed.window.daily_tokens, Some(10_000));
        assert_eq!(parsed.window.monthly_tokens, Some(100_000));
        assert_eq!(parsed.window.hourly_dollars_micros, Some(Micros(1_500_000)));
        assert_eq!(parsed.window.daily_dollars_micros, Some(Micros(15_000_000)));
        assert_eq!(
            parsed.window.monthly_dollars_micros,
            Some(Micros(150_250_000))
        );
        assert_eq!(parsed.window.binding_cumulative_tokens, Some(500_000));
        assert_eq!(
            parsed.window.binding_cumulative_dollars_micros,
            Some(Micros(250_000_000))
        );
        let tier = parsed.rate_tier.expect("rate tier parsed");
        assert_eq!(tier.model, "claude-sonnet-4");
        assert_eq!(tier.cache_write, Some(3_750_000));
        assert_eq!(tier.reasoning, Some(30_000_000));

        // Omitting --rate-for when --rate-cache-write or --rate-reasoning is set fails clearly.
        let err = parse_window_and_tier_flags(None, &full_flags)
            .err()
            .expect("must fail without --rate-for");
        assert!(err.to_string().contains("--rate-for"), "{err}");

        // Invalid dollar string in window flags fails validation.
        let bad_flags = LimitFlags {
            dollars_hourly: Some("not-a-number".to_string()),
            ..LimitFlags::default()
        };
        assert!(parse_window_and_tier_flags(None, &bad_flags).is_err());

        // Empty flags yield an unset WindowBudget and no rate_tier.
        let empty_parsed = parse_window_and_tier_flags(None, &LimitFlags::default()).unwrap();
        assert!(!empty_parsed.window.is_set());
        assert!(empty_parsed.rate_tier.is_none());
    }
}
