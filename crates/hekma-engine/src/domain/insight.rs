//! Insight reads for live views (since 0.13.0): what each verb would do on a
//! Run and why it would be refused, a Run's burn rate over a trailing window,
//! when each breach latched, a Run found by the random suffix of its id, the
//! per-call records summed by model, Run, binding or day, a self-reported
//! agent's usage over a period, and why an agent or Run is in its state.
//!
//! Every read here is additive and read-only. The figures are computed in the
//! engine, never in a frontend: verb availability comes from the same
//! planners whose refusals the verbs answer (`verb-unavailable`, `run-ended`,
//! `owns-process`), so the verb × depth matrix is never encoded twice; money is
//! micro-dollars with its estimate label, priced from the Rate stored on each
//! ledger row.
//!
//! This module holds the shapes and the pure arithmetic. The store reads live
//! in `store::insight_sqlite` and `store::calls_summary`; the facade methods on
//! [`crate::Engine`].

use serde::{Deserialize, Serialize};

use super::cost::{EstimateLabel, Micros};
use super::fleet::BudgetView;
use super::{BreachAction, RunError, RunLifecycleVerb, RunStatus};
use super::{BreachDimension, BreachScope};

// ---------------------------------------------------------------------------
// Verbs: availability and dry runs.
// ---------------------------------------------------------------------------

/// The verbs a Run answers on the Control API, by their wire names: the
/// Run-grain lifecycle verbs, the hold family, and `close`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum RunVerbKind {
    /// Pause the agent whose process the Run owns (or hold a wire Run's calls).
    Pause,
    /// Hold the Run's model calls at the metering proxy.
    Hold,
    /// Stop the agent whose process the Run owns (or end a wire Run).
    Stop,
    /// Resume the agent (or release a wire Run's calls).
    Resume,
    /// Drain the agent (or end a wire Run).
    Drain,
    /// Release a hold.
    Release,
    /// Refuse the Run's model calls.
    Reject,
    /// Send the Run's model calls to another route.
    Reroute,
    /// End a Run that owns no process.
    Close,
}

/// Every [`RunVerbKind`], in the order the Control API lists them.
pub const RUN_VERB_KINDS: &[RunVerbKind] = &[
    RunVerbKind::Pause,
    RunVerbKind::Hold,
    RunVerbKind::Stop,
    RunVerbKind::Resume,
    RunVerbKind::Drain,
    RunVerbKind::Release,
    RunVerbKind::Reject,
    RunVerbKind::Reroute,
    RunVerbKind::Close,
];

impl RunVerbKind {
    /// The wire name (`pause`, `hold`, …).
    pub fn as_str(&self) -> &'static str {
        match self {
            RunVerbKind::Pause => "pause",
            RunVerbKind::Hold => "hold",
            RunVerbKind::Stop => "stop",
            RunVerbKind::Resume => "resume",
            RunVerbKind::Drain => "drain",
            RunVerbKind::Release => "release",
            RunVerbKind::Reject => "reject",
            RunVerbKind::Reroute => "reroute",
            RunVerbKind::Close => "close",
        }
    }

    /// Parse a wire name; `None` for anything else.
    pub fn from_wire(raw: &str) -> Option<Self> {
        RUN_VERB_KINDS
            .iter()
            .copied()
            .find(|verb| verb.as_str() == raw)
    }

    /// The Run-grain lifecycle verb this is, when it is one.
    pub fn lifecycle(&self) -> Option<RunLifecycleVerb> {
        match self {
            RunVerbKind::Pause => Some(RunLifecycleVerb::Pause),
            RunVerbKind::Stop => Some(RunLifecycleVerb::Stop),
            RunVerbKind::Resume => Some(RunLifecycleVerb::Resume),
            RunVerbKind::Drain => Some(RunLifecycleVerb::Drain),
            _ => None,
        }
    }
}

/// Whether one verb would act on a Run now, and, when not, the refusal the
/// verb itself would answer (its machine `code` and the `reason` sentence).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct VerbAvailability {
    /// `true` when the verb's planner accepts it. The act can still meet a
    /// refusal the plan cannot see (a capability, a race with another
    /// command).
    pub available: bool,
    /// The refusal's machine code (`verb-unavailable`, `run-ended`,
    /// `owns-process`, …), when unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The refusal's sentence, when unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl VerbAvailability {
    /// The verb would act.
    pub fn available() -> Self {
        Self {
            available: true,
            code: None,
            reason: None,
        }
    }

    /// The verb would be refused with `err`. A store failure is not a
    /// refusal: it is returned as the read's own error by the caller.
    pub fn refused(err: &RunError) -> Self {
        let reason = match err {
            RunError::VerbUnavailable { reason, .. } => reason.clone(),
            other => other.to_string(),
        };
        Self {
            available: false,
            code: Some(err.code().to_string()),
            reason: Some(reason),
        }
    }
}

