//! Wire dispositions (story 23-4, FR-56, spine AD-25 / AD-26 / AD-27).
//!
//! An Operator or Host holds, releases, reroutes or rejects a Run's model
//! calls at the shared Metering Proxy. Each verb sets or clears exactly its
//! own reason in `run_dispositions`; the snapshot folds the reasons over a
//! Run's ancestor chain and the proxy acts on the strongest (reject >
//! hold > reroute > pass). Breach reasons stay latch-derived and clear only
//! through a re-arm.
//!
//! A verb needs a Run whose calls reach the proxy (a wire path, a Lease or an
//! active Run Key, the test the sweep uses): one that reaches it by none of
//! them (a self-reported agent's Run whose Run Key was revoked, or an
//! `observed` Run known only from its telemetry, where the Lease it holds
//! does not count, being only a heartbeat) is refused naming why, and so is
//! an ended Run.

use super::ops::{self, RunChanges};
use super::{RunError, RunId, RunLifecycleVerb, RunRecord, RunStatus};
use crate::ports::RunRecords as _;

use crate::store::SqliteStore;

/// One disposition verb.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DispositionVerb {
    /// Park the Run's calls until released.
    Hold,
    /// Clear the hold.
    Release,
    /// Refuse the Run's calls (cleared only by the Run ending).
    Reject,
    /// Send the Run's calls to `binding/route`, or back (`None`).
    Reroute(Option<String>),
}

impl DispositionVerb {
    /// The verb's name (`hold`, `release`, `reject`, `reroute`).
    pub fn as_str(&self) -> &'static str {
        match self {
            DispositionVerb::Hold => "hold",
            DispositionVerb::Release => "release",
            DispositionVerb::Reject => "reject",
            DispositionVerb::Reroute(_) => "reroute",
        }
    }
}

/// What a disposition verb did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispositionOutcome {
    /// The Run.
    pub run_id: RunId,
    /// Whether anything changed (setting a set reason, or clearing an
    /// absent one, changes nothing).
    pub changed: bool,
    /// The verb reasons standing afterwards (`hold`, `reject`, `reroute`).
    pub reasons: Vec<String>,
    /// After a release: why the Run's calls are parked all the same (its
    /// agent is paused, a budget `pause` holds them, or a Run above it is
    /// held) and what lifts it. `None` when the release freed them, and for
    /// every other verb.
    pub still_parked: Option<String>,
    /// For a Run with no wire path of its own: what the verb acts on (the
    /// calls made through the metering proxy with its Run Key, not calls
    /// sent straight to a provider), or, for a release or a reroute off
    /// where nothing reaches the proxy now, that nothing does. For a
    /// reroute off on any Run, also that a Run above is still set to send
    /// its calls to a route. `None` for a Run with a wire path when no Run
    /// above reroutes it.
    pub qualifier: Option<String>,
}

/// Whether a Run's own model calls can reach the metering proxy, so a verb
/// there can act on one: the test the sweep and [`hold_beneath`] use
/// ([`crate::ports::RunRecords::reaches_proxy`]: a wire path, a Lease or an
/// active Run Key). An `observed` Run is the exception: the Lease it holds
/// is its telemetry's heartbeat, and a hold would park nothing of it, so
/// only a wire path or an active Run Key counts (an endpoint announce's
/// Run, before its first call, has a Run Key).
fn reaches_proxy(store: &SqliteStore, record: &RunRecord) -> Result<bool, RunError> {
    use super::ControlDepth;
    if record.control_depth != ControlDepth::Observed {
        return Ok(store.reaches_proxy(&record.run_id)?);
    }
    Ok(record.wire_path || has_run_key(store, record, true)?)
}

