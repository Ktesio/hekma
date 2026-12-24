//! The action threads (C6): one thread per action in flight, so a stop
//! that holds its request for a whole 30 s ladder never blocks a pause
//! behind it. Each thread talks to the host through its own
//! [`HostClient`] and hands one [`ActionFeed`] back to the screen.
//!
//! * **Plan.** A verb on Runs asks the host for each Run's dry run
//!   (`{"dry_run": true}` on the verb's own route, the host's `run-dry-run`
//!   feature: a host without it would act, so it is never sent one). A
//!   verb on a Selector mints a set (`POST /v0/runs/select`), exactly as the
//!   CLI's fan-out does (more than 1000 Runs is refused, never cut). A
//!   budget change asks for its own dry run (what breaches at once).
//! * **Act.** On `y` the plan is asked again (a set is minted again and
//!   its rows compared); a change (a Run that moved, ended or grew
//!   children, or a set whose Runs changed) comes back as a fresh plan
//!   instead of acting.
//!   A set token older than its 10 minutes (or refused as expired, used or
//!   forgotten, since a host remembers only 64) is minted again and comes
//!   back as a fresh plan too.
//! * **Never starts a host** unless the screen asked and was answered yes
//!   (`start_host`), and never a remote one.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use hekma_engine::{RunLimitsOutcome, VerbPlan};
use serde_json::{json, Value};

use super::action::{
    Action, ActionFeed, ActionRequest, LabelUndo, Payload, Plan, Refused, RunPlan, RunResult,
    Target, Verb,
};
use super::data::Feed;
use crate::cli::fanout::{self, SetRow};
use crate::cli::host_client::{segment, CallError, HostClient, RemoteHost};

/// The longest a plan (a dry run, a select) may take.
const PLAN_BOUND: Duration = Duration::from_secs(10);

/// The longest a non-stop act on one Run may take.
const ACT_BOUND: Duration = Duration::from_secs(60);

/// How `top` reaches the host its actions go to.
#[derive(Clone, Debug)]
pub(crate) enum Connector {
    /// The state root's own host, found through `control.json` (started
    /// only when the screen asked and was answered yes).
    Local(PathBuf),
    /// A remote host (`--host`): never started. Shared with `Feeder` so live
    /// bearer-secret rotation refreshes operator actions too (Phase 3B AI-55 fix H4).
    Remote(std::sync::Arc<std::sync::Mutex<RemoteHost>>),
}

impl Connector {
    /// A client for the host, or why there is none.
    fn client(&self, start_host: bool) -> Result<HostClient, Refused> {
        match self {
            Connector::Remote(spec) => {
                let mut guard = spec.lock().unwrap_or_else(|p| p.into_inner());
                guard.connect_with_refresh().map_err(refused_of)
            }
            Connector::Local(root) => {
                if let Some(client) = HostClient::find(root) {
                    return Ok(client);
                }
                if !start_host {
                    return Err(Refused::new(
                        "no-host",
                        "no Service Host is running, and an action needs one; nothing was done",
                    ));
                }
                HostClient::connect_quiet(root).map_err(refused_of)
            }
        }
    }

    /// The state root, for a local host.
    fn root(&self) -> Option<&PathBuf> {
        match self {
            Connector::Local(root) => Some(root),
            Connector::Remote(_) => None,
        }
    }
}

/// Run `request` on a thread of its own; its feed goes to `out`.
pub(crate) fn spawn(connector: Connector, request: ActionRequest, out: Sender<Feed>) {
    let _ = std::thread::Builder::new()
        .name("hekma-top-action".into())
        .spawn(move || {
            let feed = run(&connector, request);
            let _ = out.send(Feed::Action(Box::new(feed)));
        });
}

