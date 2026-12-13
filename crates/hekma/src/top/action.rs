//! `hekma top`'s actions (C6): the verbs, their keys, the rule that says
//! which ones ask first (D4), the host's plans they show, and the words a
//! dialog, an in-flight line and an undo line use. Pure: nothing here talks
//! to a host; [`super::worker`] does, on a thread per action.
//!
//! **The rule (D4).** Anything that ends, parks or breaches a Run asks
//! first, with the host's dry-run plan, its blast radius and the matching
//! CLI command: pause, hold, drain, stop, reject, close, reroute, any budget
//! change, and every verb over more than one Run. Only `resume`, `release`
//! and a label edit act at once, and only when the host's plan reaches
//! exactly one Run; each leaves an undo line. A dialog defaults to no: only
//! `y` confirms, `enter` never does.
//!
//! **Keys (Appendix C #18).** Every action key is a lower-case letter whose
//! capital does nothing, and no key that only moves or views has an action
//! for its other case: caps lock can never turn a harmless key into an
//! action, or one action into another.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use hekma_engine::{
    BreachAction, RunLimitChange, RunLimitField, RunLimitsOutcome, RunStatus, RunVerbKind,
    VerbPlan, VerbTarget,
};

use crate::cli::fanout::PlanRow;

/// How long a minted set token lives on the host (10 minutes).
pub(crate) const SET_TOKEN_TTL: Duration = Duration::from_secs(600);

/// A set token this close to its expiry is minted again before it is
/// used, rather than sent and refused.
pub(crate) const SET_TOKEN_MARGIN: Duration = Duration::from_secs(30);

/// The stop windows `-` and `+` step through, in seconds.
pub(crate) const STOP_WINDOWS: [u64; 7] = [5, 10, 30, 60, 120, 300, 600];

/// The default graceful stop window, as the CLI's (`--timeout 30`).
pub(crate) const DEFAULT_STOP_WINDOW: u64 = 30;

/// A verb `top` can take on a Run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Verb {
    /// `p`: pause the agent (or hold a wire Run's calls). Asks.
    Pause,
    /// `r`: resume. Acts at once on one Run.
    Resume,
    /// `h`: hold the Run's calls at the metering proxy. Asks.
    Hold,
    /// `u`: release a hold. Acts at once on one Run.
    Release,
    /// `d`: drain the agent. Asks.
    Drain,
    /// `t`: stop (terminate) the agent, or end a wire Run. Asks.
    Stop,
    /// `w`: reject the Run's calls (wall them off). Asks.
    Reject,
    /// `c`: close a Run that owns no process. Asks.
    Close,
    /// `v`: reroute the Run's calls via another route. Asks.
    Reroute,
    /// `b`: the budget editor, on this Run only. Asks.
    Budget,
    /// `e`: edit the Run's bound labels. Acts at once.
    Labels,
}

impl Verb {
    /// Every verb, in the help's order.
    pub(crate) const ALL: [Verb; 11] = [
        Verb::Pause,
        Verb::Resume,
        Verb::Hold,
        Verb::Release,
        Verb::Drain,
        Verb::Stop,
        Verb::Reject,
        Verb::Close,
        Verb::Reroute,
        Verb::Budget,
        Verb::Labels,
    ];

    /// The verb's key.
    pub(crate) fn key(self) -> char {
        match self {
            Verb::Pause => 'p',
            Verb::Resume => 'r',
            Verb::Hold => 'h',
            Verb::Release => 'u',
            Verb::Drain => 'd',
            Verb::Stop => 't',
            Verb::Reject => 'w',
            Verb::Close => 'c',
            Verb::Reroute => 'v',
            Verb::Budget => 'b',
            Verb::Labels => 'e',
        }
    }

    /// The verb a key names, if any (lower case only: a capital is never an
    /// action).
    pub(crate) fn of_key(key: char) -> Option<Verb> {
        Verb::ALL.into_iter().find(|verb| verb.key() == key)
    }