/// Every verb's availability on one Run, keyed by the verb's wire name.
pub type RunVerbs = std::collections::BTreeMap<String, VerbAvailability>;

/// What a verb is planned to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum VerbTarget {
    /// The agent's process (the Run owns it): every open Run of that agent.
    Process,
    /// The Run's model calls at the metering proxy (and those of every open
    /// Run beneath it).
    Calls,
    /// The Run's own record (`close`).
    Run,
}

/// The plan of one verb on one Run: the dry run's answer. Read-only; an act
/// can still meet a refusal the plan cannot see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct VerbPlan {
    /// The Run the verb is addressed to.
    pub run_id: String,
    /// The verb as asked.
    pub verb: RunVerbKind,
    /// What the act would do, as the verb word the act's answer uses: the
    /// asked verb, or the hold-family verb a wire Run maps it to (`pause`
    /// on a wire Run holds its calls: `hold`).
    pub would: String,
    /// What the verb acts on.
    pub acts_on: VerbTarget,
    /// The agent whose process the verb acts on, when it acts on one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The Run's status now.
    pub from: RunStatus,
    /// The Run's status after the act, as planned.
    pub to: RunStatus,
    /// Sentences that qualify the plan (what still parks the calls after a
    /// release, that calls already sent complete and are billed, …).
    pub reasons: Vec<String>,
    /// Every Run the act reaches: the addressed Run, then every open Run
    /// beneath it (the agent's whole tree for a process verb). The blast
    /// radius a confirm dialog shows.
    pub affected_runs: Vec<String>,
}

/// The Run status a verb leaves, as planned: `pause` and `hold` park the
/// Run (`held`), `resume` and `release` free it (`active`, unless something
/// else still parks it, which the plan's reasons say), `stop`, `drain` and
/// `close` end it, a `reject` or `reroute` leaves the status as it is.
pub fn planned_status(verb: RunVerbKind, from: RunStatus) -> RunStatus {
    match verb {
        RunVerbKind::Pause | RunVerbKind::Hold => RunStatus::Held,
        RunVerbKind::Resume | RunVerbKind::Release => match from {
            RunStatus::Held => RunStatus::Active,
            other => other,
        },
        RunVerbKind::Stop | RunVerbKind::Drain | RunVerbKind::Close => RunStatus::Ended,
        RunVerbKind::Reject | RunVerbKind::Reroute => from,
    }
}

// ---------------------------------------------------------------------------
// Burn rate.
// ---------------------------------------------------------------------------

/// The trailing window a burn rate covers, in seconds.
pub const RATE_WINDOW_SECS: u64 = 60;

/// A Run's token burn rate over the trailing [`RATE_WINDOW_SECS`]: computed
/// from the Usage Ledger's commit times (its own rows and every Run's
/// beneath it), so it is the same for every reader and survives a host
/// restart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RunRate {
    /// The window, in seconds.
    pub window_secs: u64,
    /// How many ledger rows fell inside the window.
    pub samples: u64,
    /// The tokens (input plus output) those rows report.
    pub tokens: u64,
    /// Tokens per second over the window, times 1000 (integer arithmetic:
    /// `1200000` is 1200 tokens a second).
    pub tokens_per_sec_milli: u64,
    /// Always `false` here: the rate is read from the ledger, not from a
    /// buffer that starts with the host.
    pub since_host_start: bool,
    /// When the Run would reach its tightest token limit at this rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projection: Option<RateProjection>,
}

/// When a Run would reach a token limit at its current rate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RateProjection {
    /// The limit: `tokens_per_run` or `tokens_cumulative`.
    pub dimension: String,
    /// The tokens left under it.
    pub remaining_tokens: u64,
    /// Whole seconds until it is reached at this rate; `0` when it already
    /// is.
    pub secs_to_limit: u64,
}

/// The rate over `samples` ledger rows reporting `tokens` in a window of
/// `window_secs`, or `None` below two samples (one row is not a rate).
pub fn rate_of(samples: u64, tokens: u64, window_secs: u64) -> Option<RunRate> {
    if samples < 2 || window_secs == 0 {
        return None;
    }
    Some(RunRate {
        window_secs,
        samples,
        tokens,
        tokens_per_sec_milli: tokens.saturating_mul(1000) / window_secs,
        since_host_start: false,
        projection: None,
    })
}