/// Do `request` and say what came of it.
pub(crate) fn run(connector: &Connector, request: ActionRequest) -> ActionFeed {
    match request {
        ActionRequest::Plan { action, start_host } => {
            let id = action.id;
            match connector.client(start_host) {
                Ok(client) => plan(&client, action),
                Err(refused) => ActionFeed::Failed { id, refused },
            }
        }
        ActionRequest::Act { action, shown } => {
            let id = action.id;
            match connector.client(false) {
                Ok(client) => act(&client, action, &shown),
                Err(refused) => ActionFeed::Failed { id, refused },
            }
        }
        ActionRequest::Resolve { suffix } => ActionFeed::Resolved {
            found: resolve(connector, &suffix),
            suffix,
        },
    }
}

/// A host call's failure as a refusal (its code and sentence).
pub(crate) fn refused_of(err: CallError) -> Refused {
    match err {
        CallError::Coded { code, message } => Refused::new(code, message),
        CallError::Engine(err) => Refused::new("engine", err.to_string()),
        CallError::EngineParked(parked) => {
            let (err, still) = *parked;
            Refused::new("engine", format!("{err}; {still}"))
        }
        CallError::Registry(err) => Refused::new("registry", err.to_string()),
        CallError::Config(err) => Refused::new("config", err.to_string()),
        CallError::Refused(message) => Refused::new("refused", message),
        CallError::Unavailable(message) | CallError::NotSent(message) => {
            Refused::new("service-host", message)
        }
    }
}

/// The host's `features`, read once per action.
fn features(client: &HostClient) -> Vec<String> {
    client
        .clone()
        .planning(PLAN_BOUND)
        .call("GET", "/v0/version", None)
        .ok()
        .flatten()
        .and_then(|version| super::source::features_of(&version))
        .unwrap_or_default()
}

fn plan(client: &HostClient, action: Action) -> ActionFeed {
    let id = action.id;
    if action.verb == Verb::Labels {
        return label_edit(client, &action);
    }
    let fresh = match fresh_plan(client, &action) {
        Ok(plan) => plan,
        Err(refused) => return ActionFeed::Failed { id, refused },
    };
    if fresh.acts_at_once(action.verb) {
        return run_plan(client, &action, &fresh);
    }
    ActionFeed::Planned { id, plan: fresh }
}

/// The plan for `action` as the host sees it now.
fn fresh_plan(client: &HostClient, action: &Action) -> Result<Plan, Refused> {
    let planner = client.clone().planning(PLAN_BOUND);
    match (&action.target, &action.payload) {
        (Target::Runs(runs), Payload::Budget { change }) => {
            let run = runs.first().cloned().ok_or_else(no_run)?;
            Ok(Plan::Budget {
                outcome: Box::new(budget_dry_run(&planner, &run.run_id, change)),
                run,
            })
        }
        (Target::Selector(selector), _) => mint(&planner, selector),
        (Target::Runs(runs), payload) => {
            let kind = action.verb.kind().ok_or_else(no_run)?;
            if !features(client).iter().any(|f| f == "run-dry-run") {
                return Err(Refused::new(
                    "no-dry-run",
                    format!(
                        "this Service Host (hekma {}) cannot plan a verb without doing it, so top \
                         will not act through it; use the hekma CLI, or restart the host on hekma \
                         0.13 or later; nothing was done",
                        client.hekma_version()
                    ),
                ));
            }
            let mut plans = Vec::with_capacity(runs.len());
            for run in runs {
                let mut body = json!({"dry_run": true});
                if let Payload::Reroute { route } = payload {
                    body["route"] = json!(route);
                }
                let path = format!("/v0/runs/{}/{}", segment(&run.run_id), kind.as_str());
                let plan = planner
                    .call("POST", &path, Some(&body))
                    .map_err(refused_of)
                    .and_then(|document| {
                        document
                            .and_then(|document| serde_json::from_value::<VerbPlan>(document).ok())
                            .ok_or_else(|| {
                                Refused::new(
                                    "no-plan",
                                    format!("{} sent no plan for this Run", client.describe()),
                                )
                            })
                    });
                if let Err(refused) = &plan {
                    if refused.code == "service-host" {
                        return Err(refused.clone());
                    }
                }
                plans.push(RunPlan {
                    run: run.clone(),
                    plan,
                });
            }
            Ok(Plan::Runs(plans))
        }
    }
}