/// The instance a lifecycle `verb` acts on for `record`, or the per-Run
/// refusal ([`super::verbs::run_verb_target`]), told whether the Run's own
/// calls, or those of a Run beneath it, reach the metering proxy
/// ([`reaches_proxy_below`], what a hold acts on) so a Run with no wire path
/// is refused with the true reason. Read only where it matters: not for a Run
/// with a wire path, an ended Run, or one that owns the process the verb acts
/// on.
pub(crate) fn lifecycle_target(
    store: &SqliteStore,
    verb: RunLifecycleVerb,
    record: &RunRecord,
) -> Result<String, RunError> {
    let owns_process = record.process_owner
        && super::verbs::verb_cell(verb.table_row(), record.control_depth, record.wire_path)
            .available;
    let reaches = !record.wire_path
        && !record.is_ended()
        && !owns_process
        && reaches_proxy_below(store, record)?;
    super::verbs::run_verb_target(verb, record, reaches)
}

/// Whether the Run holds a Run Key: an active one, or (`active` false) any.
fn has_run_key(store: &SqliteStore, record: &RunRecord, active: bool) -> Result<bool, RunError> {
    use crate::domain::credential::TokenClass;
    let tokens = if active {
        store.active_tokens(&record.run_id)?
    } else {
        store.run_tokens(&record.run_id)?
    };
    Ok(tokens.iter().any(|token| token.class == TokenClass::RunKey))
}

/// Whether the Run, or any open Run beneath it, can send a call through the
/// proxy: what a hold, a reject or a reroute can act on, since each applies
/// to every open Run beneath its Run ([`hold_beneath`] walks the same Runs).
fn reaches_proxy_below(store: &SqliteStore, record: &RunRecord) -> Result<bool, RunError> {
    if reaches_proxy(store, record)? {
        return Ok(true);
    }
    // One read over the Runs beneath (the same walk, capped at the nesting
    // depth), however many there are: it runs inside the writer job.
    Ok(store.any_open_descendant_reaches_proxy(&record.run_id)?)
}

/// Whether `verb` starts parking, refusing or steering calls, so it needs a
/// call to act on. A release, and a reroute off, only clear what is stored:
/// the key that reached the proxy can be revoked while calls stay parked
/// there, and the Operator must still be able to free them.
fn needs_reach(verb: &DispositionVerb) -> bool {
    !matches!(
        verb,
        DispositionVerb::Release | DispositionVerb::Reroute(None)
    )
}

/// The verb × depth gate: a Run the proxy can act on, for the verbs that
/// start acting (see [`needs_reach`]). An ended Run is refused for every
/// verb; a Run that, with every Run beneath it, reaches the proxy by no wire
/// path, no Lease and no active Run Key is refused naming why. The Lease an
/// `observed` Run holds does not count: it is only a heartbeat, which no
/// call goes through.
fn gate(store: &SqliteStore, record: &RunRecord, verb: &DispositionVerb) -> Result<(), RunError> {
    use super::ControlDepth;
    if record.is_ended() {
        return Err(RunError::RunEnded {
            run_id: record.run_id.as_str().to_string(),
        });
    }
    if !needs_reach(verb) || reaches_proxy_below(store, record)? {
        return Ok(());
    }
    let way_out = if record.process_owner {
        // An agent's own Run: its launch issues the Run Key. Until then a
        // pause is a stopgap for a hold or a reroute; a stop ends the Run,
        // so for a reject it is the replacement, not a stopgap.
        let typed = verb.as_str();
        let again =
            format!("{typed} it once the agent has a Run Key again (a relaunch issues one)");
        match record.instance.as_deref() {
            Some(agent) if matches!(verb, DispositionVerb::Reject) => format!(
                "{again}, or stop the agent instead (`hekma agent stop {agent}`), which ends \
                 the Run"
            ),
            Some(agent) => {
                format!("{again}, or pause the agent meanwhile (`hekma agent pause {agent}`)")
            }
            None => again,
        }
    } else {
        "open the Run with a Run Key (`hekma run open --print-key`), or act on a Run that \
         reaches the proxy"
            .to_string()
    };
    let why = if has_run_key(store, record, false)? {
        "its Run Key was revoked"
    } else if record.control_depth == ControlDepth::Observed {
        "an observed Run is known only from its telemetry and holds no Run Key"
    } else {
        "it was opened without a Run Key"
    };
    // An observed Run does hold a Lease (its telemetry's, or its endpoint
    // announce's): a heartbeat, which no call goes through.
    let lacks = if record.control_depth == ControlDepth::Observed {
        "it has no wire path and no active Run Key, and any Lease an observed Run holds is only \
         a heartbeat"
    } else {
        "it has no wire path, no Lease and no active Run Key"
    };
    Err(RunError::VerbUnavailable {
        run_id: record.run_id.as_str().to_string(),
        verb: verb.as_str().to_string(),
        depth: record.control_depth.display_with_wire(record.wire_path),
        reason: format!(
            "none of its model calls can reach the metering proxy, so there is nothing to {} \
             ({lacks}: {why}; nor do those of any Run beneath it) - {way_out}",
            verb.as_str()
        ),
    })
}