/// The tightest token limit `budget` sets, projected at `rate`: the limit
/// with the fewest tokens left (`tokens_per_run` wins a tie). `None` when no
/// token limit is set, or when the rate is zero and the limit is not yet
/// reached (never reached at this rate). Dollar limits are not projected.
pub fn project(rate: &RunRate, budget: &BudgetView) -> Option<RateProjection> {
    let candidates = [
        ("tokens_per_run", budget.per_run_remaining),
        ("tokens_cumulative", budget.cumulative_remaining),
    ];
    let (dimension, remaining) = candidates
        .into_iter()
        .filter_map(|(name, remaining)| remaining.map(|left| (name, left)))
        .min_by_key(|(_, left)| *left)?;
    let secs_to_limit = if remaining == 0 {
        0
    } else if rate.tokens_per_sec_milli == 0 {
        return None;
    } else {
        // remaining / (milli / 1000), rounded up.
        let scaled = u128::from(remaining) * 1000;
        let per = u128::from(rate.tokens_per_sec_milli);
        u64::try_from(scaled.div_ceil(per)).unwrap_or(u64::MAX)
    };
    Some(RateProjection {
        dimension: dimension.to_string(),
        remaining_tokens: remaining,
        secs_to_limit,
    })
}

// ---------------------------------------------------------------------------
// Breach times.
// ---------------------------------------------------------------------------

/// One latched breach with the time it latched (the listing's `latched[]`
/// carries no time).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LatchedSince {
    /// The dimension that fired (`tokens` / `dollars`).
    pub dimension: BreachDimension,
    /// The scope that fired (`per-run` / `cumulative`).
    pub scope: BreachScope,
    /// The action latched when it fired.
    pub action: BreachAction,
    /// When it latched (RFC 3339 UTC).
    pub since: String,
}

/// The config key that sets the limit a breach of `(dimension, scope)`
/// crossed, on an agent's config (`budget.tokens.per_run`, …).
pub fn limit_config_key(dimension: BreachDimension, scope: BreachScope) -> &'static str {
    match (dimension, scope) {
        (BreachDimension::Tokens, BreachScope::PerRun) => "budget.tokens.per_run",
        (BreachDimension::Tokens, BreachScope::Cumulative) => "budget.tokens.cumulative",
        (BreachDimension::Dollars, BreachScope::PerRun) => "budget.dollars.per_run",
        (BreachDimension::Dollars, BreachScope::Cumulative) => "budget.dollars.cumulative",
    }
}

/// The `hekma budget set` flag that raises or clears the limit a breach of
/// `(dimension, scope)` crossed.
pub fn limit_budget_flag(dimension: BreachDimension, scope: BreachScope) -> &'static str {
    match (dimension, scope) {
        (BreachDimension::Tokens, BreachScope::PerRun) => "--tokens-per-run",
        (BreachDimension::Tokens, BreachScope::Cumulative) => "--tokens-cumulative",
        (BreachDimension::Dollars, BreachScope::PerRun) => "--dollars-per-run",
        (BreachDimension::Dollars, BreachScope::Cumulative) => "--dollars-cumulative",
    }
}

// ---------------------------------------------------------------------------
// Run ids by suffix.
// ---------------------------------------------------------------------------

/// The shortest Run id suffix a lookup accepts. A ULID's last 16 characters
/// are random (80 bits); with `n` Runs on record, a given `k`-character
/// suffix is shared by another Run with probability about `n / 32^k`. At 6
/// characters (32^6 ≈ 1.07e9) that is under 0.01% for 100,000 Runs; at 4 it
/// would be about 10%. A shared suffix is answered with every match, never a
/// guess.
pub const RUN_SUFFIX_MIN_LEN: usize = 6;

/// The longest suffix a lookup accepts: the whole 26-character ULID.
pub const RUN_SUFFIX_MAX_LEN: usize = 26;

/// The most matches a suffix lookup lists (`truncated` says when there were
/// more).
pub const RUN_SUFFIX_MAX_MATCHES: usize = 20;

/// The answer to a Run id suffix lookup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RunSuffixMatches {
    /// The suffix as matched (upper case).
    pub suffix: String,
    /// The matching Run ids, newest first, at most
    /// [`RUN_SUFFIX_MAX_MATCHES`].
    pub matches: Vec<String>,
    /// Exactly one Run matched.
    pub unique: bool,
    /// More Runs matched than are listed.
    pub truncated: bool,
}

