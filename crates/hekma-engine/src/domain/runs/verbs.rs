//! The verb × Control Depth table (PRD FR-49, story 21-2).
//!
//! Each verb behaves per Control Depth as FR-49's table states: a cell that
//! *fails fast* returns an error naming the depth, a *qualified* cell
//! succeeds with a visible qualifier (the FR-7 honesty rule). [`verb_cell`]
//! transcribes the table once, in the domain core, so every verb consults the
//! same data. The `supervised (no wire)` column is FR-49's ruling: wire-only
//! cells fail fast naming the Metering Source, except hold, release, reroute
//! and reject, which (Islam, 2026-12-09) act on any Run whose calls reach the
//! proxy, a Run Key or a Lease included.
//!
//! [`VerbCell::available`] says whether the engine delivers the cell today.
//! Later stories flip cells as they build each verb at each depth; the
//! conformance fixture (`hekma-conformance/fixtures/verb-depth.json`) pins
//! the table and probes every available cell against a live engine.

use serde::{Deserialize, Serialize};

use super::ControlDepth;
use crate::domain::budget::BreachAction;

/// Whether a Run at `(depth, wire_path)` can EXECUTE `action` today
/// (story 21-3, one source of truth with the verb × depth table):
///
/// * `warn` always executes (it only signals);
/// * `pause` / `stop` are process actions — the supervised depth only
///   (below it they need wire hold/reject, story 23.4);
/// * `block` fences the shared Metering Proxy — any depth with a wire path
///   (story 23-1; a Run with no wire path cannot; FR-49).
///
/// A resolved action that cannot execute falls back to `warn` with the
/// `depth-fallback` Anomaly (FR-60); it takes effect when the Run's depth
/// allows it again.
pub(crate) fn action_executable(
    depth: ControlDepth,
    wire_path: bool,
    action: BreachAction,
) -> bool {
    match action {
        BreachAction::Warn => true,
        // Story 23-4: at a depth with a wire path a `pause` holds the
        // Run's calls and a `stop` refuses them (latched until re-arm).
        BreachAction::Pause | BreachAction::Stop => depth == ControlDepth::Supervised || wire_path,
        // Story 23-1: the shared proxy fences every Run with a wire path,
        // at any depth (the snapshot's disposition over the ancestor
        // chain) — `block` needs no process.
        BreachAction::Block => wire_path,
    }
}

/// A verb row of the FR-49 table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunVerb {
    /// Listing and usage.
    ListUsage,
    /// `logs`.
    Logs,
    /// Budgets and the `warn` Breach Action.
    BudgetsWarn,
    /// `pause` / `resume`.
    PauseResume,
    /// `stop`.
    Stop,
    /// `send` and `attach`.
    SendAttach,
    /// hold / release / reroute / reject.
    HoldReleaseRerouteReject,
    /// The `pause` / `stop` / `block` Breach Actions.
    BreachActionPauseStopBlock,
}

/// Every verb row, in table order.
pub const RUN_VERBS: [RunVerb; 8] = [
    RunVerb::ListUsage,
    RunVerb::Logs,
    RunVerb::BudgetsWarn,
    RunVerb::PauseResume,
    RunVerb::Stop,
    RunVerb::SendAttach,
    RunVerb::HoldReleaseRerouteReject,
    RunVerb::BreachActionPauseStopBlock,
];

impl RunVerb {
    /// The stable wire form.
    pub fn as_str(&self) -> &'static str {
        match self {
            RunVerb::ListUsage => "list-usage",
            RunVerb::Logs => "logs",
            RunVerb::BudgetsWarn => "budgets-warn",
            RunVerb::PauseResume => "pause-resume",
            RunVerb::Stop => "stop",
            RunVerb::SendAttach => "send-attach",
            RunVerb::HoldReleaseRerouteReject => "hold-release-reroute-reject",
            RunVerb::BreachActionPauseStopBlock => "breach-action-pause-stop-block",
        }
    }
}

/// How a verb behaves at a depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CellBehavior {
    /// Does what it says.
    Honored,
    /// Succeeds with a visible qualifier.
    Qualified,
    /// Returns an error naming the depth (or the Metering Source).
    FailsFast,
    /// Refused at configuration (a Breach Action set directly).
    Refused,
}