fn no_run() -> Refused {
    Refused::new("no-run", "no Run is selected; nothing was done")
}

/// Mint a set for `selector` (`POST /v0/runs/select`).
fn mint(planner: &HostClient, selector: &str) -> Result<Plan, Refused> {
    let parsed = selector
        .parse::<hekma_engine::Selector>()
        .map_err(|err| Refused::new("invalid-selector", format!("selector: {err}")))?;
    let document = planner
        .call(
            "POST",
            fanout::SELECT_PATH,
            Some(&fanout::select_body(&parsed)),
        )
        .map_err(refused_of)?
        .unwrap_or(Value::Null);
    let selection = fanout::selection_of(&document).ok_or_else(|| {
        Refused::new(
            "no-plan",
            format!(
                "{} answered the selection without a set token or its Runs; nothing was done",
                planner.describe()
            ),
        )
    })?;
    Ok(Plan::Set {
        token: selection.token,
        rows: fanout::plan_rows(&selection.runs),
        minted: Instant::now(),
    })
}

/// A budget change's dry run on one Run.
fn budget_dry_run(
    planner: &HostClient,
    run_id: &str,
    change: &hekma_engine::RunLimitChange,
) -> Result<RunLimitsOutcome, Refused> {
    let mut body = crate::cli::budget::change_body(change);
    body["dry_run"] = json!(true);
    planner
        .call(
            "PATCH",
            &format!("/v0/runs/{}/limits", segment(run_id)),
            Some(&body),
        )
        .map_err(refused_of)?
        .and_then(|document| serde_json::from_value::<RunLimitsOutcome>(document).ok())
        .ok_or_else(|| Refused::new("no-plan", "the host sent no plan for this change"))
}

fn act(client: &HostClient, action: Action, shown: &Plan) -> ActionFeed {
    let id = action.id;
    if action.verb == Verb::Labels {
        return label_edit(client, &action);
    }
    if shown.token_expired(Instant::now()) {
        return replan(
            client,
            &action,
            "the set token was about to expire (it lives 10 minutes), so the host was asked again",
        );
    }
    // Re-check on `y`: ask the host again. A set is minted again too (its
    // token is single-use, so the shown one is never spent on a re-check),
    // and its rows — each Run, its status, its control and agent — must
    // match the table shown; the fresh token is the one acted on.
    let fresh = match fresh_plan(client, &action) {
        Ok(plan) => plan,
        Err(refused) => return ActionFeed::Failed { id, refused },
    };
    if !shown.same_as(&fresh) {
        let what = if matches!(shown, Plan::Set { .. }) {
            "the Runs the Selector matches changed"
        } else {
            "the Run changed"
        };
        return ActionFeed::Replanned {
            id,
            plan: fresh,
            why: format!(
                "{what} since this plan was shown, so here is the host's new plan; nothing was \
                 done"
            ),
        };
    }
    run_plan(client, &action, &fresh)
}

/// Ask for a fresh plan after `why`.
fn replan(client: &HostClient, action: &Action, why: &str) -> ActionFeed {
    match fresh_plan(client, action) {
        Ok(plan) => ActionFeed::Replanned {
            id: action.id,
            plan,
            why: format!("{why}; nothing was done"),
        },
        Err(refused) => ActionFeed::Failed {
            id: action.id,
            refused,
        },
    }
}