/// What the Operator is told about a Run with no wire path of its own: the
/// verb acts on the calls made through the metering proxy with its Run Key
/// (or one beneath it), never on calls its agent sends straight to its
/// provider (the reach of a self-reported agent is only ever conditional).
/// For a release or a reroute off where nothing reaches the proxy now, that
/// nothing does, and whether calls made later with a new Run Key are held:
/// they are while a hold still stands on this Run or on a Run above it, as
/// the verb leaves it (`planned`: the verb has not acted yet, so a `release`
/// is counted as having deleted this Run's own hold). A `reroute` off on any
/// Run also says a Run above is still set to send its calls to a route (the
/// proxy uses the nearest). `None` for a Run with a wire path otherwise.
fn qualifier(
    store: &SqliteStore,
    record: &RunRecord,
    verb: &DispositionVerb,
    planned: bool,
) -> Result<Option<String>, RunError> {
    let reach = reach_qualifier(store, record, verb, planned)?;
    // A reroute off clears only this Run's own reroute: one above it still
    // steers its calls, whatever the Run's reach.
    let above = if *verb == DispositionVerb::Reroute(None) {
        reroute_above(store, record)?
    } else {
        None
    };
    Ok(match (reach, above) {
        (Some(reach), Some(above)) => Some(format!("{reach}. {above}")),
        (reach, above) => reach.or(above),
    })
}

/// The part of [`qualifier`] about what the Run reaches the proxy by.
fn reach_qualifier(
    store: &SqliteStore,
    record: &RunRecord,
    verb: &DispositionVerb,
    planned: bool,
) -> Result<Option<String>, RunError> {
    if record.wire_path {
        return Ok(None);
    }
    if !needs_reach(verb) && !reaches_proxy_below(store, record)? {
        use super::ControlDepth;
        let observed = record.control_depth == ControlDepth::Observed;
        // An observed Run holds a Lease (its telemetry's, or its endpoint
        // announce's): a heartbeat, which no call goes through.
        let reaches = if observed {
            "this Run reaches the metering proxy by no wire path or active Run Key now, nor does \
             any Run beneath it (the Lease an observed Run holds is only a heartbeat)"
        } else {
            "this Run reaches the metering proxy by no wire path, Lease or active Run Key now, \
             nor does any Run beneath it"
        };
        // A parked call came through a Run Key since revoked: this Run's own
        // only if it ever held one (token rows are never deleted).
        let parked = if has_run_key(store, record, false)? {
            format!(
                "Any call still parked there was made with a Run Key since revoked, and is \
                 refused (`401 hekma_credential_revoked`) once released; {}",
                new_key_calls(store, record, verb, planned)?
            )
        } else {
            "This Run never held a Run Key, so no call of its own is parked there; a call a Run \
             beneath it made with a Run Key since revoked is refused (`401 \
             hekma_credential_revoked`) once released"
                .to_string()
        };
        return Ok(Some(format!(
            "{reaches}: the {} clears what was stored. {parked}",
            verb.as_str()
        )));
    }
    Ok(Some(format!(
        "this Run has no wire path: the {} acts on the calls made through the metering proxy \
         with its Run Key (or the Run Key of a Run beneath it); calls sent straight to a \
         provider are not affected",
        verb.as_str()
    )))
}

