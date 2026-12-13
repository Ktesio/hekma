//! `hekma why <agent|run> [--json]` (plan 3.3): why an agent or a Run is in
//! its state, and the command that undoes it.
//!
//! The CLI narrates [`hekma_engine::Engine::explain`] and computes nothing:
//! which limit a breach crossed and the config key that sets it, where the
//! limit came from, which verbs the planner would accept and the command
//! for each, all come from the engine (the thin-frontend rule). A read-only
//! read, like `hekma ps`: no host is started (bar the older-schema case every
//! read shares) and nothing is written.
//!
//! The target is a Run id, the end of one (short Run ids), or an agent's
//! name; a registered agent's name wins over a suffix.
//!
//! Exit codes: `3` no such agent or Run, `2` a malformed name or an
//! ambiguous suffix, `1` a store failure, `0` otherwise.

use serde::Serialize;

use hekma_engine::{ExplainSubject, Explanation, RunError};

use super::agent::open_read_only_engine;
use crate::cli::run::{looks_like_run_id, run_error_class};
use crate::error::RunNotFound;
use crate::ui;
use crate::ui::palette::{paint, Role, Stream};

/// The `--json` document's schema version (D12).
pub(crate) const WHY_SCHEMA_VERSION: u32 = 1;

/// The `--json` document: the engine's explanation under a schema version.
#[derive(Serialize)]
struct WhyDocument<'a> {
    schema_version: u32,
    #[serde(flatten)]
    explanation: &'a Explanation,
}

/// The width of the row labels (`WHY`, `LIMIT`, `NOT NOW`).
const LABEL_WIDTH: usize = 8;