/// Do what `plan` says.
fn run_plan(client: &HostClient, action: &Action, plan: &Plan) -> ActionFeed {
    let id = action.id;
    let mut notes = Vec::new();
    match plan {
        Plan::Set { token, rows, .. } => {
            let Some(path) = action.verb.set_path() else {
                return ActionFeed::Failed {
                    id,
                    refused: no_run(),
                };
            };
            let fields = match &action.payload {
                Payload::Stop { window_secs } => json!({"window_secs": window_secs}),
                Payload::Reroute { route } => json!({"route": route}),
                _ => json!({}),
            };
            let per_run = match &action.payload {
                Payload::Stop { window_secs } => Duration::from_secs(window_secs + 15),
                _ => Duration::from_secs(10),
            };
            let bounded = client
                .clone()
                .bounded(fanout::set_wait(rows.len(), per_run));
            let answered = bounded.call_collecting(
                "POST",
                path,
                Some(&fanout::act_body(&fields, token)),
                &mut notes,
            );
            match answered {
                Err(CallError::Coded { code, .. }) if code.starts_with("set-token-") => replan(
                    client,
                    action,
                    &format!("the host refused the set token ({code})"),
                ),
                Err(err) => ActionFeed::Failed {
                    id,
                    refused: refused_of(err),
                },
                Ok(document) => {
                    let rows = document
                        .as_ref()
                        .and_then(|document| document["results"].as_array().cloned())
                        .unwrap_or_default();
                    let results = fanout::set_rows(rows)
                        .into_iter()
                        .map(|row| match row {
                            SetRow::Done(result) => RunResult {
                                run_id: result.run_id,
                                result: Ok(result.outcome),
                            },
                            SetRow::Refused { run_id, refusal } => RunResult {
                                run_id,
                                result: Err(Refused::new(refusal.code, refusal.message)),
                            },
                        })
                        .collect();
                    ActionFeed::Done {
                        id,
                        results,
                        notes,
                        undo: None,
                    }
                }
            }
        }
        Plan::Budget { run, .. } => {
            let Payload::Budget { change } = &action.payload else {
                return ActionFeed::Failed {
                    id,
                    refused: no_run(),
                };
            };
            let answered = client.clone().bounded(ACT_BOUND).call_collecting(
                "PATCH",
                &format!("/v0/runs/{}/limits", segment(&run.run_id)),
                Some(&crate::cli::budget::change_body(change)),
                &mut notes,
            );
            let result = match answered {
                Ok(document) => {
                    if let Some(outcome) = document.and_then(|document| {
                        serde_json::from_value::<RunLimitsOutcome>(document).ok()
                    }) {
                        notes.extend(outcome.notes.iter().cloned());
                        Ok(outcome.direction.as_str().to_string())
                    } else {
                        Ok("changed".to_string())
                    }
                }
                Err(err) => Err(refused_of(err)),
            };
            ActionFeed::Done {
                id,
                results: vec![RunResult {
                    run_id: run.run_id.clone(),
                    result,
                }],
                notes,
                undo: None,
            }
        }
        Plan::Runs(plans) => {
            let Some(kind) = action.verb.kind() else {
                return ActionFeed::Failed {
                    id,
                    refused: no_run(),
                };
            };
            let mut results = Vec::with_capacity(plans.len());
            for planned in plans {
                if let Err(refused) = &planned.plan {
                    results.push(RunResult {
                        run_id: planned.run.run_id.clone(),
                        result: Err(refused.clone()),
                    });
                    continue;
                }
                let path = format!(
                    "/v0/runs/{}/{}",
                    segment(&planned.run.run_id),
                    kind.as_str()
                );
                let (body, caller) = match &action.payload {
                    // A stop holds its request for the whole ladder: no
                    // overall bound beyond the window.
                    Payload::Stop { window_secs } => (
                        Some(json!({"window_secs": window_secs})),
                        client
                            .clone()
                            .bounded(Duration::from_secs(window_secs + 30)),
                    ),
                    Payload::Reroute { route } => (
                        Some(json!({"route": route})),
                        client.clone().bounded(ACT_BOUND),
                    ),
                    _ => (None, client.clone().bounded(ACT_BOUND)),
                };
                let result = match caller.call_collecting("POST", &path, body.as_ref(), &mut notes)
                {
                    Ok(document) => {
                        notes.extend(answer_notes(document.as_ref()));
                        Ok(outcome_word(action.verb, document.as_ref()))
                    }
                    Err(err) => Err(refused_of(err)),
                };
                results.push(RunResult {
                    run_id: planned.run.run_id.clone(),
                    result,
                });
            }
            ActionFeed::Done {
                id,
                results,
                notes,
                undo: None,
            }
        }
    }
}