/// What parks calls made later with a new Run Key on `record`, for the
/// qualifier: every hold or pause that stands after the verb, each with the
/// command that lifts it, or that none does. A hold on the Run itself stands
/// unless the verb is the `release` that deletes it; a hold on a Run above
/// it, and a paused agent's Run in the chain or hosting the Run, stand
/// whatever the verb does. A budget `pause` is not named here: a release's
/// `still_parked` says that.
fn new_key_calls(
    store: &SqliteStore,
    record: &RunRecord,
    verb: &DispositionVerb,
    planned: bool,
) -> Result<String, RunError> {
    let id = record.run_id.as_str();
    let resume = |run: &RunRecord| match run.instance.as_deref() {
        Some(agent) => format!("`hekma agent resume {agent}`"),
        None => "a resume of the agent".to_string(),
    };
    let mut parks: Vec<String> = Vec::new();
    let own_hold = store
        .run_disposition_reasons(&record.run_id)?
        .iter()
        .any(|reason| reason == "hold")
        && !(planned && *verb == DispositionVerb::Release);
    if own_hold {
        parks.push(format!(
            "the hold on this Run (lifted by `hekma release {id}`)"
        ));
    }
    let mut paused: Vec<RunRecord> = Vec::new();
    if record.process_owner && record.status == RunStatus::Held {
        parks.push(format!(
            "the pause of the agent that hosts this Run (lifted by {})",
            resume(record)
        ));
        paused.push(record.clone());
    }
    for holder in super::verbs::holders_above(store, record)? {
        let above = holder.run.run_id.as_str();
        if holder.held {
            parks.push(format!(
                "the hold on Run `{above}` above it (lifted by `hekma release {above}`)"
            ));
        }
        if holder.paused {
            parks.push(format!(
                "the pause of the agent that hosts Run `{above}` above it (lifted by {})",
                resume(&holder.run)
            ));
            paused.push(holder.run);
        }
    }
    // The proxy reads the agent's own Run whatever the chain between: a Run
    // inside a paused agent is parked too.
    if let Some(owner) = record
        .instance
        .as_deref()
        .and_then(|instance| crate::domain::InstanceName::new(instance).ok())
        .map(|instance| store.open_process_run(&instance))
        .transpose()?
        .flatten()
    {
        if owner.status == RunStatus::Held && !paused.iter().any(|run| run.run_id == owner.run_id) {
            parks.push(format!(
                "the pause of the agent that hosts it (lifted by {})",
                resume(&owner)
            ));
        }
    }
    Ok(match parks.split_last() {
        None => "no Operator hold or agent pause stands on it or above it, so none parks calls made later \
                 with a new Run Key"
            .to_string(),
        Some((only, [])) => {
            format!("calls made later with a new Run Key are held too, by {only}")
        }
        Some((last, rest)) => format!(
            "calls made later with a new Run Key are held too, by {} and {last}",
            rest.join(", ")
        ),
    })
}

/// The nearest Run above `record` that reroutes it, read as the proxy does
/// (the nearest reroute up the open chain wins), and the way to clear it.
fn reroute_above(store: &SqliteStore, record: &RunRecord) -> Result<Option<String>, RunError> {
    for ancestor in store.run_chain(&record.run_id)?.into_iter().skip(1) {
        if ancestor.is_ended() {
            break;
        }
        let route = store
            .run_disposition_reasons(&ancestor.run_id)?
            .into_iter()
            .find_map(|reason| reason.strip_prefix("reroute ").map(str::to_string));
        if let Some(route) = route {
            let above = ancestor.run_id.as_str();
            return Ok(Some(format!(
                "A Run above it is set to send its calls to a route: Run `{above}` is set to send \
                 them to `{route}` (`hekma reroute {above} --off` clears that)"
            )));
        }
    }
    Ok(None)
}

/// The qualifier `verb` would carry on `run_id` as the state stands now,
/// read-only and with planned semantics (the verb's own act already done: a
/// release has deleted the Run's own hold), without the refusals
/// [`plan`] answers. A set re-words each row with it once every Run has
/// acted, so a row whose re-plan would be refused (a Run still held from
/// above) is still worded from what holds it now. An ended Run is refused
/// `RunEnded`.
pub(crate) fn planned_qualifier(
    store: &SqliteStore,
    run_id: &RunId,
    verb: &DispositionVerb,
) -> Result<Option<String>, RunError> {
    let record = store
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    // Runs are never deleted: one another client closed since its act has
    // nothing left to say, so the caller keeps what its own act answered.
    if record.is_ended() {
        return Err(RunError::RunEnded {
            run_id: run_id.as_str().to_string(),
        });
    }
    qualifier(store, &record, verb, true)
}