/// Validate a suffix: 6 to 26 Crockford base32 characters, any case (an
/// `I`, `L` or `O` is refused, never mapped). Answers it upper-cased.
pub fn normalize_run_suffix(raw: &str) -> Result<String, RunError> {
    let upper = raw.trim().to_ascii_uppercase();
    let invalid = |reason: String| RunError::Invalid {
        field: "suffix".to_string(),
        reason,
    };
    if upper.len() < RUN_SUFFIX_MIN_LEN || upper.len() > RUN_SUFFIX_MAX_LEN {
        return Err(invalid(format!(
            "a Run id suffix is {RUN_SUFFIX_MIN_LEN} to {RUN_SUFFIX_MAX_LEN} characters (the end \
             of the id after `run_`), not {}",
            upper.len()
        )));
    }
    if let Some(bad) = upper
        .chars()
        .find(|c| !c.is_ascii() || !super::usage::CROCKFORD.contains(&(*c as u8)))
    {
        return Err(invalid(format!(
            "`{bad}` is not a character of a Run id (Crockford base32: 0-9 and A-Z without I, L, \
             O and U)"
        )));
    }
    Ok(upper)
}

// ---------------------------------------------------------------------------
// Calls summary.
// ---------------------------------------------------------------------------

/// How a calls summary groups the per-call records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum CallsSummaryBy {
    /// By the model the call named (`null` key when none).
    Model,
    /// By the Run the call was attributed to.
    Run,
    /// By the endpoint binding (`null` key off a binding).
    Binding,
    /// By the UTC date the call started.
    Day,
}

impl CallsSummaryBy {
    /// The wire name.
    pub fn as_str(&self) -> &'static str {
        match self {
            CallsSummaryBy::Model => "model",
            CallsSummaryBy::Run => "run",
            CallsSummaryBy::Binding => "binding",
            CallsSummaryBy::Day => "day",
        }
    }

    /// Parse a wire name.
    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw {
            "model" => Some(CallsSummaryBy::Model),
            "run" => Some(CallsSummaryBy::Run),
            "binding" => Some(CallsSummaryBy::Binding),
            "day" => Some(CallsSummaryBy::Day),
            _ => None,
        }
    }

    /// The group key of one record.
    pub fn key_of(&self, record: &super::calls::CallRecord) -> Option<String> {
        match self {
            CallsSummaryBy::Model => record.model.clone(),
            CallsSummaryBy::Run => Some(record.run_id.as_str().to_string()),
            CallsSummaryBy::Binding => record.binding.clone(),
            CallsSummaryBy::Day => record.started_at.get(..10).map(str::to_string),
        }
    }
}

/// What a calls summary sums over: the half-open call-start window and the
/// Run and binding filters (each optional).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CallsSummaryQuery {
    /// How to group.
    pub by: CallsSummaryBy,
    /// The window's inclusive lower bound (RFC 3339).
    pub from: Option<String>,
    /// The window's exclusive upper bound (RFC 3339).
    pub to: Option<String>,
    /// Only calls attributed to this Run.
    pub run: Option<String>,
    /// Only calls off this binding.
    pub binding: Option<String>,
}

impl CallsSummaryQuery {
    /// A summary of every call, grouped `by`.
    pub fn new(by: CallsSummaryBy) -> Self {
        Self {
            by,
            from: None,
            to: None,
            run: None,
            binding: None,
        }
    }

    /// Restrict to the half-open window `[from, to)`.
    pub fn window(mut self, from: Option<String>, to: Option<String>) -> Self {
        self.from = from;
        self.to = to;
        self
    }

    /// Restrict to one Run and/or one binding.
    pub fn filtered(mut self, run: Option<String>, binding: Option<String>) -> Self {
        self.run = run;
        self.binding = binding;
        self
    }
}

/// The token sums of a group: known counts only (a call whose count is
/// unknown adds nothing and is counted in `unknown_token_calls`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CallTokens {
    /// Input tokens (including the cached subset).
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// The cached subset of the input tokens.
    pub cached: u64,
}

/// A group's estimated cost: micro-dollars, with the estimate label.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GroupCost {
    /// Micro-dollars, priced from the Rate stored on each call's ledger row.
    pub micros: Micros,
    /// Always `estimated`.
    pub estimate_label: EstimateLabel,
}