impl CellBehavior {
    /// The stable wire form.
    pub fn as_str(&self) -> &'static str {
        match self {
            CellBehavior::Honored => "honored",
            CellBehavior::Qualified => "qualified",
            CellBehavior::FailsFast => "fails-fast",
            CellBehavior::Refused => "refused",
        }
    }
}

/// One cell of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerbCell {
    /// What FR-49 says the verb does here.
    pub behavior: CellBehavior,
    /// Whether the engine delivers the cell today.
    pub available: bool,
    /// FR-49's wording for the cell.
    pub note: &'static str,
}

const fn cell(behavior: CellBehavior, available: bool, note: &'static str) -> VerbCell {
    VerbCell {
        behavior,
        available,
        note,
    }
}

/// The cell for `verb` at `depth` (`wire_path` matters only at
/// `supervised`, where `false` is the `supervised (no wire)` column).
pub fn verb_cell(verb: RunVerb, depth: ControlDepth, wire_path: bool) -> VerbCell {
    use CellBehavior::{FailsFast, Honored, Qualified, Refused};
    let no_wire = depth == ControlDepth::Supervised && !wire_path;
    match (verb, depth) {
        (RunVerb::ListUsage, ControlDepth::Observed) => {
            cell(Honored, false, "from its telemetry, estimated")
        }
        (RunVerb::ListUsage, ControlDepth::Wire) => cell(Honored, false, "per-call records"),
        (RunVerb::ListUsage, ControlDepth::Announced) => cell(Honored, true, "per-call records"),
        (RunVerb::ListUsage, ControlDepth::Supervised) => {
            cell(Honored, true, "per-call records and process state")
        }

        (RunVerb::Logs, ControlDepth::Observed) => cell(FailsFast, false, "fails fast"),
        (RunVerb::Logs, ControlDepth::Wire | ControlDepth::Announced) => {
            cell(Honored, false, "per-call records")
        }
        (RunVerb::Logs, ControlDepth::Supervised) => {
            cell(Honored, true, "process output and per-call records")
        }

        (RunVerb::BudgetsWarn, ControlDepth::Observed) => {
            cell(Honored, false, "from its telemetry")
        }
        (RunVerb::BudgetsWarn, ControlDepth::Wire) => cell(Honored, false, "honored"),
        (RunVerb::BudgetsWarn, ControlDepth::Announced | ControlDepth::Supervised) => {
            cell(Honored, true, "honored")
        }

        (RunVerb::PauseResume, ControlDepth::Observed) => cell(FailsFast, false, "fails fast"),
        (RunVerb::PauseResume, ControlDepth::Wire | ControlDepth::Announced) => cell(
            Qualified,
            true,
            "qualified: holds / releases the Run's calls",
        ),
        (RunVerb::PauseResume, ControlDepth::Supervised) => cell(
            Honored,
            true,
            "Adapter pause; a wire hold only as the FR-7 amendment allows",
        ),

        (RunVerb::Stop, ControlDepth::Observed) => cell(FailsFast, false, "fails fast"),
        (RunVerb::Stop, ControlDepth::Wire) => cell(
            Qualified,
            true,
            "qualified: rejects further calls, the process keeps running",
        ),
        (RunVerb::Stop, ControlDepth::Announced) => cell(
            Qualified,
            true,
            "qualified: rejects further calls and ends the Lease",
        ),
        (RunVerb::Stop, ControlDepth::Supervised) => cell(Honored, true, "process stop"),

        (RunVerb::SendAttach, ControlDepth::Supervised) => cell(
            Honored,
            true,
            "per the Adapter's Capability Declaration; a child Run fails fast",
        ),
        (RunVerb::SendAttach, _) => cell(FailsFast, false, "fails fast"),

        (RunVerb::HoldReleaseRerouteReject, ControlDepth::Observed) => cell(
            FailsFast,
            false,
            "hold, reject and reroute --via fail fast, unless an endpoint announce gave it a \
             Run Key; release and reroute --off only clear what is stored",
        ),
        (RunVerb::HoldReleaseRerouteReject, _) if !wire_path => cell(
            Qualified,
            true,
            "qualified: acts on the calls made through the proxy with its Run Key (or a \
             Lease), not on calls sent straight to a provider; hold, reject and reroute --via \
             are refused where nothing reaches the proxy",
        ),
        (RunVerb::HoldReleaseRerouteReject, _) => cell(Honored, true, "honored"),

        (RunVerb::BreachActionPauseStopBlock, ControlDepth::Observed) => cell(
            Refused,
            false,
            "set directly: refused at configuration; from a Policy: the fallback to warn",
        ),
        (RunVerb::BreachActionPauseStopBlock, ControlDepth::Supervised) if no_wire => cell(
            Honored,
            true,
            "pause and stop as the verbs above, latched; block refused at configuration",
        ),
        (RunVerb::BreachActionPauseStopBlock, ControlDepth::Supervised) => {
            cell(Honored, true, "as the verbs above, latched")
        }
        (RunVerb::BreachActionPauseStopBlock, ControlDepth::Announced) if !wire_path => cell(
            Refused,
            true,
            "set directly with no wire path: refused at configuration, naming the Metering \
             Source",
        ),
        (RunVerb::BreachActionPauseStopBlock, _) => cell(
            Honored,
            true,
            "as the verbs above (block as reject), latched until the ceiling is raised or reset",
        ),
    }
}