/// Whether `verb` would act on `run_id`, read-only: the refusal the act
/// would answer: an ended Run, calls that cannot reach the proxy, a
/// `release` of a Run held only by a Run above it, a reroute to a route
/// that does not exist or that would take a held key off its origin. The
/// `--dry-run` planner; an act can still meet a race. Answers the Run's row
/// and the qualifier the act would carry.
pub(crate) fn plan(
    store: &SqliteStore,
    run_id: &RunId,
    verb: &DispositionVerb,
) -> Result<(RunRecord, Option<String>), RunError> {
    plan_with(store, run_id, verb, false)
}

/// [`plan`] for a Run whose holder the same set lifts first: a `release` is
/// not refused for the Run above it that holds it, since that Run is
/// released before this one acts. Every other refusal stands.
pub(crate) fn plan_lifted(
    store: &SqliteStore,
    run_id: &RunId,
    verb: &DispositionVerb,
) -> Result<(RunRecord, Option<String>), RunError> {
    plan_with(store, run_id, verb, true)
}

fn plan_with(
    store: &SqliteStore,
    run_id: &RunId,
    verb: &DispositionVerb,
    lifted: bool,
) -> Result<(RunRecord, Option<String>), RunError> {
    let record = store
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    gate(store, &record, verb)?;
    if *verb == DispositionVerb::Release
        && !lifted
        && !record.process_owner
        && record.status == RunStatus::Held
        && !store
            .run_disposition_reasons(run_id)?
            .iter()
            .any(|reason| reason == "hold")
    {
        if let Some(ancestor) = super::verbs::held_ancestor(store, &record)? {
            return Err(super::verbs::held_by_parent(
                &record,
                Some(&ancestor),
                verb.as_str(),
            ));
        }
    }
    if let DispositionVerb::Reroute(Some(route)) = verb {
        check_route(store, &record, route)?;
    }
    let qualifier = qualifier(store, &record, verb, true)?;
    Ok((record, qualifier))
}

/// [`plan`] for a reroute ON before its route is chosen: the Run's own
/// refusals (ended, nothing reaches the proxy) and the qualifier, without the
/// route check the act makes once it names one. The live views' availability
/// and dry run of `reroute` (since 0.13.0).
pub(crate) fn plan_reroute_unrouted(
    store: &SqliteStore,
    run_id: &RunId,
) -> Result<(RunRecord, Option<String>), RunError> {
    let verb = DispositionVerb::Reroute(Some(String::new()));
    let record = store
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    gate(store, &record, &verb)?;
    let qualifier = qualifier(store, &record, &verb, true)?;
    Ok((record, qualifier))
}

/// The route a reroute names, checked: it exists, and a Run under custody
/// is not taken off its key's origin.
fn check_route(store: &SqliteStore, record: &RunRecord, route: &str) -> Result<(), RunError> {
    let target = store
        .reroute_target(route)?
        .ok_or_else(|| RunError::Invalid {
            field: "route".to_string(),
            reason: format!(
                "no route `{route}`: name one as <binding>/<route> (`hekma binding route add`)"
            ),
        })?;
    check_route_key(store, record, &target)
}

/// The reroute key rule (T3.10, R2.6): a route with its own custodied key
/// uses it; otherwise a Run under custody may be rerouted only to the
/// origin its key is pinned to — a custodied key never leaves its origin.
fn check_route_key(
    store: &SqliteStore,
    record: &RunRecord,
    target: &super::snapshot::RerouteTarget,
) -> Result<(), RunError> {
    if target.custodied_key.is_some() {
        return Ok(());
    }
    let mut custody = None;
    for run in store.run_chain(&record.run_id)? {
        if let Some(row) = store
            .run_custody(&run.run_id)?
            .filter(|row| row.state == "on")
        {
            custody = row.origin;
            break;
        }
    }
    let Some(origin) = custody else {
        return Ok(());
    };
    if crate::domain::custody::origins_equal(&target.upstream, &origin) {
        return Ok(());
    }
    Err(RunError::Invalid {
        field: "route".to_string(),
        reason: format!(
            "this Run's provider key is held for {origin}, and route `{}/{}` goes elsewhere; \
             give the route its own key (`hekma binding route add … --custodied-key \
             secret:NAME`) or pick a route on the same origin",
            target.binding, target.route
        ),
    })
}

