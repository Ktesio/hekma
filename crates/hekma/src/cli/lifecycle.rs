//! The Run-grain lifecycle verbs (story 21-6, PRD FR-50): `hekma agent
//! stop|pause|resume|drain <TARGET|--selector SEL>` and `hekma run close
//! <RUN_ID|--selector SEL>`.
//!
//! A TARGET is a run id or an agent name. An agent name with no other flag
//! keeps today's instance route and output exactly. A run id acts through
//! `POST /v0/runs/{id}/<verb>`: on the Run that owns its agent's supervised
//! process the verb is the agent's own (same ladder, same bound, same
//! honesty notes); any other Run is refused per Run, naming its depth. A
//! Selector rides the shared fan-out ([`super::fanout`]).
//!
//! `start` and `send` take no Selector: a Selector resolves non-ended Runs
//! and there is nothing to start, and `send` carries content to one agent's
//! input channel.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use hekma_engine::{Engine, LifecycleState, RunLifecycleVerb, RunRecord};
use serde_json::{json, Value};

use super::agent::{
    map_engine_error_parked, note_if_best_effort, open_read_only_engine, route, RoutedError,
};
use super::fanout::{self, ActResult, FanoutFlags, Refusal, SetAct, Target, VerbWords};
use super::host_client::{segment, CallError};
use crate::cli::run::{map_run_code, run_error_class};
use crate::error::AgentIo;
use crate::ui;

/// The flags every lifecycle verb shares, plus its own bound.
pub struct LifecycleArgs {
    /// A run id or an agent name (without `--selector`).
    pub target: Option<String>,
    /// `--selector key=value[,key=value…]`.
    pub selector: Option<String>,
    pub dry_run: bool,
    pub yes: bool,
    pub json: bool,
    /// `stop --timeout <secs>`.
    pub timeout_secs: Option<u64>,
    /// `drain --timeout-ms <ms>`.
    pub timeout_ms: Option<u64>,
}

fn words(verb: RunLifecycleVerb) -> VerbWords {
    match verb {
        RunLifecycleVerb::Stop => VerbWords {
            verb: "stop",
            past: "stopped",
            question: "Stop",
            imperative: "stop",
        },
        RunLifecycleVerb::Pause => VerbWords {
            verb: "pause",
            past: "paused",
            question: "Pause",
            imperative: "pause",
        },
        RunLifecycleVerb::Resume => VerbWords {
            verb: "resume",
            past: "resumed",
            question: "Resume",
            imperative: "resume",
        },
        RunLifecycleVerb::Drain => VerbWords {
            verb: "drain",
            past: "drained",
            question: "Drain",
            imperative: "drain",
        },
    }
}

/// The verb's body fields (the bound) and each Run's own bound for the
/// set act's wait.
fn body_and_bound(verb: RunLifecycleVerb, args: &LifecycleArgs) -> (Value, Duration) {
    match verb {
        RunLifecycleVerb::Stop => {
            let window = args.timeout_secs.map(super::agent::served_stop_window);
            let body = window.map_or_else(|| json!({}), |secs| json!({ "window_secs": secs }));
            // The graceful window, then the forced kill.
            (body, Duration::from_secs(window.unwrap_or(30) + 5))
        }
        RunLifecycleVerb::Drain => {
            let body = args
                .timeout_ms
                .map_or_else(|| json!({}), |ms| json!({ "timeout_ms": ms }));
            // The bounded wait, then the stop ladder.
            let wait = Duration::from_millis(args.timeout_ms.unwrap_or(30_000));
            (body, wait + Duration::from_secs(35))
        }
        RunLifecycleVerb::Pause | RunLifecycleVerb::Resume => (json!({}), Duration::from_secs(10)),
    }
}

