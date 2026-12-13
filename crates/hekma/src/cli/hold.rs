//! `hekma hold`, `hekma release`, `hekma reroute` and `hekma reject` (story
//! 23-4, PRD FR-56): act on a Run's model calls at the shared metering
//! proxy — park them, let them through, send them to another route, or
//! refuse them. One Run by id, or every open Run a Selector matches through
//! the shared fan-out (`--dry-run`, `--yes`, `--json`).

use std::time::Duration;

use hekma_engine::{DispositionVerb, Engine, RunRecord};
use serde_json::{json, Value};

use super::agent::{open_read_only_engine, route, RoutedError};
use super::fanout::{self, ActResult, FanoutFlags, Refusal, SetAct, Target, VerbWords};
use super::host_client::{segment, CallError};
use crate::cli::run::{map_run_code, run_error_class};
use crate::ui;

/// What `hekma hold|release|reroute|reject` acts with.
#[derive(Debug, Default)]
pub struct HoldArgs {
    /// A run id (without `--selector`).
    pub target: Option<String>,
    /// `--selector key=value[,key=value…]`.
    pub selector: Option<String>,
    /// `reroute --via <binding>/<route>`.
    pub via: Option<String>,
    /// `reroute --off`.
    pub off: bool,
    pub dry_run: bool,
    pub yes: bool,
    pub json: bool,
}

/// The four verbs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldVerb {
    Hold,
    Release,
    Reroute,
    Reject,
}

impl HoldVerb {
    fn name(self) -> &'static str {
        match self {
            HoldVerb::Hold => "hold",
            HoldVerb::Release => "release",
            HoldVerb::Reroute => "reroute",
            HoldVerb::Reject => "reject",
        }
    }

    /// The engine's disposition verb, for planning: a reroute names the
    /// route it was given (`--via`), or none (`--off`).
    fn planned(self, via: Option<&str>) -> DispositionVerb {
        match self {
            HoldVerb::Hold => DispositionVerb::Hold,
            HoldVerb::Release => DispositionVerb::Release,
            HoldVerb::Reroute => DispositionVerb::Reroute(via.map(str::to_string)),
            HoldVerb::Reject => DispositionVerb::Reject,
        }
    }

    /// How the verb reads in the fan-out's words. `reroute --off` clears a
    /// reroute: it reads that way, never as "rerouted".
    fn words_for(self, off: bool) -> VerbWords {
        if self == HoldVerb::Reroute && off {
            return VerbWords {
                verb: "reroute",
                past: "cleared",
                question: "Clear the reroute of",
                imperative: "clear the reroute of",
            };
        }
        self.words()
    }

    fn words(self) -> VerbWords {
        match self {
            HoldVerb::Hold => VerbWords {
                verb: "hold",
                past: "held",
                question: "Hold",
                imperative: "hold",
            },
            HoldVerb::Release => VerbWords {
                verb: "release",
                past: "released",
                question: "Release",
                imperative: "release",
            },
            HoldVerb::Reroute => VerbWords {
                verb: "reroute",
                past: "rerouted",
                question: "Reroute",
                imperative: "reroute",
            },
            HoldVerb::Reject => VerbWords {
                verb: "reject",
                past: "rejected",
                question: "Reject",
                imperative: "reject",
            },
        }
    }
}

/// The note every answer carries.
const NOTE: &str = "this acts on the Run's model calls at the metering proxy: the process keeps \
                    running, and calls already sent complete and are billed";

/// One Run's dry run: what the verb would do, or the refusal the act would
/// answer: the engine's own gate, read-only, so the plan and the act agree
/// on which Runs reach the proxy (a wire path, a Lease or an active Run
/// Key, or a Run beneath that does), and on a route that does not exist.
/// `set` is the ids of every Run of a Selector's set (empty for a single Run,
/// which is planned alone): a `release` of a child whose holders the set
/// releases is planned as acting.
fn plan_one(
    engine: &Engine,
    verb: HoldVerb,
    via: Option<&str>,
    run: &RunRecord,
    set: &[String],
) -> Result<ActResult, Refusal> {
    let run_id = run.run_id.as_str();
    let (_, qualifier) = engine
        .blocking()
        .plan_disposition_in_set(run_id, verb.planned(via), set)
        .map_err(Refusal::from_run_error)?;
    Ok(ActResult::ok(run_id, format!("would-{}", verb.name())).with("qualifier", json!(qualifier)))
}

/// One row's human line. `off` is `reroute --off`: the outcome tokens
/// (`rerouted`, `unchanged`, `would-reroute`) are the `--json` wire
/// vocabulary and stay; the line says the Run's own reroute was cleared, or
/// that it had none (a Run above may still reroute it: the qualifier says).
fn render(result: &ActResult, off: bool) -> Option<String> {
    if let Some(verb) = result.outcome.strip_prefix("would-") {
        let mut line = if off {
            format!(
                "Run {} would clear its own reroute, if one is stored",
                result.run_id
            )
        } else {
            format!("Run {} would {verb}", result.run_id)
        };
        if let Some(what) = result.field("qualifier").and_then(Value::as_str) {
            line.push_str(&format!(" ({what})"));
        }
        return Some(line);
    }
    let mut line = match (off, result.outcome.as_str()) {
        (true, "rerouted") => format!("Run {} cleared its own reroute", result.run_id),
        (true, "unchanged") => format!(
            "Run {} had no reroute of its own; nothing changed",
            result.run_id
        ),
        _ => format!("Run {} {}", result.run_id, result.outcome),
    };
    for key in ["still_parked", "qualifier"] {
        if let Some(why) = result.field(key).and_then(Value::as_str) {
            line.push_str(&format!(" ({why})"));
        }
    }
    Some(line)
}