/// The writer job for an Operator's or Host's `stop` or `drain` of a Run that
/// owns no process: its calls are rejected and it ends with the verb's cause
/// ([`RunLifecycleVerb::end_cause`]), both or neither. Every refusal comes
/// before the first write: `pause` and `resume` end nothing, an ended Run and
/// a Run the verb does not act on are refused as the plan refuses them, and a
/// process-owning Run is its agent's to stop.
pub(crate) fn end_for_verb(
    store: &SqliteStore,
    run_id: &RunId,
    verb: RunLifecycleVerb,
    set_by: &str,
    at: &str,
) -> Result<RunChanges, RunError> {
    let cause = verb.end_cause().ok_or_else(|| RunError::Invalid {
        field: "verb".to_string(),
        reason: format!("`{}` ends no Run", verb.as_str()),
    })?;
    let record = store
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    if super::verbs::disposition_for(verb, &record).is_none() {
        let instance = lifecycle_target(store, verb, &record)?;
        return Err(RunError::OwnsProcess {
            run_id: run_id.as_str().to_string(),
            instance,
        });
    }
    let (_, mut changes) = apply(store, run_id, &DispositionVerb::Reject, set_by, at)?;
    changes.extend(ops::end(store, run_id, cause, at)?);
    Ok(changes)
}