    /// The verb's word (`pause`, `budget`, …).
    pub(crate) fn word(self) -> &'static str {
        match self {
            Verb::Pause => "pause",
            Verb::Resume => "resume",
            Verb::Hold => "hold",
            Verb::Release => "release",
            Verb::Drain => "drain",
            Verb::Stop => "stop",
            Verb::Reject => "reject",
            Verb::Close => "close",
            Verb::Reroute => "reroute",
            Verb::Budget => "budget",
            Verb::Labels => "labels",
        }
    }

    /// The Control API verb, for the verbs a Run answers with a plan.
    pub(crate) fn kind(self) -> Option<RunVerbKind> {
        Some(match self {
            Verb::Pause => RunVerbKind::Pause,
            Verb::Resume => RunVerbKind::Resume,
            Verb::Hold => RunVerbKind::Hold,
            Verb::Release => RunVerbKind::Release,
            Verb::Drain => RunVerbKind::Drain,
            Verb::Stop => RunVerbKind::Stop,
            Verb::Reject => RunVerbKind::Reject,
            Verb::Close => RunVerbKind::Close,
            Verb::Reroute => RunVerbKind::Reroute,
            Verb::Budget | Verb::Labels => return None,
        })
    }

    /// `stopping`, for the in-flight line.
    pub(crate) fn gerund(self) -> &'static str {
        match self {
            Verb::Pause => "pausing",
            Verb::Resume => "resuming",
            Verb::Hold => "holding",
            Verb::Release => "releasing",
            Verb::Drain => "draining",
            Verb::Stop => "stopping",
            Verb::Reject => "rejecting",
            Verb::Close => "closing",
            Verb::Reroute => "rerouting",
            Verb::Budget => "setting the budget of",
            Verb::Labels => "labelling",
        }
    }

    /// `stopped`, for the result line.
    pub(crate) fn past(self) -> &'static str {
        match self {
            Verb::Pause => "paused",
            Verb::Resume => "resumed",
            Verb::Hold => "held",
            Verb::Release => "released",
            Verb::Drain => "drained",
            Verb::Stop => "stopped",
            Verb::Reject => "rejected",
            Verb::Close => "closed",
            Verb::Reroute => "rerouted",
            Verb::Budget => "budget set",
            Verb::Labels => "labels set",
        }
    }

    /// The dialog's yes and no (`[y] stop it`, `[n] keep it running`).
    pub(crate) fn answers(self) -> (&'static str, &'static str) {
        match self {
            Verb::Pause => ("pause it", "keep it running"),
            Verb::Resume => ("resume them", "leave them paused"),
            Verb::Hold => ("hold its calls", "keep them flowing"),
            Verb::Release => ("release them", "keep them held"),
            Verb::Drain => ("drain it", "keep it running"),
            Verb::Stop => ("stop it", "keep it running"),
            Verb::Reject => ("reject its calls", "keep serving them"),
            Verb::Close => ("close it", "keep it open"),
            Verb::Reroute => ("reroute it", "keep its route"),
            Verb::Budget => ("set it", "cancel"),
            Verb::Labels => ("set them", "cancel"),
        }
    }

    /// Whether the verb may act at once (no dialog) when the host's plan
    /// reaches exactly one Run: `resume`, `release` and a label edit.
    pub(crate) fn may_act_at_once(self) -> bool {
        matches!(self, Verb::Resume | Verb::Release | Verb::Labels)
    }

    /// The undo line's hint after the verb acted at once: what puts it back
    /// (`p pauses it again`).
    pub(crate) fn undo_hint(self) -> Option<&'static str> {
        match self {
            Verb::Resume => Some("p pauses it again (asks first)"),
            Verb::Release => Some("h holds its calls again (asks first)"),
            _ => None,
        }
    }

    /// Whether the verb takes the Runs of a set (marks or a Selector), or
    /// only the selected Run (the budget editor and the label editor: set on
    /// this Run only).
    pub(crate) fn takes_a_set(self) -> bool {
        !matches!(self, Verb::Budget | Verb::Labels)
    }

    /// The set-form route of the verb (`POST /v0/runs/stop`).
    pub(crate) fn set_path(self) -> Option<&'static str> {
        Some(match self {
            Verb::Pause => "/v0/runs/pause",
            Verb::Resume => "/v0/runs/resume",
            Verb::Hold => "/v0/runs/hold",
            Verb::Release => "/v0/runs/release",
            Verb::Drain => "/v0/runs/drain",
            Verb::Stop => "/v0/runs/stop",
            Verb::Reject => "/v0/runs/reject",
            Verb::Close => "/v0/runs/close",
            Verb::Reroute => "/v0/runs/reroute",
            Verb::Budget | Verb::Labels => return None,
        })
    }

    /// The CLI verb with its command (`hekma agent stop`, `hekma hold`).
    fn cli(self) -> &'static str {
        match self {
            Verb::Pause => "hekma agent pause",
            Verb::Resume => "hekma agent resume",
            Verb::Drain => "hekma agent drain",
            Verb::Stop => "hekma agent stop",
            Verb::Hold => "hekma hold",
            Verb::Release => "hekma release",
            Verb::Reject => "hekma reject",
            Verb::Reroute => "hekma reroute",
            Verb::Close => "hekma run close",
            Verb::Budget => "hekma budget set",
            Verb::Labels => "hekma label set",
        }
    }
}