/// `hekma why <agent|run> [--json]`.
pub fn run(target: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let typed = target;
    let target = if looks_like_run_id(typed) {
        typed.to_string()
    } else {
        super::run_ref::agent_or_run(typed)?.unwrap_or_else(|| typed.to_string())
    };
    // An argument that could be the end of a Run id, but names no Run and
    // no agent, is not found either way: say both.
    let could_be_suffix =
        !looks_like_run_id(typed) && super::run_ref::suffix_shape(typed).is_some();
    let engine = open_read_only_engine()?;
    let explanation = engine
        .blocking()
        .explain(&target)
        .map_err(|err| match err {
            RunError::InstanceNotFound { .. } | RunError::Invalid { .. } if could_be_suffix => {
                RunNotFound {
                    message: format!(
                        "no agent is named `{typed}` and no Run id ends in it. List the agents \
                         with `hekma agent list`, the Runs with `hekma ps --all`"
                    ),
                }
                .into()
            }
            other => run_error_class(&other, other.to_string()),
        })?;
    if json {
        let document = WhyDocument {
            schema_version: WHY_SCHEMA_VERSION,
            explanation: &explanation,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    for line in narrate(&explanation) {
        println!("{line}");
    }
    Ok(())
}

/// One labelled row: the label dim and padded, then the text.
fn row(label: &str, text: impl std::fmt::Display) -> String {
    format!(
        "{}{text}",
        paint(
            Role::Quiet,
            format!("{label:<LABEL_WIDTH$}"),
            Stream::Stdout
        )
    )
}

/// The explanation as lines: the headline, then WHY (one row per cause, with
/// the LIMIT a breach crossed), SINCE, NEXT (what would act now) and NOT NOW
/// (what the planner refuses, with its reason).
fn narrate(explanation: &Explanation) -> Vec<String> {
    let mut lines = Vec::new();
    let mut headline = format!(
        "{} is {}",
        ui::skill_name(&explanation.target),
        ui::status_label(&explanation.state)
    );
    if let (ExplainSubject::Agent, Some(run_id)) = (explanation.subject, &explanation.run_id) {
        headline.push_str(&paint(
            Role::Quiet,
            format!(" · its open Run {run_id}"),
            Stream::Stdout,
        ));
    }
    lines.push(headline);
    lines.push(String::new());
    if explanation.causes.is_empty() {
        lines.push(row(
            "WHY",
            "nothing holds it: no breach, hold, pause, failure or end is recorded",
        ));
    }
    for (index, cause) in explanation.causes.iter().enumerate() {
        let label = if index == 0 { "WHY" } else { "" };
        let mut text = format!("{}: {}", cause.kind, cause.detail);
        if let Some(since) = &cause.since {
            text.push_str(&paint(
                Role::Quiet,
                format!(" · since {since}"),
                Stream::Stdout,
            ));
        }
        lines.push(row(label, text));
        if let Some(key) = &cause.config_key {
            let mut limit = ui::skill_name(key);
            if let Some(source) = &cause.source {
                limit.push_str(&format!(" · set by {source}"));
            }
            lines.push(row("LIMIT", limit));
        }
    }
    if let Some(since) = &explanation.since {
        lines.push(row("SINCE", since));
    }
    let width = explanation
        .remedies
        .iter()
        .map(|remedy| remedy.action.chars().count())
        .max()
        .unwrap_or(0);
    let mut next_label = "NEXT";
    let mut not_now_label = "NOT NOW";
    for remedy in &explanation.remedies {
        let action = format!("{:<width$}  ", remedy.action);
        if remedy.available {
            lines.push(row(
                next_label,
                format!(
                    "{action}{}",
                    paint(Role::Handle, &remedy.command, Stream::Stdout)
                ),
            ));
            next_label = "";
        } else {
            let reason = remedy
                .reason
                .as_deref()
                .map(|reason| format!("  ({reason})"))
                .unwrap_or_default();
            lines.push(row(
                not_now_label,
                paint(
                    Role::Quiet,
                    format!("{action}{}{reason}", remedy.command),
                    Stream::Stdout,
                ),
            ));
            not_now_label = "";
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(lines: Vec<String>) -> String {
        lines
            .iter()
            .map(|line| console::strip_ansi_codes(line).into_owned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn explanation(json: serde_json::Value) -> Explanation {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_breach_names_its_limit_and_the_commands_that_undo_it() {
        let paused = explanation(serde_json::json!({
            "target": "pay-triage",
            "subject": "agent",
            "run_id": "run_01M9P8EDAA73KFNF7ZSTS3HSJ3",
            "state": "paused",
            "since": "2026-12-12T13:52:10Z",
            "causes": [{
                "kind": "breach",
                "detail": "the cumulative dollars limit was crossed; its breach action is pause",
                "config_key": "budget.dollars.cumulative",
                "source": "policy:default",
                "since": "2026-12-12T13:52:09Z"
            }],
            "remedies": [
                {"action": "raise", "command": "hekma policy change default --dollars-cumulative <amount>", "available": true},
                {"action": "resume", "command": "hekma agent resume pay-triage", "available": true},
                {"action": "release", "command": "hekma release run_01M9P8EDAA73KFNF7ZSTS3HSJ3", "available": false, "reason": "the Run owns a process"}
            ]
        }));
        assert_eq!(
            plain(narrate(&paused)),
            "pay-triage is paused · its open Run run_01M9P8EDAA73KFNF7ZSTS3HSJ3\n\
             \n\
             WHY     breach: the cumulative dollars limit was crossed; its breach action is pause · since 2026-12-12T13:52:09Z\n\
             LIMIT   budget.dollars.cumulative · set by policy:default\n\
             SINCE   2026-12-12T13:52:10Z\n\
             NEXT    raise    hekma policy change default --dollars-cumulative <amount>\n\
             \x20       resume   hekma agent resume pay-triage\n\
             NOT NOW release  hekma release run_01M9P8EDAA73KFNF7ZSTS3HSJ3  (the Run owns a process)"
        );
    }

    #[test]
    fn nothing_to_explain_says_so_and_several_causes_share_one_label() {
        let running = explanation(serde_json::json!({
            "target": "echo1", "subject": "agent", "state": "running",
            "causes": [], "remedies": []
        }));
        assert_eq!(
            plain(narrate(&running)),
            "echo1 is running\n\nWHY     nothing holds it: no breach, hold, pause, failure or end is recorded"
        );
        let held = explanation(serde_json::json!({
            "target": "run_01M9P8EDAA73KFNF7ZSTS3HSJ3", "subject": "run",
            "run_id": "run_01M9P8EDAA73KFNF7ZSTS3HSJ3", "state": "held",
            "causes": [
                {"kind": "hold", "detail": "an Operator hold parks its model calls at the metering proxy"},
                {"kind": "anomaly", "detail": "the `silent` anomaly is set on the Run"}
            ],
            "remedies": [
                {"action": "start", "command": "hekma agent start x", "available": false}
            ]
        }));
        let text = plain(narrate(&held));
        assert!(text.contains("\nWHY     hold: an Operator hold"), "{text}");
        assert!(
            text.contains("\n        anomaly: the `silent` anomaly"),
            "{text}"
        );
        assert!(
            text.ends_with("NOT NOW start  hekma agent start x"),
            "{text}"
        );
        assert!(!text.contains("its open Run"), "{text}");
    }

    #[test]
    fn the_document_flattens_the_explanation_under_its_schema_version() {
        let running = explanation(serde_json::json!({
            "target": "echo1", "subject": "agent", "state": "running",
            "causes": [], "remedies": []
        }));
        let document = serde_json::to_value(WhyDocument {
            schema_version: WHY_SCHEMA_VERSION,
            explanation: &running,
        })
        .unwrap();
        assert_eq!(document["schema_version"], 1);
        assert_eq!(document["target"], "echo1");
        assert_eq!(document["causes"], serde_json::json!([]));
    }
}