/// The writer job for one verb on one Run (see the module docs). Holding
/// a Run that owns no process flips it to `held`; releasing it flips it
/// back to `active` (unless a Run above it is still held).
///
/// A hold applies to every Run beneath its Run, so it cascades as an
/// agent's pause does (`parent-paused`): every open `active` or `silent`
/// Run beneath that owns no process is set `held`, and the sweep never
/// takes one. A release cascades back (`parent-resumed`) to every `held`
/// Run beneath that nothing else holds (a hold of its own, or a Run above
/// it still held), and the freed Runs restart their idle window from the
/// release.
pub(crate) fn apply(
    store: &SqliteStore,
    run_id: &RunId,
    verb: &DispositionVerb,
    set_by: &str,
    at: &str,
) -> Result<(DispositionOutcome, RunChanges), RunError> {
    let mut changes = RunChanges::default();
    let record = store
        .run_record(run_id)?
        .ok_or_else(|| RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })?;
    gate(store, &record, verb)?;
    // A release may free the Run and the Runs beneath it: read which are
    // parked or held now, so only they restart their idle window.
    let lifted = if *verb == DispositionVerb::Release {
        super::lease::parked_from(store, run_id)?
    } else {
        Vec::new()
    };
    let before = store.run_dispositions(run_id)?;
    let has = |reason: &str| before.iter().any(|row| row.reason == reason);
    // A release of a Run held by nothing now: only its status moves.
    let mut stale = false;
    let (changed, cause) = match verb {
        DispositionVerb::Hold => {
            store.put_disposition(run_id, "hold", None, set_by, at)?;
            (!has("hold"), "hold".to_string())
        }
        DispositionVerb::Release => {
            let released = store.delete_disposition(run_id, "hold")?;
            if released {
                (true, "release".to_string())
            } else if !record.process_owner && record.status == RunStatus::Held {
                // `held` with no `hold` reason of its own: either an
                // ancestor really is held (then there is nothing here to
                // release, and answering success would leave the Run `held`
                // under a note that says its calls were released: refused as
                // a child with no wire path is, naming that ancestor), or
                // nothing above holds it any more (a hold it was opened
                // under was released after) and it leaves `held` now.
                if let Some(ancestor) = super::verbs::held_ancestor(store, &record)? {
                    return Err(super::verbs::held_by_parent(
                        &record,
                        Some(&ancestor),
                        verb.as_str(),
                    ));
                }
                stale = true;
                (true, "release".to_string())
            } else {
                (false, "release".to_string())
            }
        }
        DispositionVerb::Reject => {
            store.put_disposition(run_id, "reject", None, set_by, at)?;
            (!has("reject"), "reject".to_string())
        }
        DispositionVerb::Reroute(Some(route)) => {
            check_route(store, &record, route)?;
            let same = before
                .iter()
                .any(|row| row.reason == "reroute" && row.route.as_deref() == Some(route));
            store.put_disposition(run_id, "reroute", Some(route), set_by, at)?;
            (!same, format!("reroute {route}"))
        }
        DispositionVerb::Reroute(None) => (
            store.delete_disposition(run_id, "reroute")?,
            "reroute off".to_string(),
        ),
    };
    if changed {
        let mut current = store.run_record(run_id)?.expect("read above");
        // A Run that owns no process takes `held` from the hold reason; a
        // process-owning Run's status is its lifecycle's.
        let next = match verb {
            DispositionVerb::Hold if !current.process_owner => match current.status {
                RunStatus::Active | RunStatus::Silent => Some(RunStatus::Held),
                _ => None,
            },
            DispositionVerb::Release if !current.process_owner => {
                let free = current.status == RunStatus::Held
                    && super::verbs::held_ancestor(store, &current)?.is_none();
                free.then_some(RunStatus::Active)
            }
            _ => None,
        };
        if let Some(status) = next {
            let anomalies = current.anomalies.clone();
            if let Some(moved) = ops::move_to(
                store,
                &mut changes,
                current.clone(),
                status,
                anomalies,
                Some(format!("{cause} by {set_by}")),
                at,
            )? {
                current = moved;
            }
        }
        current.updated_at = at.to_string();
        store.save_run(&current)?;
        // No reason changed on a stale release: the status event is the one.
        if !stale {
            ops::note_disposition(
                store,
                &mut changes,
                &current,
                format!("{cause} by {set_by}"),
            )?;
        }
        match verb {
            DispositionVerb::Hold => hold_beneath(store, &mut changes, run_id, at)?,
            DispositionVerb::Release => {
                ops::free_held_below(store, &mut changes, run_id, at)?;
                super::lease::restart_idle(store, &lifted, at)?;
            }
            _ => {}
        }
    }
    let reasons = store
        .run_dispositions(run_id)?
        .into_iter()
        .map(|row| match row.route {
            Some(route) => format!("{} {route}", row.reason),
            None => row.reason,
        })
        .collect();
    Ok((
        DispositionOutcome {
            run_id: run_id.clone(),
            changed,
            reasons,
            still_parked: None,
            qualifier: qualifier(store, &record, verb, false)?,
        },
        changes,
    ))
}

/// A new hold on `run_id` holds the open Runs already beneath it whose
/// calls it can park: those that own no process and can send a call
/// through the metering proxy ([`crate::ports::RunRecords::reaches_proxy`],
/// the same test the sweep's parked read uses, so a Run labelled `held` is
/// exactly a Run the sweep spares). A Run that can never reach the proxy
/// (no wire path, no Lease, no Run Key) keeps its status and is swept as
/// usual. A child opened later under a `held` parent starts `held` (a child
/// of a Run the hold left `active` starts `active`, its calls parked all the
/// same).
fn hold_beneath(
    store: &SqliteStore,
    changes: &mut RunChanges,
    run_id: &RunId,
    at: &str,
) -> Result<(), RunError> {
    for child in store.open_descendant_runs(run_id)? {
        if child.process_owner
            || !matches!(child.status, RunStatus::Active | RunStatus::Silent)
            || !store.reaches_proxy(&child.run_id)?
        {
            continue;
        }
        let anomalies = child.anomalies.clone();
        ops::move_to(
            store,
            changes,
            child,
            RunStatus::Held,
            anomalies,
            Some("parent-paused".to_string()),
            at,
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "dispositions_tests.rs"]
mod tests;