/// The word a Run's act answer says it did: the verb's past tense, or
/// `unchanged` when a hold-family answer says nothing changed.
fn outcome_word(verb: Verb, document: Option<&Value>) -> String {
    match document.and_then(|document| document["changed"].as_bool()) {
        Some(false) => format!("unchanged (already {})", verb.past()),
        _ => verb.past().to_string(),
    }
}

/// The sentences an act answer carries for the operator: what still parks
/// the calls, a qualifier, the hold-family reasons.
fn answer_notes(document: Option<&Value>) -> Vec<String> {
    let Some(document) = document else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    for key in ["still_parked", "qualifier"] {
        if let Some(text) = document[key].as_str() {
            notes.push(text.to_string());
        }
    }
    if let Some(reasons) = document["reasons"].as_array() {
        notes.extend(reasons.iter().filter_map(Value::as_str).map(str::to_string));
    }
    notes
}

/// A label edit on one Run: it acts at once (`PATCH /v0/runs/{id}/labels`)
/// and comes back with the edit that undoes it.
fn label_edit(client: &HostClient, action: &Action) -> ActionFeed {
    let id = action.id;
    let (Target::Runs(runs), Payload::Labels { set, remove }) = (&action.target, &action.payload)
    else {
        return ActionFeed::Failed {
            id,
            refused: no_run(),
        };
    };
    let Some(run) = runs.first() else {
        return ActionFeed::Failed {
            id,
            refused: no_run(),
        };
    };
    let mut notes = Vec::new();
    let answered = client.clone().bounded(ACT_BOUND).call_collecting(
        "PATCH",
        &format!("/v0/runs/{}/labels", segment(&run.run_id)),
        Some(&json!({"set": set, "remove": remove})),
        &mut notes,
    );
    match answered {
        Ok(document) => {
            let document = document.unwrap_or(Value::Null);
            let prior = bound_labels(&document["prior_labels"]);
            let changed = document["changed"].as_bool().unwrap_or(true);
            ActionFeed::Done {
                id,
                results: vec![RunResult {
                    run_id: run.run_id.clone(),
                    result: Ok(if changed {
                        Verb::Labels.past().to_string()
                    } else {
                        "unchanged (the labels were already so)".to_string()
                    }),
                }],
                notes,
                undo: changed
                    .then(|| LabelUndo::of(&prior, set, remove).typed())
                    .flatten(),
            }
        }
        Err(err) => ActionFeed::Failed {
            id,
            refused: refused_of(err),
        },
    }
}

/// The bound labels of a label document's list, by key.
fn bound_labels(labels: &Value) -> BTreeMap<String, String> {
    serde_json::from_value::<Vec<hekma_engine::Label>>(labels.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|label| label.source == hekma_engine::LabelSource::Bound)
        .map(|label| (label.key, label.value))
        .collect()
}

/// The Runs whose id ends in `suffix`: the host's lookup when one runs and
/// serves it, else (locally) the engine's own, read-only.
fn resolve(connector: &Connector, suffix: &str) -> Result<(Vec<String>, bool), String> {
    if let Ok(client) = connector.client(false) {
        if features(&client).iter().any(|f| f == "runs-resolve") {
            let found = client
                .clone()
                .planning(PLAN_BOUND)
                .call(
                    "GET",
                    &format!("/v0/runs/resolve?suffix={}", segment(suffix)),
                    None,
                )
                .map_err(|err| refused_of(err).message)?
                .and_then(|document| {
                    serde_json::from_value::<hekma_engine::RunSuffixMatches>(document).ok()
                })
                .ok_or_else(|| "the host sent no matches".to_string())?;
            return Ok((found.matches, found.truncated));
        }
    }
    let Some(root) = connector.root() else {
        return Err(
            "the remote host does not look Run ids up by their end (it lists no runs-resolve)"
                .to_string(),
        );
    };
    let engine = hekma_engine::Engine::open_read_only(Some(root.clone()))
        .map_err(|err| format!("the state directory could not be read: {err}"))?;
    let found = engine
        .blocking()
        .resolve_run_suffix(suffix)
        .map_err(|err| err.to_string())?;
    Ok((found.matches, found.truncated))
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;