/// One Run an action is bound to, as it was when the key was pressed: its
/// id (what the action addresses, whatever the board does next), and its
/// board name and agent for the words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunRef {
    /// The Run's id.
    pub(crate) run_id: String,
    /// Its name on the board.
    pub(crate) name: String,
    /// The agent whose process it owns, when it owns one.
    pub(crate) agent: Option<String>,
}

impl RunRef {
    /// How the CLI names the Run: its agent when it owns the agent's
    /// process (the agent's own route), else its id.
    pub(crate) fn cli_target(&self) -> &str {
        self.agent.as_deref().unwrap_or(&self.run_id)
    }
}

/// What an action acts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// These Runs: the selected one, or the marked ones.
    Runs(Vec<RunRef>),
    /// Every Run the Selector matches, as the host's minted set.
    Selector(String),
}

impl Target {
    /// The target's words (`pay-triage`, `3 marked Runs`, `env=prod`).
    pub(crate) fn words(&self) -> String {
        match self {
            Target::Runs(runs) if runs.len() == 1 => runs[0].name.clone(),
            Target::Runs(runs) => format!("{} marked Runs", runs.len()),
            Target::Selector(selector) => format!("every Run matching {selector}"),
        }
    }
}

/// What a verb carries beside its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Payload {
    /// Nothing.
    Plain,
    /// `stop`'s graceful window, in seconds.
    Stop { window_secs: u64 },
    /// `reroute`'s route (`binding/route`), or `None` to send the calls back.
    Reroute { route: Option<String> },
    /// The budget change, set on this Run only.
    Budget { change: RunLimitChange },
    /// The label edit: keys to bind, keys to unbind.
    Labels {
        set: BTreeMap<String, String>,
        remove: Vec<String>,
    },
}

/// One action, from the key to its result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Action {
    /// Its number in this session (results find their dialog by it).
    pub(crate) id: u64,
    /// The verb.
    pub(crate) verb: Verb,
    /// What it acts on, bound when the key was pressed.
    pub(crate) target: Target,
    /// What it carries.
    pub(crate) payload: Payload,
}