/// `hekma agent stop|pause|resume|drain <TARGET|--selector SEL>`.
pub fn run(verb: RunLifecycleVerb, args: LifecycleArgs) -> Result<(), Box<dyn std::error::Error>> {
    let target = Target::parse(args.target.as_deref(), args.selector.as_deref())?
        .prefer_agent()
        .resolve_suffix()?;
    let flags = FanoutFlags {
        dry_run: args.dry_run,
        yes: args.yes,
        json: args.json,
    };
    let words = words(verb);
    // Today's instance route and output, byte for byte.
    if let Target::Instance(name) = &target {
        if !flags.dry_run && !flags.json {
            return match verb {
                RunLifecycleVerb::Stop => super::agent::stop(name, args.timeout_secs),
                RunLifecycleVerb::Pause => super::agent::pause(name),
                RunLifecycleVerb::Resume => super::agent::resume(name),
                RunLifecycleVerb::Drain => super::agent::drain(name, args.timeout_ms),
            };
        }
    }
    let (body, per_run) = body_and_bound(verb, &args);
    match target {
        Target::Instance(name) => {
            let engine = open_read_only_engine()?;
            let run_id = engine
                .blocking()
                .instance_run(&name)
                .map_err(|err| run_error_class(&err, err.to_string()))?
                .record
                .run_id
                .to_string();
            single(verb, &engine, &run_id, &words, flags, body)
        }
        Target::Run(run_id) => {
            let engine = open_read_only_engine()?;
            single(verb, &engine, &run_id, &words, flags, body)
        }
        Target::Selector(selector) => {
            let plan = move |engine: &Engine, run: &RunRecord, set: &[String]| {
                plan_one(engine, verb, run, set)
            };
            let path = match verb {
                RunLifecycleVerb::Stop => "/v0/runs/stop",
                RunLifecycleVerb::Pause => "/v0/runs/pause",
                RunLifecycleVerb::Resume => "/v0/runs/resume",
                RunLifecycleVerb::Drain => "/v0/runs/drain",
            };
            // Rows are printed after the act, so an agent's state is the
            // one the set left it in; read once per agent.
            let states = RefCell::new(HashMap::new());
            let running = |agent: &str| {
                *states
                    .borrow_mut()
                    .entry(agent.to_string())
                    .or_insert_with(|| agent_is_running(agent))
            };
            // Each agent's state before the act, read once the set is
            // fixed, for the rows' `<before> → <after>`.
            let before = RefCell::new(HashMap::new());
            let snapshot = |runs: &[RunRecord]| {
                let mut before = before.borrow_mut();
                for agent in runs.iter().filter_map(|run| run.instance.as_deref()) {
                    if !before.contains_key(agent) {
                        before.insert(agent.to_string(), agent_state(agent));
                    }
                }
                Ok(true)
            };
            // A human act prints one summary and the aligned rows after it;
            // a dry run and `--json` print as they always did.
            let human_act = !flags.dry_run && !flags.json;
            let acted = RefCell::new(Vec::new());
            let render_in_set = |result: &ActResult| {
                if human_act {
                    acted
                        .borrow_mut()
                        .push(set_row(&running, &before.borrow(), result));
                    None
                } else {
                    render_with(&running, result)
                }
            };
            let outcome = fanout::run_selector(
                &selector,
                &words,
                flags,
                &plan,
                SetAct {
                    method: "POST",
                    path,
                    body,
                    per_run,
                    render: &render_in_set,
                    decorate: &fanout::as_answered,
                    before_act: Some(&snapshot),
                },
            );
            let rows = acted.into_inner();
            if !rows.is_empty() {
                let look = ui::Look::stdout();
                println!(
                    "{}",
                    ui::verb::set_summary(look, words.past, rows.len(), &selector.to_string())
                );
                for line in ui::verb::set_rows(look, &rows) {
                    println!("{line}");
                }
            }
            outcome
        }
    }
}

/// One Run's dry run: `would-<verb>` (naming the agent, and `acts_on` where
/// the verb would act on calls) or the refusal the act would answer. Planned, subject to the act: the instance verb's own
/// refusals (capability, a race with another command) surface only there.
/// `set` is the ids of every Run of a Selector's set (empty for a single Run,
/// which is planned alone): a `resume` of a child whose holders the set resumes
/// is planned as acting.
fn plan_one(
    engine: &Engine,
    verb: RunLifecycleVerb,
    run: &RunRecord,
    set: &[String],
) -> Result<ActResult, Refusal> {
    let record = engine
        .blocking()
        .plan_run_verb_in_set(run.run_id.as_str(), verb, set)
        .map_err(Refusal::from_run_error)?;
    let acts_on = hekma_engine::disposition_for(verb, &record).map(|_| "calls");
    Ok(
        ActResult::ok(record.run_id.as_str(), format!("would-{}", verb.as_str()))
            .with("agent", json!(record.instance))
            .with("acts_on", json!(acts_on)),
    )
}