/// A lifecycle verb addressed to a Run (story 21-6, PRD FR-50): mapped to
/// the instance verb on a process-owning Run, answered from the verb ×
/// depth table on any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunLifecycleVerb {
    /// `stop`.
    Stop,
    /// `pause`.
    Pause,
    /// `resume`.
    Resume,
    /// `drain` (pause, a bounded wait, then stop).
    Drain,
}

impl RunLifecycleVerb {
    /// Every verb.
    pub const ALL: [RunLifecycleVerb; 4] = [
        RunLifecycleVerb::Stop,
        RunLifecycleVerb::Pause,
        RunLifecycleVerb::Resume,
        RunLifecycleVerb::Drain,
    ];

    /// The stable wire form.
    pub fn as_str(&self) -> &'static str {
        match self {
            RunLifecycleVerb::Stop => "stop",
            RunLifecycleVerb::Pause => "pause",
            RunLifecycleVerb::Resume => "resume",
            RunLifecycleVerb::Drain => "drain",
        }
    }

    /// Parse the wire form.
    pub fn from_wire(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|verb| verb.as_str() == raw)
    }

    /// The end cause the verb records on a Run that owns no process:
    /// `stopped` or `drained`. `None` for `pause` and `resume`, which end
    /// nothing. A process-owning Run records its agent's transition cause.
    pub fn end_cause(&self) -> Option<&'static str> {
        match self {
            RunLifecycleVerb::Stop => Some("stopped"),
            RunLifecycleVerb::Drain => Some("drained"),
            RunLifecycleVerb::Pause | RunLifecycleVerb::Resume => None,
        }
    }

    /// The FR-49 table row the verb is answered from (a drain ends in a
    /// stop, so it is served where `stop` is).
    pub fn table_row(&self) -> RunVerb {
        match self {
            RunLifecycleVerb::Stop | RunLifecycleVerb::Drain => RunVerb::Stop,
            RunLifecycleVerb::Pause | RunLifecycleVerb::Resume => RunVerb::PauseResume,
        }
    }
}

/// Whether `verb` acts on `record`, and on which instance (story 21-6):
/// `Ok(instance)` when the Run owns its instance's supervised process and
/// the table serves the cell (the instance verb then runs with today's
/// semantics); otherwise the per-Run refusal — an ended Run, a child held by
/// its parent (`resume`), or the cell's own refusal naming the depth (or
/// the Metering Source). No cell is flipped here: a child Run's lifecycle
/// verbs act on its calls, which arrive with wire hold.
/// The disposition verb a lifecycle verb maps to on a Run that owns no
/// process and has a wire path (story 23-4): `pause` holds its calls,
/// `resume` releases them, `stop` and `drain` reject them (and end the
/// Run). `None` on any other Run (a process-owning Run keeps its
/// instance's own verb).
pub fn disposition_for(
    verb: RunLifecycleVerb,
    record: &super::RunRecord,
) -> Option<super::dispositions::DispositionVerb> {
    use super::dispositions::DispositionVerb;
    if record.process_owner
        || record.is_ended()
        || !record.wire_path
        || !matches!(
            record.control_depth,
            ControlDepth::Wire | ControlDepth::Announced
        )
    {
        return None;
    }
    Some(match verb {
        RunLifecycleVerb::Pause => DispositionVerb::Hold,
        RunLifecycleVerb::Resume => DispositionVerb::Release,
        RunLifecycleVerb::Stop | RunLifecycleVerb::Drain => DispositionVerb::Reject,
    })
}