impl Action {
    /// The CLI command that does the same (`hekma agent stop pay-triage
    /// --timeout 30`).
    pub(crate) fn same_as(&self) -> String {
        if let Payload::Labels { set, remove } = &self.payload {
            let target = match &self.target {
                Target::Runs(runs) if !runs.is_empty() => runs[0].run_id.as_str(),
                _ => "<run>",
            };
            let mut commands = Vec::new();
            if !set.is_empty() {
                let pairs: Vec<String> = set.iter().map(|(k, v)| format!("{k}={v}")).collect();
                commands.push(format!("hekma label set {target} {}", pairs.join(" ")));
            }
            if !remove.is_empty() {
                commands.push(format!("hekma label remove {target} {}", remove.join(" ")));
            }
            return commands.join("; ");
        }
        let flags = match &self.payload {
            Payload::Stop { window_secs } => format!(" --timeout {window_secs}"),
            Payload::Reroute { route: Some(route) } => format!(" --via {route}"),
            Payload::Reroute { route: None } => " --off".to_string(),
            Payload::Budget { change } => budget_flags(change),
            Payload::Plain | Payload::Labels { .. } => String::new(),
        };
        let command = self.verb.cli();
        match &self.target {
            Target::Selector(selector) => format!("{command} --selector {selector}{flags}"),
            Target::Runs(runs) if runs.len() == 1 => {
                let target = match self.verb {
                    // The agent verbs name the agent whose process the Run
                    // owns; everything else names the Run by its id.
                    Verb::Pause | Verb::Resume | Verb::Drain | Verb::Stop => runs[0].cli_target(),
                    _ => runs[0].run_id.as_str(),
                };
                format!("{command} {target}{flags}")
            }
            Target::Runs(runs) => format!(
                "{command} <run>{flags}, once for each of the {} Runs",
                runs.len()
            ),
        }
    }
}

/// The CLI flags of a budget change (`--tokens-per-run 150000000`).
pub(crate) fn budget_flags(change: &RunLimitChange) -> String {
    let mut flags = String::new();
    if let Some(tokens) = change.set.token_per_run {
        flags.push_str(&format!(" --tokens-per-run {tokens}"));
    }
    if let Some(tokens) = change.set.token_cumulative {
        flags.push_str(&format!(" --tokens-cumulative {tokens}"));
    }
    if let Some(micros) = change.set.dollar_per_run_micros {
        flags.push_str(&format!(
            " --dollars-per-run {}",
            crate::cli::budget::micros_text(micros)
        ));
    }
    if let Some(micros) = change.set.dollar_cumulative_micros {
        flags.push_str(&format!(
            " --dollars-cumulative {}",
            crate::cli::budget::micros_text(micros)
        ));
    }
    if let Some(action) = change.set.breach_action {
        flags.push_str(&format!(" --breach-action {}", action.as_str()));
    }
    if !change.clear.is_empty() {
        let clear: Vec<&str> = change.clear.iter().map(RunLimitField::as_str).collect();
        flags.push_str(&format!(" --clear {}", clear.join(",")));
    }
    flags
}

/// A refusal the host (or the plan) answered: its machine code and its
/// sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refused {
    /// `verb-unavailable`, `run-ended`, `too-many-runs`, …
    pub(crate) code: String,
    /// The host's sentence.
    pub(crate) message: String,
}

impl Refused {
    /// A refusal with `code` and `message`.
    pub(crate) fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// One Run's plan from the host's dry run, or the refusal the act would
/// meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunPlan {
    /// The Run, as bound.
    pub(crate) run: RunRef,
    /// The plan, or the refusal.
    pub(crate) plan: Result<VerbPlan, Refused>,
}

/// The host's plan for an action, shown before it acts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Each Run's own dry run (the selected Run, or the marked ones).
    Runs(Vec<RunPlan>),
    /// A Selector's minted set: the token, the exact Runs, when it was
    /// minted.
    Set {
        /// The single-use set token.
        token: String,
        /// The plan table.
        rows: Vec<PlanRow>,
        /// When the host minted it (it expires after [`SET_TOKEN_TTL`]).
        minted: Instant,
    },
    /// A budget change's dry run on this Run.
    Budget {
        /// The Run.
        run: RunRef,
        /// The planned outcome (what fires at once), or the refusal.
        outcome: Box<Result<RunLimitsOutcome, Refused>>,
    },
}

impl Plan {
    /// Every Run the action reaches, without repeats: the blast radius.
    pub(crate) fn reach(&self) -> usize {
        match self {
            Plan::Runs(plans) => {
                let mut all: Vec<&str> = plans
                    .iter()
                    .flat_map(|run| match &run.plan {
                        Ok(plan) => plan.affected_runs.iter().map(String::as_str).collect(),
                        Err(_) => Vec::new(),
                    })
                    .collect();
                all.sort_unstable();
                all.dedup();
                all.len()
            }
            Plan::Set { rows, .. } => rows.len(),
            Plan::Budget { outcome, .. } => usize::from(outcome.is_ok()),
        }
    }