/// One group of a calls summary (or its totals, with no key).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CallsGroup {
    /// The group key (`null` for calls with no model or binding; absent on
    /// the totals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// How many calls.
    pub calls: u64,
    /// How many were not a clean pass (the `problems` view's rule).
    pub problems: u64,
    /// The token sums.
    pub tokens: CallTokens,
    /// Calls whose token counts are unknown.
    pub unknown_token_calls: u64,
    /// The estimated cost of the priced calls; `null` when none of the
    /// group's calls was priced.
    pub cost: Option<GroupCost>,
    /// Calls with usage on the ledger but no Rate when they were metered
    /// (they add nothing to `cost`).
    pub unpriced_calls: u64,
}

impl CallsGroup {
    /// Add one record (tokens and problem count; cost is added separately).
    pub(crate) fn add_record(&mut self, record: &super::calls::CallRecord) {
        self.calls += 1;
        if is_problem(record) {
            self.problems += 1;
        }
        match (record.input_tokens, record.output_tokens) {
            (Some(input), Some(output)) => {
                self.tokens.input = self.tokens.input.saturating_add(input);
                self.tokens.output = self.tokens.output.saturating_add(output);
                self.tokens.cached = self
                    .tokens
                    .cached
                    .saturating_add(record.cached_tokens.unwrap_or(0));
            }
            _ => self.unknown_token_calls += 1,
        }
    }

    /// Add one call's priced cost, or count it as unpriced.
    pub(crate) fn add_cost(&mut self, cost: Option<Micros>) {
        match cost {
            Some(micros) => {
                let total = self
                    .cost
                    .as_ref()
                    .map(|cost| cost.micros)
                    .unwrap_or(Micros::ZERO)
                    .saturating_add(micros);
                self.cost = Some(GroupCost {
                    micros: total,
                    estimate_label: EstimateLabel::Estimated,
                });
            }
            None => self.unpriced_calls += 1,
        }
    }
}

/// Whether a record is a problem: not a clean pass. Mirrors the `problems`
/// view's index predicate (`disposition <> 'pass' OR outcome <> 'completed'
/// OR status_class NOT IN ('2xx','3xx')`).
pub(crate) fn is_problem(record: &super::calls::CallRecord) -> bool {
    record.disposition.as_str() != "pass"
        || record.outcome.as_str() != "completed"
        || !matches!(record.status_class.as_str(), "2xx" | "3xx")
}

/// The most records one summary examines; past it the summary stops and says
/// so (`scan_limited`).
pub const CALLS_SUMMARY_SCAN_BUDGET: usize = 1_000_000;

/// A calls summary: the groups (largest call count first, then key), the
/// totals, and what the read could not cover.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CallsSummary {
    /// How the groups are keyed.
    pub by: CallsSummaryBy,
    /// The window's lower bound, as given.
    pub from: Option<String>,
    /// The window's upper bound, as given.
    pub to: Option<String>,
    /// The groups.
    pub groups: Vec<CallsGroup>,
    /// Every group summed.
    pub totals: CallsGroup,
    /// The read stopped at [`CALLS_SUMMARY_SCAN_BUDGET`] records: the sums
    /// cover the newest ones only.
    pub scan_limited: bool,
    /// Calls files that could not be read, named (their calls are missing
    /// from the sums).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped_files: Vec<String>,
}

// ---------------------------------------------------------------------------
// Usage by period.
// ---------------------------------------------------------------------------

/// An agent's usage over a period, summed from the Usage Ledger rows
/// committed inside it: what a self-reported agent spent since a time (its
/// Fleet usage is cumulative and per Run only).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct UsagePeriod {
    /// The agent.
    pub instance: String,
    /// The period's inclusive lower bound (RFC 3339, as given).
    pub from: String,
    /// The period's exclusive upper bound, when one was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// How many ledger rows fell inside it.
    pub events: u64,
    /// Input tokens (including the cached subset).
    pub input_tokens: u64,
    /// Output tokens.
    pub output_tokens: u64,
    /// The cached subset; `null` when any row's cached count is unknown.
    pub cached_tokens: Option<u64>,
    /// The estimated cost of the priced rows; `null` when none was priced.
    pub cost_micros: Option<Micros>,
    /// `estimated` when `cost_micros` is present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate_label: Option<EstimateLabel>,
    /// Rows committed with no Rate (they add nothing to the cost).
    pub unpriced_events: u64,
}