/// The nearest ancestor of `record` that really holds it: one with its OWN
/// `hold` disposition, or a process-owning Run that is `held` (its process is
/// paused). An ancestor that is `held` only by the cascade (`parent-paused`
/// from something higher) or because it was opened under a hold is skipped:
/// naming it would send the Operator to an ancestor that cannot be released
/// either, and the walk goes on to the one that holds it. `None` when nothing
/// above the Run holds it, so a `held` Run is then holding only itself (a
/// hold it was opened under has since been released) and releases for real.
/// Past an ancestor that has ended, only a paused agent still counts (the
/// ruling of 2026-12-05: an agent's pause holds every Run the agent
/// started, even when a Run between has ended; its pause cascade sets them
/// `held` through ended Runs too). A `hold` row on an ended Run, or above
/// one, no longer holds anything beneath it, as the snapshot's chain and
/// the sweep's parked read (`PARKED_RUNS_SQL`) agree. A Run's end now ends
/// the Runs beneath it, so only state an earlier version wrote has an open
/// Run beneath an ended one.
pub(crate) fn held_ancestor<S: crate::ports::RunRecords + ?Sized>(
    store: &S,
    record: &super::RunRecord,
) -> Result<Option<super::RunRecord>, crate::ports::StoreError> {
    Ok(holders_above(store, record)?
        .into_iter()
        .next()
        .map(|holder| holder.run))
}

/// A Run above another that parks the calls beneath it: why, so each can be
/// named with its own way out.
pub(crate) struct Holder {
    pub run: super::RunRecord,
    /// A process-owning Run that is `held`: its agent is paused.
    pub paused: bool,
    /// The Run's own `hold` disposition stands.
    pub held: bool,
}

/// Every ancestor of `record` that holds it, nearest first, by the walk
/// [`held_ancestor`] describes (which answers the first of them): an
/// ancestor's own `hold` counts up to an ended Run, a paused agent's Run
/// counts through one. One ancestor can be both.
pub(crate) fn holders_above<S: crate::ports::RunRecords + ?Sized>(
    store: &S,
    record: &super::RunRecord,
) -> Result<Vec<Holder>, crate::ports::StoreError> {
    let mut past_ended = false;
    let mut holders = Vec::new();
    for ancestor in store.run_chain(&record.run_id)?.into_iter().skip(1) {
        if ancestor.is_ended() {
            past_ended = true;
            continue;
        }
        let paused = ancestor.process_owner && ancestor.status == super::RunStatus::Held;
        let held = !past_ended
            && store
                .run_disposition_reasons(&ancestor.run_id)?
                .iter()
                .any(|reason| reason == "hold");
        if paused || held {
            holders.push(Holder {
                run: ancestor,
                paused,
                held,
            });
        }
    }
    Ok(holders)
}

/// The refusal of `verb` (`resume` or `release`) on a child Run that is
/// `held` only because an ancestor is held (`parent-paused`): nothing of its
/// own to release, so it names that ancestor (story 21-6's shape, for a
/// child with or without a wire path). `ancestor` is `None` where the caller
/// cannot read the chain (a child with no wire path, planned from its row
/// alone): the refusal then names its parent.
pub(crate) fn held_by_parent(
    record: &super::RunRecord,
    ancestor: Option<&super::RunRecord>,
    verb: &str,
) -> super::RunError {
    let (who, paused, remedy) = match ancestor {
        Some(ancestor) => {
            let relation = if record.parent_run_id.as_ref() == Some(&ancestor.run_id) {
                "parent"
            } else {
                "ancestor"
            };
            let named = format!("{relation} Run `{}`", ancestor.run_id);
            // A paused agent's Run: resume the agent. Any other ancestor
            // here holds a `hold` of its own (a running agent's Run can be
            // held too, and resuming its agent would do nothing): release
            // it.
            if ancestor.process_owner && ancestor.status == super::RunStatus::Held {
                let remedy = match ancestor.instance.as_deref() {
                    Some(instance) => {
                        format!("resume the agent that hosts it (`hekma agent resume {instance}`)")
                    }
                    None => "resume the agent that hosts it".to_string(),
                };
                (named, "paused", remedy)
            } else {
                // Its own hold: release it.
                (
                    named,
                    "held",
                    format!("release it (`hekma release {}`)", ancestor.run_id.as_str()),
                )
            }
        }
        None => (
            record
                .parent_run_id
                .as_ref()
                .map(|parent| format!("parent Run `{parent}`"))
                .unwrap_or_else(|| "parent Run".to_string()),
            "paused",
            record
                .instance
                .as_deref()
                .map(|instance| {
                    format!("resume the agent that hosts it (`hekma agent resume {instance}`)")
                })
                .unwrap_or_else(|| "resume its parent".to_string()),
        ),
    };
    super::RunError::VerbUnavailable {
        run_id: record.run_id.as_str().to_string(),
        verb: verb.to_string(),
        depth: record.control_depth.display_with_wire(record.wire_path),
        reason: format!(
            "it is held because its {who} is {paused} (parent-paused), and it holds nothing of \
             its own to {verb} — {remedy}"
        ),
    }
}