    /// Whether nothing in the plan would act (every Run refused, or an
    /// empty set).
    pub(crate) fn nothing_acts(&self) -> bool {
        match self {
            Plan::Runs(plans) => plans.iter().all(|run| run.plan.is_err()),
            Plan::Set { rows, .. } => rows.is_empty(),
            Plan::Budget { outcome, .. } => outcome.is_err(),
        }
    }

    /// Whether the plan may act at once for `verb` (no dialog): a verb that
    /// may, on one Run, reaching exactly that Run.
    pub(crate) fn acts_at_once(&self, verb: Verb) -> bool {
        verb.may_act_at_once()
            && matches!(self, Plan::Runs(plans) if plans.len() == 1)
            && !self.nothing_acts()
            && self.reach() == 1
    }

    /// Whether a set token is too old to send (re-mint first).
    pub(crate) fn token_expired(&self, now: Instant) -> bool {
        match self {
            Plan::Set { minted, .. } => {
                now.saturating_duration_since(*minted) + SET_TOKEN_MARGIN >= SET_TOKEN_TTL
            }
            _ => false,
        }
    }

    /// Whether a fresh plan says the same as the one shown (the re-check on
    /// `y`): the same Runs, each with the same move, the same reach and the
    /// same refusals; for a budget change, the same breaches. A set's token
    /// and mint time do not count; its Runs do.
    pub(crate) fn same_as(&self, fresh: &Plan) -> bool {
        match (self, fresh) {
            (Plan::Runs(shown), Plan::Runs(now)) => {
                shown.len() == now.len()
                    && shown.iter().zip(now).all(|(a, b)| {
                        a.run.run_id == b.run.run_id
                            && match (&a.plan, &b.plan) {
                                (Ok(a), Ok(b)) => {
                                    a.would == b.would
                                        && a.from == b.from
                                        && a.to == b.to
                                        && a.affected_runs == b.affected_runs
                                        && a.acts_on == b.acts_on
                                }
                                (Err(a), Err(b)) => a.code == b.code,
                                _ => false,
                            }
                    })
            }
            (Plan::Set { rows: a, .. }, Plan::Set { rows: b, .. }) => a == b,
            (Plan::Budget { outcome: a, .. }, Plan::Budget { outcome: b, .. }) => {
                match (&**a, &**b) {
                    (Ok(a), Ok(b)) => a.fired == b.fired && a.direction == b.direction,
                    (Err(a), Err(b)) => a.code == b.code,
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

/// What a planned verb does to whom, as one line of the blast radius
/// (`pauses agent pay-triage: 3 Runs`).
pub(crate) fn blast_line(verb: Verb, plan: &VerbPlan) -> String {
    let n = plan.affected_runs.len();
    let runs = format!("{n} Run{}", if n == 1 { "" } else { "s" });
    let does = third_person(&plan.would);
    match (plan.acts_on, &plan.agent) {
        (VerbTarget::Process, Some(agent)) => format!("{does} agent {agent}: {runs}"),
        (VerbTarget::Calls, _) if n > 1 => {
            format!("{does} the calls of {runs} (this one and every open Run beneath it)")
        }
        (VerbTarget::Calls, _) => format!("{does} this Run's calls: {runs}"),
        (VerbTarget::Run, _) => format!("{does} this Run: {runs}"),
        (VerbTarget::Process, None) => format!("{does} {runs}"),
        // A target this build does not know (the enum is non-exhaustive).
        _ => format!("{} reaches {runs}", verb.word()),
    }
}

/// `stop` as a third-person verb (`stops`, `holds`, `reroutes`).
fn third_person(would: &str) -> String {
    match would {
        "" => "acts on".to_string(),
        word if word.ends_with('s') || word.ends_with('h') => format!("{word}es"),
        word => format!("{word}s"),
    }
}

/// The move a plan makes on the Run's status, as words (`active → held`),
/// or `None` when it leaves the status as it is.
pub(crate) fn status_move(from: RunStatus, to: RunStatus) -> Option<(String, String)> {
    (from != to).then(|| (from.as_str().to_string(), to.as_str().to_string()))
}

/// The next stop window `-` or `+` picks.
pub(crate) fn step_window(current: u64, up: bool) -> u64 {
    if up {
        STOP_WINDOWS
            .into_iter()
            .find(|&w| w > current)
            .unwrap_or(*STOP_WINDOWS.last().unwrap_or(&current))
    } else {
        STOP_WINDOWS
            .into_iter()
            .rev()
            .find(|&w| w < current)
            .unwrap_or(STOP_WINDOWS[0])
    }
}

/// One Run's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunResult {
    /// The Run.
    pub(crate) run_id: String,
    /// Done (the host's outcome word), or refused.
    pub(crate) result: Result<String, Refused>,
}

/// The labels a Run had before an edit, for its undo line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LabelUndo {
    /// Bound labels the edit replaced or removed: key and old value.
    pub(crate) restore: BTreeMap<String, String>,
    /// Keys the edit added that were not bound before.
    pub(crate) drop: Vec<String>,
}

impl LabelUndo {
    /// What undoes an edit, given the bound labels before it (`prior`).
    pub(crate) fn of(
        prior: &BTreeMap<String, String>,
        set: &BTreeMap<String, String>,
        remove: &[String],
    ) -> Self {
        let mut undo = LabelUndo::default();
        for (key, value) in set {
            match prior.get(key) {
                Some(old) if old != value => {
                    undo.restore.insert(key.clone(), old.clone());
                }
                Some(_) => {}
                None => undo.drop.push(key.clone()),
            }
        }
        for key in remove {
            if let Some(old) = prior.get(key) {
                undo.restore.insert(key.clone(), old.clone());
            }
        }
        undo
    }

    /// The edit that undoes it, as typed into `e` (`env=staging -team`), or
    /// `None` when the edit changed nothing.
    pub(crate) fn typed(&self) -> Option<String> {
        let mut parts: Vec<String> = self
            .restore
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        parts.extend(self.drop.iter().map(|key| format!("-{key}")));
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// Parse a label edit typed into `e`: `key=value` binds, `-key` unbinds,
/// separated by spaces or commas.
pub(crate) fn parse_labels(text: &str) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let mut set = BTreeMap::new();
    let mut remove = Vec::new();
    for word in text
        .split([' ', ','])
        .map(str::trim)
        .filter(|word| !word.is_empty())
    {
        if let Some(key) = word.strip_prefix('-') {
            if key.is_empty() || key.contains('=') {
                return Err(format!("`{word}`: -key unbinds a key, with no value"));
            }
            hekma_engine::validate_label_key(key).map_err(|err| format!("`{key}`: {err}"))?;
            remove.push(key.to_string());
        } else if let Some((key, value)) = word.split_once('=') {
            hekma_engine::validate_label_key(key).map_err(|err| format!("`{key}`: {err}"))?;
            hekma_engine::validate_label_value(value).map_err(|err| format!("`{word}`: {err}"))?;
            set.insert(key.to_string(), value.to_string());
        } else {
            return Err(format!(
                "`{word}`: type key=value to bind a label, or -key to unbind one"
            ));
        }
    }
    if set.is_empty() && remove.is_empty() {
        return Err("type key=value to bind a label, or -key to unbind one".to_string());
    }
    Ok((set, remove))
}

/// The budget editor's fields, in order.
pub(crate) const BUDGET_FIELDS: [(RunLimitField, &str); 4] = [
    (RunLimitField::TokensPerRun, "tokens per run"),
    (RunLimitField::TokensCumulative, "tokens cumulative"),
    (RunLimitField::DollarsPerRun, "dollars per run"),
    (RunLimitField::DollarsCumulative, "dollars cumulative"),
];

/// The breach actions the editor's last field cycles through (`None`:
/// leave it as it is).
pub(crate) const BREACH_CHOICES: [Option<BreachAction>; 5] = [
    None,
    Some(BreachAction::Warn),
    Some(BreachAction::Pause),
    Some(BreachAction::Stop),
    Some(BreachAction::Block),
];

/// Read the budget editor's fields into a change. Tokens are whole numbers
/// only; dollars go through the engine's own parser
/// ([`hekma_engine::parse_dollars_to_micros`]), so no money is read here.
/// A blank field leaves its limit as it is; `-` clears this Run's own.
pub(crate) fn parse_budget(
    fields: &[String; 4],
    action: Option<BreachAction>,
) -> Result<RunLimitChange, String> {
    let mut change = RunLimitChange::default();
    for ((field, label), raw) in BUDGET_FIELDS.iter().zip(fields) {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if raw == "-" {
            change.clear.push(*field);
            continue;
        }
        match field {
            RunLimitField::TokensPerRun | RunLimitField::TokensCumulative => {
                if !raw.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(format!(
                        "{label}: `{raw}` is not a whole number of tokens (type 150000000, not 150M)"
                    ));
                }
                let tokens: u64 = raw
                    .parse()
                    .map_err(|_| format!("{label}: `{raw}` is too large"))?;
                if *field == RunLimitField::TokensPerRun {
                    change.set.token_per_run = Some(tokens);
                } else {
                    change.set.token_cumulative = Some(tokens);
                }
            }
            _ => {
                let micros = hekma_engine::parse_dollars_to_micros(raw)
                    .map_err(|reason| format!("{label}: {reason}"))?;
                if *field == RunLimitField::DollarsPerRun {
                    change.set.dollar_per_run_micros = Some(micros);
                } else {
                    change.set.dollar_cumulative_micros = Some(micros);
                }
            }
        }
    }
    change.set.breach_action = action;
    if change.set == hekma_engine::RunLimits::default() && change.clear.is_empty() {
        return Err("nothing to change: type a new limit, or - to clear one".to_string());
    }
    change.validate().map_err(|err| err.to_string())?;
    Ok(change)
}

/// What the screen asks an action thread to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ActionRequest {
    /// Ask the host for the action's plan, starting a local host first when
    /// `start_host` (the screen asked and was answered yes). A plan that
    /// may act at once ([`Plan::acts_at_once`]) acts without coming back.
    Plan { action: Action, start_host: bool },
    /// The dialog was answered `y`: re-check the plan shown and act on it,
    /// or come back with a fresh plan when the Runs changed or the set token
    /// expired.
    Act { action: Action, shown: Plan },
    /// Look up the Runs whose id ends in `suffix` (the find box).
    Resolve { suffix: String },
}

/// What an action thread found or did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ActionFeed {
    /// The host's plan, for the dialog.
    Planned { id: u64, plan: Plan },
    /// The plan changed between the dialog and its `y` (or its set token
    /// expired): the fresh plan, and why; nothing was done.
    Replanned { id: u64, plan: Plan, why: String },
    /// The action could not be planned or done at all: why. Nothing was
    /// done unless the message says so.
    Failed { id: u64, refused: Refused },
    /// The action ran: each Run's result, the host's notes, and (for a label
    /// edit) the edit that undoes it.
    Done {
        id: u64,
        results: Vec<RunResult>,
        notes: Vec<String>,
        undo: Option<String>,
    },
    /// The find box's suffix lookup: the Runs whose id ends in it (and
    /// whether the list was cut), or why it could not be read.
    Resolved {
        suffix: String,
        found: Result<(Vec<String>, bool), String>,
    },
}

impl ActionFeed {
    /// The action this feed is about (`None` for a lookup).
    pub(crate) fn id(&self) -> Option<u64> {
        match self {
            ActionFeed::Planned { id, .. }
            | ActionFeed::Replanned { id, .. }
            | ActionFeed::Failed { id, .. }
            | ActionFeed::Done { id, .. } => Some(*id),
            ActionFeed::Resolved { .. } => None,
        }
    }
}

#[cfg(test)]
#[path = "action_tests.rs"]
mod tests;