/// One target (a run id, or an agent's open Run with `--json`/`--dry-run`).
fn single(
    verb: RunLifecycleVerb,
    engine: &Engine,
    run_id: &str,
    words: &VerbWords,
    flags: FanoutFlags,
    body: Value,
) -> Result<(), Box<dyn std::error::Error>> {
    // Read first: an unknown id is refused before any host starts.
    let record = engine
        .blocking()
        .run(run_id)
        .map_err(|err| run_error_class(&err, err.to_string()))?
        .record;
    if flags.dry_run {
        return match plan_one(engine, verb, &record, &[]) {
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
    let routed = route(
        "POST",
        &format!("/v0/runs/{}/{}", segment(run_id), verb.as_str()),
        Some(body),
    );
    let routed = match routed {
        Ok(routed) => routed,
        Err(RoutedError::Call(CallError::Coded { code, message })) => {
            let diagnostic = map_run_code(&code, message.clone());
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
        Err(RoutedError::Call(call @ (CallError::Engine(_) | CallError::EngineParked(_))))
            if flags.json =>
        {
            let (err, still_parked) = match call {
                CallError::EngineParked(parked) => {
                    let (err, still_parked) = *parked;
                    (err, Some(still_parked))
                }
                CallError::Engine(err) => (err, None),
                _ => unreachable!("matched above"),
            };
            let diagnostic = map_engine_error_parked(err, still_parked.as_deref());
            let refusal = Refusal {
                code: "engine".to_string(),
                message: diagnostic.to_string(),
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
        Err(err) => return Err(err.into_diagnostic()),
    };
    let document = routed.value.unwrap_or(Value::Null);
    // Story 23-4: on a wire Run the verb acted on its model calls at the
    // metering proxy — qualified, never a process verb.
    if let Some(disposition) = hekma_engine::disposition_for(verb, &record) {
        let still_parked = document["still_parked"].as_str();
        let row = ActResult::ok(run_id, words.past)
            .with("acts_on", json!("calls"))
            .with("agent", json!(record.instance))
            .with("still_parked", json!(still_parked));
        if flags.json {
            return fanout::finish(words, flags, 1, vec![row], None, &render);
        }
        ui::success(format!("{} Run {run_id}", capitalized(words.past)));
        let kept = record.instance.as_deref().is_none_or(agent_is_running);
        ui::note(format!(
            "on this Run, {} {} its model calls at the metering proxy: {}calls already sent \
             complete and are billed",
            verb.as_str(),
            match disposition {
                hekma_engine::DispositionVerb::Hold => "holds",
                hekma_engine::DispositionVerb::Release => "releases",
                _ => "rejects",
            },
            if kept {
                "the process keeps running, and "
            } else {
                ""
            }
        ));
        if let Some(why) = still_parked {
            ui::note(format!("Run {run_id}: {why}"));
        }
        return Ok(());
    }
    let instance = document.get("instance").cloned().ok_or_else(|| {
        Box::new(AgentIo {
            message: format!(
                "the local Service Host (pid {}) applied the command to Run {run_id} but sent no \
                 read-back of its agent; check it with: hekma run show {run_id}",
                routed.host_pid
            ),
            ..Default::default()
        }) as Box<dyn std::error::Error>
    })?;
    let row = ActResult::ok(run_id, words.past)
        .with("instance", instance.clone())
        .with(
            "completed",
            document.get("completed").cloned().unwrap_or(Value::Null),
        )
        .with(
            "waited_ms",
            document.get("waited_ms").cloned().unwrap_or(Value::Null),
        )
        .with(
            "still_parked",
            document.get("still_parked").cloned().unwrap_or(Value::Null),
        );
    if flags.json {
        return fanout::finish(words, flags, 1, vec![row], None, &render);
    }
    let name = instance["name"].as_str().unwrap_or_default().to_string();
    let state = instance["state"].as_str().unwrap_or_default().to_string();
    ui::success(format!(
        "{} Run {run_id} (Agent Instance {})",
        capitalized(words.past),
        ui::skill_name(&name)
    ));
    println!("{state}");
    match verb {
        RunLifecycleVerb::Pause => note_if_best_effort(&name, verb.as_str()),
        RunLifecycleVerb::Resume => {
            note_if_best_effort(&name, verb.as_str());
            if let Some(why) = document["still_parked"].as_str() {
                ui::note(format!("Run {run_id}: {why}"));
            }
        }
        RunLifecycleVerb::Drain if document["completed"].as_bool() == Some(false) => {
            ui::note(format!(
                "the drain's bounded wait did NOT complete within {}ms (timed out); the \
                 instance was stopped anyway and the outcome is recorded on its final transition",
                document["waited_ms"].as_u64().unwrap_or(0)
            ));
        }
        _ => {}
    }
    Ok(())
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Whether `agent` is `running`: only then can the process behind a Run
/// inside it be said to keep running (a paused agent's does not, and one
/// that cannot be read is not claimed to).
fn agent_is_running(agent: &str) -> bool {
    open_read_only_engine().is_ok_and(|engine| {
        engine
            .blocking()
            .fleet_entry(agent)
            .is_ok_and(|entry| entry.state == LifecycleState::Running)
    })
}

/// An agent's Lifecycle State, or `None` when it cannot be read (the row
/// then shows only the state after).
fn agent_state(agent: &str) -> Option<String> {
    let engine = open_read_only_engine().ok()?;
    let entry = engine.blocking().fleet_entry(agent).ok()?;
    Some(entry.state.as_str().to_string())
}

/// One set row (`ui::verb::set_rows`): the Run, its agent, the agent's
/// state before (`before`, read when the set was fixed) and after (the
/// host's read-back), and the rest — on a Run with no process, what was
/// acted on; a bounded wait that timed out; calls still parked.
fn set_row(
    running: &dyn Fn(&str) -> bool,
    before: &HashMap<String, Option<String>>,
    result: &ActResult,
) -> ui::verb::SetRow {
    let text = |key: &str| result.field(key).and_then(Value::as_str);
    let instance = result.field("instance");
    let agent = instance
        .and_then(|instance| instance["name"].as_str())
        .or_else(|| text("agent"));
    let after = instance
        .and_then(|instance| instance["state"].as_str())
        .map(str::to_string);
    let prior = after
        .as_ref()
        .and(agent)
        .and_then(|agent| before.get(agent).cloned().flatten());
    let on_calls = text("acts_on") == Some("calls");
    let mut detail = String::new();
    if after.is_none() {
        detail = if on_calls {
            // A resume releases calls; it says nothing about a process.
            let kept = result.outcome != "resumed" && agent.is_none_or(running);
            if kept {
                "   its model calls; the process keeps running".to_string()
            } else {
                "   its model calls".to_string()
            }
        } else {
            // The agent's verb committed, but its read-back did not.
            let read = if agent.is_some() {
                "could not be read; "
            } else {
                ""
            };
            format!("   {read}check it with: hekma run show {}", result.run_id)
        };
    }
    if result.field("completed").and_then(Value::as_bool) == Some(false) {
        detail.push_str(" — the bounded wait timed out; stopped anyway");
    }
    if let Some(why) = text("still_parked") {
        detail.push_str(&format!(" — but {why}"));
    }
    (
        result.run_id.clone(),
        agent.unwrap_or("—").to_string(),
        prior,
        after,
        detail,
    )
}

/// One human line per acted (or planned) Run, for a single target (the set
/// form is [`render_with`]).
fn render(result: &ActResult) -> Option<String> {
    render_with(&agent_is_running, result)
}

/// One human line per acted (or planned) Run: what was acted on is the
/// agent (its name and state) or, on a Run with no process (`acts_on`), the
/// Run's model calls. `running` answers whether a named agent is `running`.
fn render_with(running: &dyn Fn(&str) -> bool, result: &ActResult) -> Option<String> {
    let text = |key: &str| result.field(key).and_then(Value::as_str);
    let on_calls = text("acts_on") == Some("calls");
    let agent = text("agent");
    let named = agent.map(|agent| format!("agent {agent}"));
    if let Some(verb) = result.outcome.strip_prefix("would-") {
        let said: Vec<String> = named
            .into_iter()
            .chain(on_calls.then(|| "its model calls".to_string()))
            .collect();
        let said = if said.is_empty() {
            String::new()
        } else {
            format!(" ({})", said.join("; "))
        };
        return Some(format!("Run {} would {verb}{said}", result.run_id));
    }
    let instance = result.field("instance").and_then(|instance| {
        Some(format!(
            "agent {}: {}",
            instance["name"].as_str()?,
            instance["state"].as_str()?
        ))
    });
    let detail = match instance {
        Some(read_back) => format!(" ({read_back})"),
        None if on_calls => {
            // A resume releases calls; it says nothing about a process.
            let kept = result.outcome != "resumed" && agent.is_none_or(running);
            let said: Vec<String> = named
                .into_iter()
                .chain(Some("its model calls".to_string()))
                .chain(kept.then(|| "the process keeps running".to_string()))
                .collect();
            format!(" ({})", said.join("; "))
        }
        // The agent's verb committed, but its read-back did not.
        None => match named {
            Some(agent) => format!(
                " ({agent} could not be read; check it with: hekma run show {})",
                result.run_id
            ),
            // The row names nothing (an older Service Host's answer).
            None => format!("; check it with: hekma run show {}", result.run_id),
        },
    };
    let timed_out = if result.field("completed").and_then(Value::as_bool) == Some(false) {
        " — the bounded wait timed out; stopped anyway"
    } else {
        ""
    };
    let parked = text("still_parked")
        .map(|why| format!(" — but {why}"))
        .unwrap_or_default();
    Some(ui::success_text(format!(
        "Run {} {}{detail}{timed_out}{parked}",
        result.run_id, result.outcome
    )))
}

/// `hekma run close <RUN_ID|--selector SEL> [--dry-run] [--yes] [--json]`.
pub fn close(args: LifecycleArgs) -> Result<(), Box<dyn std::error::Error>> {
    let target =
        Target::parse(args.target.as_deref(), args.selector.as_deref())?.resolve_suffix()?;
    let flags = FanoutFlags {
        dry_run: args.dry_run,
        yes: args.yes,
        json: args.json,
    };
    let words = VerbWords {
        verb: "close",
        past: "closed",
        question: "Close",
        imperative: "close",
    };
    let plan = |engine: &Engine, run: &RunRecord, _set: &[String]| plan_close(engine, run);
    match target {
        Target::Selector(selector) => fanout::run_selector(
            &selector,
            &words,
            flags,
            &plan,
            SetAct {
                method: "POST",
                path: "/v0/runs/close",
                body: json!({}),
                per_run: Duration::from_secs(5),
                render: &render_close,
                decorate: &fanout::as_answered,
                before_act: None,
            },
        ),
        Target::Run(run_id) | Target::Instance(run_id) if !flags.dry_run => {
            super::run::close(&run_id, flags.json)
        }
        Target::Run(run_id) | Target::Instance(run_id) => {
            let engine = open_read_only_engine()?;
            let record = engine
                .blocking()
                .run(&run_id)
                .map_err(|err| run_error_class(&err, err.to_string()))?
                .record;
            match plan_close(&engine, &record) {
                Ok(row) => fanout::finish(&words, flags, 1, vec![row], None, &render_close),
                Err(refusal) => {
                    let row = ActResult::refused(run_id, &refusal);
                    fanout::finish(
                        &words,
                        flags,
                        1,
                        vec![row],
                        Some(refusal.diagnostic),
                        &render_close,
                    )
                }
            }
        }
    }
}

/// A close's dry run: a Run that owns its agent's process is stopped,
/// never closed.
fn plan_close(_engine: &Engine, run: &RunRecord) -> Result<ActResult, Refusal> {
    if run.process_owner && !run.is_ended() {
        return Err(Refusal::from_run_error(
            hekma_engine::RunError::OwnsProcess {
                run_id: run.run_id.to_string(),
                instance: run.instance.clone().unwrap_or_default(),
            },
        ));
    }
    Ok(ActResult::ok(run.run_id.as_str(), "would-close"))
}

fn render_close(result: &ActResult) -> Option<String> {
    Some(match result.outcome.as_str() {
        "would-close" => format!("Run {} would close", result.run_id),
        _ => ui::success_text(format!("Run {} closed", result.run_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args() -> LifecycleArgs {
        LifecycleArgs {
            target: None,
            selector: None,
            dry_run: false,
            yes: false,
            json: false,
            timeout_secs: None,
            timeout_ms: None,
        }
    }

    #[test]
    fn each_verb_sends_its_own_bound_and_waits_for_it() {
        let (body, bound) = body_and_bound(RunLifecycleVerb::Stop, &args());
        assert_eq!(body, json!({}));
        assert_eq!(bound, Duration::from_secs(35));
        let stop = LifecycleArgs {
            timeout_secs: Some(0),
            ..args()
        };
        let (body, bound) = body_and_bound(RunLifecycleVerb::Stop, &stop);
        assert_eq!(
            body,
            json!({ "window_secs": 1 }),
            "served within the host's bounds"
        );
        assert_eq!(bound, Duration::from_secs(6));
        let drain = LifecycleArgs {
            timeout_ms: Some(1_500),
            ..args()
        };
        let (body, bound) = body_and_bound(RunLifecycleVerb::Drain, &drain);
        assert_eq!(body, json!({ "timeout_ms": 1500 }));
        assert_eq!(bound, Duration::from_millis(36_500));
        let (body, bound) = body_and_bound(RunLifecycleVerb::Pause, &args());
        assert_eq!((body, bound), (json!({}), Duration::from_secs(10)));
        for verb in RunLifecycleVerb::ALL {
            assert_eq!(words(verb).verb, verb.as_str());
        }
    }

    #[test]
    fn results_render_one_line_per_run() {
        let planned = ActResult::ok("run_A", "would-stop").with("agent", json!("a"));
        assert_eq!(render(&planned).unwrap(), "Run run_A would stop (agent a)");
        let acted = ActResult::ok("run_A", "drained")
            .with("instance", json!({"name": "a", "state": "stopped"}))
            .with("completed", json!(false));
        let line = render(&acted).unwrap();
        assert!(
            line.contains("Run run_A drained (agent a: stopped)"),
            "{line}"
        );
        assert!(line.contains("timed out"), "{line}");
        assert_eq!(capitalized("stopped"), "Stopped");
        assert_eq!(capitalized(""), "");
        assert!(render_close(&ActResult::ok("r", "would-close"))
            .unwrap()
            .contains("would close"));
        assert!(render_close(&ActResult::ok("r", "closed"))
            .unwrap()
            .contains("Run r closed"));
    }

    #[test]
    fn a_set_row_names_the_state_before_and_after_and_what_else_happened() {
        let running = |_: &str| true;
        let stopped = |_: &str| false;
        let before: HashMap<String, Option<String>> = [
            ("a".to_string(), Some("running".to_string())),
            ("b".to_string(), None),
        ]
        .into();
        let acted = ActResult::ok("run_A", "paused")
            .with("instance", json!({"name": "a", "state": "paused"}));
        assert_eq!(
            set_row(&running, &before, &acted),
            (
                "run_A".to_string(),
                "a".to_string(),
                Some("running".to_string()),
                Some("paused".to_string()),
                String::new()
            )
        );
        // A state that could not be read before shows only the state after.
        let unread = ActResult::ok("run_B", "stopped")
            .with("instance", json!({"name": "b", "state": "stopped"}))
            .with("completed", json!(false));
        let row = set_row(&running, &before, &unread);
        assert_eq!(row.2, None);
        assert_eq!(row.4, " — the bounded wait timed out; stopped anyway");
        // A Run with no process: its model calls, and whether it keeps running.
        let calls = ActResult::ok("run_C", "paused")
            .with("agent", json!("c"))
            .with("acts_on", json!("calls"));
        assert_eq!(
            set_row(&running, &before, &calls).4,
            "   its model calls; the process keeps running"
        );
        assert_eq!(set_row(&stopped, &before, &calls).4, "   its model calls");
        let resumed = ActResult::ok("run_C", "resumed")
            .with("agent", json!("c"))
            .with("acts_on", json!("calls"))
            .with("still_parked", json!("an Operator hold parks its calls"));
        assert_eq!(
            set_row(&running, &before, &resumed).4,
            "   its model calls — but an Operator hold parks its calls"
        );
        // A committed verb whose read-back failed points at run show.
        let lost = ActResult::ok("run_D", "stopped").with("agent", json!("d"));
        assert_eq!(
            set_row(&running, &before, &lost).4,
            "   could not be read; check it with: hekma run show run_D"
        );
        let anonymous = ActResult::ok("run_E", "stopped");
        let row = set_row(&running, &before, &anonymous);
        assert_eq!(row.1, "—");
        assert_eq!(row.4, "   check it with: hekma run show run_E");
    }

    // Cites int-0fwpsp#ac1
    // Cites int-0fwpsp#ac3
    // Cites int-0fwpsp#ac5
    #[test]
    fn a_row_for_a_run_with_no_process_says_it_acted_on_its_model_calls() {
        let calls = |outcome: &str| ActResult::ok("run_A", outcome).with("acts_on", json!("calls"));
        for past in ["stopped", "drained", "paused"] {
            let line = render(&calls(past)).unwrap();
            assert!(
                line.ends_with(&format!(
                    "Run run_A {past} (its model calls; the process keeps running)"
                )),
                "{line}"
            );
            let inside = calls(past).with("agent", json!("demo"));
            let line = render_with(&|_| true, &inside).unwrap();
            assert!(
                line.ends_with(&format!(
                    "Run run_A {past} (agent demo; its model calls; the process keeps running)"
                )),
                "{line}"
            );
            // An agent that is not running: no claim about the process.
            let line = render_with(&|_| false, &inside).unwrap();
            assert!(
                line.ends_with(&format!("Run run_A {past} (agent demo; its model calls)")),
                "{line}"
            );
        }
        // A resume releases calls: it says nothing about a process.
        let line = render(&calls("resumed").with("still_parked", json!("they wait"))).unwrap();
        assert!(
            line.ends_with("Run run_A resumed (its model calls) \u{2014} but they wait"),
            "{line}"
        );
        // The dry run claims nothing about a process either.
        assert_eq!(
            render(&calls("would-stop")).unwrap(),
            "Run run_A would stop (its model calls)"
        );
        assert_eq!(
            render(&calls("would-pause").with("agent", json!("demo"))).unwrap(),
            "Run run_A would pause (agent demo; its model calls)"
        );
    }

    // Cites int-2278v7#ac1
    #[test]
    fn a_resumed_run_with_no_wire_path_freed_with_its_agent_shows_the_agents_state() {
        // The set resumed the agent that held it: its row reads the agent back
        // and claims nothing failed to read.
        let row = ActResult::ok("run_A", "resumed")
            .with("instance", json!({"name": "pq", "state": "running"}));
        let line = render(&row).unwrap();
        assert!(
            line.ends_with("Run run_A resumed (agent pq: running)"),
            "{line}"
        );
        assert!(!line.contains("could not be read"), "{line}");
    }

    // Cites int-0fwpsp#ac4
    #[test]
    fn a_row_whose_agent_could_not_be_read_says_so_and_never_prints_a_question_mark() {
        let row = ActResult::ok("run_A", "stopped").with("agent", json!("demo"));
        let line = render(&row).unwrap();
        assert!(
            line.ends_with(
                "Run run_A stopped (agent demo could not be read; check it with: \
                 hekma run show run_A)"
            ),
            "{line}"
        );
        // A row that names nothing at all (an older Service Host's) claims
        // no agent.
        let line = render(&ActResult::ok("run_A", "paused")).unwrap();
        assert!(
            line.ends_with("Run run_A paused; check it with: hekma run show run_A"),
            "{line}"
        );
    }
}