fn body(verb: HoldVerb, args: &HoldArgs) -> Result<Value, Box<dyn std::error::Error>> {
    match verb {
        HoldVerb::Reroute => match (&args.via, args.off) {
            (Some(via), false) => Ok(json!({ "route": via })),
            (None, true) => Ok(json!({ "route": Value::Null })),
            _ => Err(fanout::invalid(
                "reroute takes exactly one of --via <binding>/<route> or --off".to_string(),
            )),
        },
        _ if args.via.is_some() || args.off => Err(fanout::invalid(format!(
            "--via and --off apply to reroute only, not {}",
            verb.name()
        ))),
        _ => Ok(json!({})),
    }
}

/// `hekma hold|release|reroute|reject <RUN_ID|--selector SEL>`.
pub fn run(verb: HoldVerb, args: HoldArgs) -> Result<(), Box<dyn std::error::Error>> {
    let target =
        Target::parse(args.target.as_deref(), args.selector.as_deref())?.resolve_suffix()?;
    let flags = FanoutFlags {
        dry_run: args.dry_run,
        yes: args.yes,
        json: args.json,
    };
    let off = verb == HoldVerb::Reroute && args.off;
    let words = verb.words_for(off);
    let body = body(verb, &args)?;
    match target {
        Target::Selector(selector) => {
            let via = args.via.clone();
            let plan = move |engine: &Engine, run: &RunRecord, set: &[String]| {
                plan_one(engine, verb, via.as_deref(), run, set)
            };
            let path = match verb {
                HoldVerb::Hold => "/v0/runs/hold",
                HoldVerb::Release => "/v0/runs/release",
                HoldVerb::Reroute => "/v0/runs/reroute",
                HoldVerb::Reject => "/v0/runs/reject",
            };
            fanout::run_selector(
                &selector,
                &words,
                flags,
                &plan,
                SetAct {
                    method: "POST",
                    path,
                    body,
                    per_run: Duration::from_secs(5),
                    render: &|result| render(result, off),
                    decorate: &fanout::as_answered,
                    before_act: None,
                },
            )
        }
        Target::Run(run_id) | Target::Instance(run_id) => {
            single(verb, &run_id, &words, flags, body, off)
        }
    }
}

fn single(
    verb: HoldVerb,
    run_id: &str,
    words: &VerbWords,
    flags: FanoutFlags,
    body: Value,
    off: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let render = |result: &ActResult| render(result, off);
    let engine = open_read_only_engine()?;
    let record = engine
        .blocking()
        .run(run_id)
        .map_err(|err| run_error_class(&err, err.to_string()))?
        .record;
    if flags.dry_run {
        return match plan_one(&engine, verb, body["route"].as_str(), &record, &[]) {
            Ok(row) => fanout::finish(words, flags, 1, vec![row], None, &render),
            Err(refusal) => {
                let row = ActResult::refused(run_id, &refusal);
                fanout::finish(
                    words,
                    flags,
                    1,
                    vec![row],
                    Some(refusal.diagnostic),
                    &render,
                )
            }
        };
    }
    drop(engine);
    let routed = match route(
        "POST",
        &format!("/v0/runs/{}/{}", segment(run_id), verb.name()),
        Some(body),
    ) {
        Ok(routed) => routed,
        Err(RoutedError::Call(CallError::Coded { code, message })) => {
            let diagnostic = map_run_code(&code, message.clone());
            // Under --json a refusal is a row of the results document, as
            // every lifecycle verb answers it.
            if flags.json {
                let refusal = Refusal {
                    code,
                    message,
                    diagnostic,
                };
                let row = ActResult::refused(run_id, &refusal);
                return fanout::finish(
                    words,
                    flags,
                    1,
                    vec![row],
                    Some(refusal.diagnostic),
                    &render,
                );
            }
            return Err(diagnostic);
        }
        Err(err) => return Err(err.into_diagnostic()),
    };
    let document = routed.value.unwrap_or(Value::Null);
    let changed = document["changed"].as_bool().unwrap_or(false);
    let reasons: Vec<String> = document["reasons"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    // The `--json` token is the verb's own past tense, also for `--off`.
    let outcome = if changed {
        verb.words().past
    } else {
        "unchanged"
    };
    // A release that leaves the calls parked says so, with the way out.
    let still_parked = document["still_parked"].as_str();
    let qualifier = document["qualifier"].as_str();
    let row = ActResult::ok(run_id, outcome)
        .with("reasons", json!(reasons))
        .with("still_parked", json!(still_parked))
        .with("qualifier", json!(qualifier));
    if flags.json {
        return fanout::finish(words, flags, 1, vec![row], None, &render);
    }
    if changed && off {
        ui::success(format!("Run {run_id} cleared its own reroute"));
    } else if changed {
        ui::success(format!("Run {run_id} {}", words.past));
    } else if still_parked.is_some() {
        ui::note(format!("Run {run_id} has no hold to release"));
    } else if off {
        ui::note(format!(
            "Run {run_id} had no reroute of its own; nothing changed"
        ));
    } else {
        ui::note(format!(
            "Run {run_id} was already {}; nothing changed",
            words.past
        ));
    }
    println!(
        "dispositions: {}",
        if reasons.is_empty() {
            "none".to_string()
        } else {
            reasons.join(", ")
        }
    );
    if let Some(why) = still_parked {
        ui::note(format!("Run {run_id}: {why}"));
    }
    if let Some(what) = qualifier {
        ui::note(format!("Run {run_id}: {what}"));
    }
    ui::note(NOTE);
    Ok(())
}