/// `a` or `an` for the word that follows (`an observed`, `a wire`).
fn article_for(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

/// The instance `verb` acts on for `record`, or the per-Run refusal.
/// `reaches_proxy` says whether the Run's own model calls can reach the
/// metering proxy ([`super::dispositions::lifecycle_target`] reads it: a
/// wire path, a Lease or an active Run Key, an `observed` Run's heartbeat
/// Lease not counting), or a Run beneath it does. It matters only for a Run
/// with no wire path: the refusal then names the hold-family command that
/// acts on the calls made with its Run Key (or a Run Key beneath it), or says
/// nothing reaches the proxy.
pub(crate) fn run_verb_target(
    verb: RunLifecycleVerb,
    record: &super::RunRecord,
    reaches_proxy: bool,
) -> Result<String, super::RunError> {
    let run_id = record.run_id.as_str().to_string();
    if record.is_ended() {
        return Err(super::RunError::RunEnded { run_id });
    }
    let depth = record.control_depth.display_with_wire(record.wire_path);
    let cell = verb_cell(verb.table_row(), record.control_depth, record.wire_path);
    if record.process_owner && cell.available {
        return record
            .instance
            .clone()
            .ok_or_else(|| super::RunError::Invalid {
                field: "run".to_string(),
                reason: format!("Run `{run_id}` owns a process but names no agent"),
            });
    }
    let host = record
        .instance
        .as_deref()
        .map(|instance| {
            format!(
                "the agent that hosts it (`hekma agent {} {instance}`)",
                verb.as_str()
            )
        })
        .unwrap_or_else(|| "the agent that hosts it".to_string());
    // A held Run that owns no process reaches here only after the engine
    // routes have refused a resume under an ancestor that really holds it
    // ([`held_ancestor`], [`held_by_parent`]), so nothing above holds it: it
    // holds itself (`hekma hold`), or carries a hold whose way to the proxy is
    // gone. Either way `hekma release` frees it, and a release is never refused
    // for reach.
    if verb == RunLifecycleVerb::Resume
        && record.status == super::RunStatus::Held
        && !record.process_owner
        && !record.wire_path
        && !reaches_proxy
    {
        return Err(super::RunError::VerbUnavailable {
            run_id: run_id.clone(),
            verb: verb.as_str().to_string(),
            depth,
            reason: format!(
                "it is held and nothing above it holds it (nothing reaches the proxy now: no \
                 wire path, no active Run Key, and none beneath it) — release it with `hekma release {run_id}`, or end the Run with \
                 `hekma run close {run_id}`"
            ),
        });
    }
    let own_verb = match verb {
        RunLifecycleVerb::Stop | RunLifecycleVerb::Drain => "stop",
        RunLifecycleVerb::Pause => "pause",
        RunLifecycleVerb::Resume => "resume",
    };
    // The reason the verb cannot act on this Run's calls. A Run with a wire
    // path that reaches here shares its hosting agent's process. A Run with
    // no wire path whose calls still reach the proxy through its Run Key (or
    // a Lease) is not served by the lifecycle verbs, but the hold family
    // acts on those calls: say so and name the counterpart. The hint says Run
    // Key because a non-observed Run with no wire path and a Lease, and no key,
    // is not reachable through any shipped surface (a Lease comes with a Run
    // Key, or a wire path). Only a Run whose calls reach the proxy by no way
    // at all, nor do those of any Run beneath it (an observed Run reports from
    // its own telemetry, a revoked key, no key), has nothing to hold or refuse.
    let reason = if record.wire_path {
        format!(
            "on {} {depth} Run, {} acts on its model calls ({}), but this Run shares the \
             process of the agent that hosts it, so the verb acts on that agent — {own_verb} \
             {host}, or end the Run with `hekma run close {run_id}`",
            article_for(&depth),
            verb.as_str(),
            cell.note,
        )
    } else if reaches_proxy {
        let (act, counterpart) = match verb {
            RunLifecycleVerb::Pause => ("hold", "hekma hold"),
            RunLifecycleVerb::Resume => ("release", "hekma release"),
            RunLifecycleVerb::Stop | RunLifecycleVerb::Drain => ("reject", "hekma reject"),
        };
        let kept = match verb {
            RunLifecycleVerb::Stop | RunLifecycleVerb::Drain => " (a reject does not end the Run)",
            RunLifecycleVerb::Pause | RunLifecycleVerb::Resume => "",
        };
        format!(
            "on {} {depth} Run, {} acts on a Run's model calls only for a Run with a wire \
             path, and this Run has none — {act} the calls made through the metering proxy \
             with its Run Key (or the Run Key of a Run beneath it) using `{counterpart} \
             {run_id}`{kept}, {own_verb} {host}, or end the Run with `hekma run close \
             {run_id}`",
            article_for(&depth),
            verb.as_str(),
        )
    } else {
        format!(
            "on {} {depth} Run, {} acts on its model calls ({}), but none of its model calls \
             pass through Hekma's metering proxy, so there is nothing to hold or refuse — \
             {own_verb} {host}, or end the Run with `hekma run close {run_id}`",
            article_for(&depth),
            verb.as_str(),
            cell.note,
        )
    };
    Err(super::RunError::VerbUnavailable {
        run_id,
        verb: verb.as_str().to_string(),
        depth,
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_has_a_note_and_the_supervised_column_is_delivered() {
        for verb in RUN_VERBS {
            for depth in ControlDepth::ALL {
                for wire in [true, false] {
                    assert!(!verb_cell(verb, depth, wire).note.is_empty());
                }
            }
            if verb != RunVerb::HoldReleaseRerouteReject {
                assert!(
                    verb_cell(verb, ControlDepth::Supervised, true).available,
                    "{}",
                    verb.as_str()
                );
            }
        }
    }

    #[test]
    fn a_run_with_no_wire_path_is_held_where_its_key_or_lease_reaches_the_proxy() {
        // Cites int-ryzd95#ac5
        for depth in [ControlDepth::Announced, ControlDepth::Supervised] {
            let cell = verb_cell(RunVerb::HoldReleaseRerouteReject, depth, false);
            assert_eq!(cell.behavior, CellBehavior::Qualified, "{depth:?}");
            assert!(cell.available, "{depth:?}");
            assert!(
                cell.note.contains("Run Key") && cell.note.contains("refused"),
                "{}",
                cell.note
            );
        }
        let observed = verb_cell(
            RunVerb::HoldReleaseRerouteReject,
            ControlDepth::Observed,
            false,
        );
        assert_eq!(observed.behavior, CellBehavior::FailsFast);
        assert_eq!(
            verb_cell(
                RunVerb::BreachActionPauseStopBlock,
                ControlDepth::Announced,
                false
            )
            .behavior,
            CellBehavior::Refused
        );
        assert!(
            verb_cell(
                RunVerb::BreachActionPauseStopBlock,
                ControlDepth::Announced,
                true
            )
            .available
        );
    }

    fn record(process_owner: bool, status: super::super::RunStatus) -> super::super::RunRecord {
        super::super::RunRecord {
            run_id: crate::domain::usage::RunId::from_wire("run_X"),
            control_depth: if process_owner {
                ControlDepth::Supervised
            } else {
                ControlDepth::Announced
            },
            wire_path: true,
            status,
            anomalies: Vec::new(),
            parent_run_id: (!process_owner)
                .then(|| crate::domain::usage::RunId::from_wire("run_P")),
            instance: Some("agent".to_string()),
            process_owner,
            end_cause: None,
            created_at: "t".to_string(),
            updated_at: "t".to_string(),
            ended_at: None,
        }
    }

    #[test]
    fn a_run_verb_maps_to_its_instance_or_answers_its_cell_per_run() {
        use super::super::RunStatus;
        for verb in RunLifecycleVerb::ALL {
            assert_eq!(RunLifecycleVerb::from_wire(verb.as_str()), Some(verb));
            // The process-owning Run: the instance's own verb.
            assert_eq!(
                run_verb_target(verb, &record(true, RunStatus::Active), false).unwrap(),
                "agent"
            );
            // An ended Run: `run-ended`.
            assert_eq!(
                run_verb_target(verb, &record(true, RunStatus::Ended), false)
                    .unwrap_err()
                    .code(),
                "run-ended"
            );
            // A child: refused per Run, naming its depth and the calls.
            let err = run_verb_target(verb, &record(false, RunStatus::Active), false).unwrap_err();
            assert_eq!(err.code(), "verb-unavailable");
            let text = err.to_string();
            assert!(
                text.contains("an announced Run") && text.contains("model calls"),
                "{text}"
            );
            assert!(!text.contains("until wire hold"), "{text}");
            assert!(text.contains("hekma run close run_X"), "{text}");
        }
        assert_eq!(RunLifecycleVerb::from_wire("start"), None);
        assert_eq!(RunLifecycleVerb::Drain.table_row(), RunVerb::Stop);
        // A held Run with no wire path that nothing above holds (the engine
        // routes ruled out an ancestor first) is released by its own `release`.
        let mut held = record(false, RunStatus::Held);
        held.wire_path = false;
        let err = run_verb_target(RunLifecycleVerb::Resume, &held, false)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("`hekma release run_X`") && !err.contains("parent-paused"),
            "{err}"
        );
        // A process-owning Run without an agent is a typed refusal.
        let mut orphan = record(true, RunStatus::Active);
        orphan.instance = None;
        assert_eq!(
            run_verb_target(RunLifecycleVerb::Stop, &orphan, false)
                .unwrap_err()
                .code(),
            "invalid-request"
        );
        assert!(run_verb_target(
            RunLifecycleVerb::Stop,
            &{
                let mut child = record(false, RunStatus::Active);
                child.instance = None;
                child
            },
            false
        )
        .unwrap_err()
        .to_string()
        .contains("the agent that hosts it"));
    }

    fn child(id: &str, parent: Option<&str>) -> super::super::RunRecord {
        super::super::RunRecord {
            run_id: super::super::RunId::from_wire(id),
            control_depth: ControlDepth::Announced,
            wire_path: true,
            status: super::super::RunStatus::Held,
            anomalies: Vec::new(),
            parent_run_id: parent.map(super::super::RunId::from_wire),
            instance: None,
            process_owner: false,
            end_cause: None,
            created_at: "t".into(),
            updated_at: "t".into(),
            ended_at: None,
        }
    }

    #[test]
    fn the_held_by_parent_refusal_names_the_verb_asked_and_the_ancestor() {
        // Cites int-cag008#ac6.
        let kid = child("run_KID", Some("run_TOP"));
        let mut owner = child("run_TOP", None);
        owner.process_owner = true;
        owner.instance = Some("coder".to_string());
        let wire_top = child("run_TOP", None);
        for verb in ["resume", "release"] {
            // A paused agent above: resume the agent.
            let text = held_by_parent(&kid, Some(&owner), verb).to_string();
            assert!(
                text.starts_with(&format!("`{verb}` on Run `run_KID` is refused"))
                    && text.contains("parent Run `run_TOP` is paused (parent-paused)")
                    && text.contains(&format!("nothing of its own to {verb}"))
                    && text.contains("hekma agent resume coder"),
                "{text}"
            );
            // A held wire Run above: release it.
            let text = held_by_parent(&kid, Some(&wire_top), verb).to_string();
            assert!(
                text.contains("parent Run `run_TOP` is held")
                    && text.contains("hekma release run_TOP"),
                "{text}"
            );
            // A running agent's Run that an Operator holds: release it,
            // since resuming a running agent would do nothing.
            let mut held_owner = owner.clone();
            held_owner.status = super::super::RunStatus::Active;
            let text = held_by_parent(&kid, Some(&held_owner), verb).to_string();
            assert!(
                text.contains("parent Run `run_TOP` is held")
                    && text.contains("hekma release run_TOP")
                    && !text.contains("agent resume"),
                "{text}"
            );
            // Not the direct parent: an ancestor.
            let grandkid = child("run_GRAND", Some("run_KID"));
            let text = held_by_parent(&grandkid, Some(&wire_top), verb).to_string();
            assert!(text.contains("ancestor Run `run_TOP`"), "{text}");
            // No chain to read (a child with no wire path): its parent.
            let text = held_by_parent(&kid, None, verb).to_string();
            assert!(
                text.contains("parent Run `run_TOP` is paused (parent-paused)"),
                "{text}"
            );
        }
    }

    // Cites int-q6gcv0#ac1
    // Cites int-q6gcv0#ac2
    #[test]
    fn a_verb_on_a_run_with_no_wire_path_says_what_acts_on_its_calls_only_when_something_does() {
        let mut keyed = record(false, super::super::RunStatus::Active);
        keyed.wire_path = false;
        for (verb, counterpart) in [
            (RunLifecycleVerb::Pause, "`hekma hold run_X`"),
            (RunLifecycleVerb::Resume, "`hekma release run_X`"),
            (RunLifecycleVerb::Stop, "`hekma reject run_X`"),
            (RunLifecycleVerb::Drain, "`hekma reject run_X`"),
        ] {
            // Where its calls reach the proxy by its Run Key: the verb is
            // refused, and the refusal names what acts on those calls.
            let text = run_verb_target(verb, &keyed, true).unwrap_err().to_string();
            assert!(text.contains(counterpart), "{text}");
            assert!(
                text.contains("only for a Run with a wire path")
                    && text.contains("with its Run Key")
                    && text.contains("hekma run close run_X"),
                "{text}"
            );
            assert!(
                !text.contains("none of its model calls") && !text.contains("nothing to hold"),
                "{text}"
            );
            assert_eq!(
                text.contains("does not end the Run"),
                matches!(verb, RunLifecycleVerb::Stop | RunLifecycleVerb::Drain),
                "{text}"
            );
            // Held by `hekma hold`, it is not held by its parent: `release`
            // frees it, whether or not its calls still reach the proxy.
            if verb == RunLifecycleVerb::Resume {
                let mut held = keyed.clone();
                held.status = super::super::RunStatus::Held;
                let text = run_verb_target(verb, &held, true).unwrap_err().to_string();
                assert!(
                    text.contains("`hekma release run_X`") && !text.contains("parent-paused"),
                    "{text}"
                );
                let text = run_verb_target(verb, &held, false).unwrap_err().to_string();
                assert!(
                    text.contains("`hekma release run_X`") && !text.contains("parent-paused"),
                    "{text}"
                );
            }
            // Where they reach it by no way at all: nothing to hold or refuse.
            let text = run_verb_target(verb, &keyed, false)
                .unwrap_err()
                .to_string();
            assert!(text.contains("nothing to hold or refuse"), "{text}");
            assert!(
                !text.contains("hekma hold") && !text.contains("hekma reject"),
                "{text}"
            );
        }
    }

    #[test]
    fn a_verb_on_an_observed_run_is_refused_with_a_reason_that_is_true_now() {
        let mut observed = record(false, super::super::RunStatus::Active);
        observed.control_depth = ControlDepth::Observed;
        observed.wire_path = false;
        for verb in RunLifecycleVerb::ALL {
            let text = run_verb_target(verb, &observed, false)
                .unwrap_err()
                .to_string();
            assert!(text.contains("on an observed Run"), "{text}");
            assert!(!text.contains("a observed"), "{text}");
            assert!(
                !text.contains("until wire hold") && !text.contains("lands"),
                "{text}"
            );
            assert!(text.contains("nothing to hold or refuse"), "{text}");
            assert!(text.contains("hekma run close run_X"), "{text}");
        }
        assert_eq!(article_for("observed"), "an");
        assert_eq!(article_for("announced"), "an");
        assert_eq!(article_for("wire"), "a");
        assert_eq!(article_for("supervised"), "a");
    }

    #[test]
    fn wire_forms_are_kebab_case() {
        assert_eq!(
            serde_json::to_string(&RunVerb::BreachActionPauseStopBlock).unwrap(),
            "\"breach-action-pause-stop-block\""
        );
        for verb in RUN_VERBS {
            assert_eq!(
                serde_json::to_string(&verb).unwrap(),
                format!("\"{}\"", verb.as_str())
            );
        }
        for behavior in [
            CellBehavior::Honored,
            CellBehavior::Qualified,
            CellBehavior::FailsFast,
            CellBehavior::Refused,
        ] {
            assert_eq!(
                serde_json::to_string(&behavior).unwrap(),
                format!("\"{}\"", behavior.as_str())
            );
        }
    }
}