/// Parse an RFC 3339 bound into whole Unix seconds, or the typed refusal
/// naming `field`.
pub(crate) fn parse_bound(field: &str, raw: &str) -> Result<u64, RunError> {
    crate::time::parse_rfc3339(raw)
        .map(|(secs, _)| secs)
        .ok_or_else(|| RunError::Invalid {
            field: field.to_string(),
            reason: format!("`{raw}` is not an RFC 3339 time (e.g. 2026-12-12T09:00:00Z)"),
        })
}

// ---------------------------------------------------------------------------
// Explain.
// ---------------------------------------------------------------------------

/// What an explanation is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum ExplainSubject {
    /// An Agent Instance, by name.
    Agent,
    /// A Run, by id.
    Run,
}

/// One reason an agent or Run is in its state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Cause {
    /// What kind of cause: `breach`, `failed`, `paused`, `held`, `hold`,
    /// `held-by-parent`, `reject`, `reroute`, `ended`, `anomaly`.
    pub kind: String,
    /// One sentence.
    pub detail: String,
    /// For a breach: the agent config key that sets the crossed limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_key: Option<String>,
    /// For a breach: where the crossed limit came from (`run`, `instance`,
    /// `policy:<name>`, `default`, `caller`), when the Run has a stored
    /// resolution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// When it started (RFC 3339), when the engine records it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
}

/// One thing the Operator can do about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Remedy {
    /// The verb or action (`resume`, `release`, `raise`, `start`, …).
    pub action: String,
    /// The command that does it.
    pub command: String,
    /// Whether it would act now (verbs: their planner's answer).
    pub available: bool,
    /// Why not, when unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Why an agent or Run is in its state, and what undoes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Explanation {
    /// The target as asked.
    pub target: String,
    /// What the target is.
    pub subject: ExplainSubject,
    /// The Run the explanation reads (the agent's open Run, for an agent),
    /// when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    /// The state word: the agent's Lifecycle State, or the Run's status.
    pub state: String,
    /// When the state began, as far as the engine records it: a Run's end
    /// time, else the time its row last changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Why, most specific first. Empty when nothing needs explaining.
    pub causes: Vec<Cause>,
    /// What undoes it, the available ones first.
    pub remedies: Vec<Remedy>,
}

/// The wire form of a limit source (`run`, `instance`, `policy:<name>`,
/// `default`, `caller`, `unset`).
pub(crate) fn source_name(source: &super::runs::policy::LimitSource) -> String {
    use super::runs::policy::LimitSource;
    match source {
        LimitSource::Run => "run".to_string(),
        LimitSource::Instance => "instance".to_string(),
        LimitSource::Policy(name) => format!("policy:{name}"),
        LimitSource::Default => "default".to_string(),
        LimitSource::Caller => "caller".to_string(),
        LimitSource::Unset => "unset".to_string(),
    }
}

/// The limit source of a breach's `(dimension, scope)`.
pub(crate) fn source_of(
    sources: &super::runs::policy::LimitSources,
    dimension: BreachDimension,
    scope: BreachScope,
) -> &super::runs::policy::LimitSource {
    match (dimension, scope) {
        (BreachDimension::Tokens, BreachScope::PerRun) => &sources.tokens_per_run,
        (BreachDimension::Tokens, BreachScope::Cumulative) => &sources.tokens_cumulative,
        (BreachDimension::Dollars, BreachScope::PerRun) => &sources.dollars_per_run,
        (BreachDimension::Dollars, BreachScope::Cumulative) => &sources.dollars_cumulative,
    }
}

/// The command that raises a crossed limit, by where it came from: the
/// Policy that set it, else `hekma budget set` on the Run (a Run-level or
/// Caller limit) or on the agent.
pub(crate) fn raise_command(
    source: Option<&super::runs::policy::LimitSource>,
    dimension: BreachDimension,
    scope: BreachScope,
    run_id: &str,
    agent: Option<&str>,
) -> String {
    use super::runs::policy::LimitSource;
    let flag = limit_budget_flag(dimension, scope);
    match source {
        Some(LimitSource::Policy(name)) => format!("hekma policy change {name} {flag} <amount>"),
        Some(LimitSource::Default) => format!(
            "hekma policy change {} {flag} <amount>",
            super::runs::policy::DEFAULT_POLICY_NAME
        ),
        Some(LimitSource::Run | LimitSource::Caller) => {
            format!("hekma budget set {run_id} {flag} <amount>")
        }
        _ => match agent {
            Some(agent) => format!("hekma budget set {agent} {flag} <amount>"),
            None => format!("hekma budget set {run_id} {flag} <amount>"),
        },
    }
}

#[cfg(test)]
#[path = "insight_tests.rs"]
mod tests;
