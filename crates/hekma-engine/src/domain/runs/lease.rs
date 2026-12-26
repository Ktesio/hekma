//! Leases and the sweeper (story 23-2, FR-52, AD-25).
//!
//! An announced Run holds a **Lease**, renewed by a heartbeat or by any
//! call the proxy attributes to it. A wire Run (a binding's Run, a split, a
//! hint child, the unattributed Run) holds none: it goes `silent` after an
//! inactivity window. The sweeper marks expired or idle Runs `silent` and
//! ends a Run that stayed `silent` for the silent window (cause
//! `silent-window`; its tokens revoke through the run-ended path).
//!
//! A Run's end ends every Run beneath it, so the sweep leaves a Run alone
//! while one beneath it is in use, held or paused ([`kept_from_below`]).
//!
//! `silent` is a status, never an action: nothing is stopped, paused,
//! blocked or fenced by silence (NFR-9), and a renewed Run returns to
//! `active`. A process-owning Run is never swept — its process is its
//! heartbeat.
//!
//! Every time column here is second-precision RFC 3339 (the `updated_at`
//! format), so string order is time order.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::ops::{move_to, RunChanges};
use super::{Anomaly, RunId, RunRecord, RunStatus};
use crate::ports::{RunRecords, StoreError};

/// The Lease and window knobs (`EngineOptions::leases`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaseOptions {
    /// How long a heartbeat or an identified call extends a Lease.
    pub lease_secs: u64,
    /// How long a wire Run (no Lease) may go without traffic before it is
    /// marked `silent`.
    pub wire_inactivity_secs: u64,
    /// How long a Run may stay `silent` before it ends (`silent-window`).
    pub silent_window_secs: u64,
    /// How often the sweeper runs.
    pub sweep_interval_secs: u64,
}

/// The default Lease, in seconds.
pub const LEASE_SECS: u64 = 60;
/// The default inactivity window for a wire Run, in seconds.
pub const WIRE_INACTIVITY_SECS: u64 = 900;
/// The default silent window, in seconds.
pub const SILENT_WINDOW_SECS: u64 = 3_600;
/// The default sweep interval, in seconds.
pub const SWEEP_INTERVAL_SECS: u64 = 5;

/// The most Runs one sweep pass changes (the rest wait for the next tick).
pub(crate) const SWEEP_BATCH: usize = 500;

/// The smallest value the sweep's idle-to-silent or silent-to-end window
/// may be set to is the sweep interval itself (a shorter window could not
/// be told from the next tick); this is the largest, 30 days.
pub const SWEEP_WINDOW_MAX_SECS: u64 = 30 * 86_400;

/// Which Runs the inactivity pass reads (an Operator setting, `hekma run
/// sweep --scope`). A Run holding a Lease is always read by the Lease
/// pass, and a process-owning Run is never swept, under either scope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SweepScope {
    /// Only wire Runs (depth `wire`) with no Lease: a binding's Run, a
    /// split, a hint child, the unattributed Run. The default.
    #[default]
    Wire,
    /// Also the child Runs opened over the Control API that hold no Lease
    /// (depth `announced` or `observed`).
    WireAndChildren,
}

impl SweepScope {
    /// Every scope.
    pub const ALL: [SweepScope; 2] = [SweepScope::Wire, SweepScope::WireAndChildren];

    /// The stable wire form.
    pub fn as_str(&self) -> &'static str {
        match self {
            SweepScope::Wire => "wire",
            SweepScope::WireAndChildren => "wire-and-children",
        }
    }

    /// Parse the wire form.
    pub fn from_wire(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.as_str() == raw)
    }
}

/// The sweep settings an Operator stored (one row; no row means the
/// engine's own [`LeaseOptions`] and the default scope).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoredLeaseSettings {
    pub wire_inactivity_secs: u64,
    pub silent_window_secs: u64,
    pub sweep_scope: SweepScope,
    pub updated_at: String,
}

/// The sweep settings as the read surfaces show them (`hekma run sweep`,
/// `GET /v0/sweep`): what the NEXT sweep tick uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseSettings {
    /// Seconds a Run with no Lease may go without traffic before it is
    /// marked `silent`.
    pub wire_inactivity_secs: u64,
    /// Seconds a Run may stay `silent` before it ends (`silent-window`).
    pub silent_window_secs: u64,
    /// Which Runs the inactivity pass reads.
    pub sweep_scope: SweepScope,
    /// How often the sweeper runs, in seconds (not settable: the smallest
    /// a window may be).
    pub sweep_interval_secs: u64,
    /// When an Operator last changed them; absent while they are the
    /// defaults, never set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

impl LeaseSettings {
    /// The settings in force: the stored row over the engine's options.
    pub(crate) fn of(options: &LeaseOptions, stored: Option<&StoredLeaseSettings>) -> Self {
        let (effective, scope) = effective(options, stored);
        LeaseSettings {
            wire_inactivity_secs: effective.wire_inactivity_secs,
            silent_window_secs: effective.silent_window_secs,
            sweep_scope: scope,
            sweep_interval_secs: effective.sweep_interval_secs,
            updated_at: stored.map(|row| row.updated_at.clone()),
        }
    }
}

/// A change to the sweep settings: `None` leaves a setting as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseSettingsChange {
    /// The new idle-to-silent window, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_inactivity_secs: Option<u64>,
    /// The new silent-to-end window, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silent_window_secs: Option<u64>,
    /// The new scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep_scope: Option<SweepScope>,
}

/// Why a sweep-settings read or change failed.
#[derive(Debug, thiserror::Error)]
pub enum LeaseSettingsError {
    /// A window that makes no sense, or a change that sets nothing.
    #[error("{detail}")]
    Invalid {
        /// What was wrong.
        detail: String,
    },
    /// The store failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl LeaseSettingsError {
    /// The stable machine code (`invalid-sweep`, `store`).
    pub fn code(&self) -> &'static str {
        match self {
            LeaseSettingsError::Invalid { .. } => "invalid-sweep",
            LeaseSettingsError::Store(_) => "store",
        }
    }
}

impl LeaseSettingsChange {
    /// Refuse a change that names nothing, or a window outside
    /// `sweep_interval_secs..=`[`SWEEP_WINDOW_MAX_SECS`] (0, below the
    /// sweep interval, or absurdly large).
    pub fn validate(&self, sweep_interval_secs: u64) -> Result<(), LeaseSettingsError> {
        let invalid = |detail: String| Err(LeaseSettingsError::Invalid { detail });
        if self.wire_inactivity_secs.is_none()
            && self.silent_window_secs.is_none()
            && self.sweep_scope.is_none()
        {
            return invalid(
                "name a setting to change (the idle window, the silent window, the scope, or \
                 several)"
                    .to_string(),
            );
        }
        let floor = sweep_interval_secs.max(1);
        for (name, value) in [
            ("idle window", self.wire_inactivity_secs),
            ("silent window", self.silent_window_secs),
        ] {
            if let Some(secs) = value {
                if !(floor..=SWEEP_WINDOW_MAX_SECS).contains(&secs) {
                    return invalid(format!(
                        "the {name} must be between {floor} seconds (the sweep interval) and \
                         {SWEEP_WINDOW_MAX_SECS} seconds (30 days); got {secs}"
                    ));
                }
            }
        }
        Ok(())
    }

    /// The row this change writes over what is in force now.
    pub(crate) fn applied(
        &self,
        options: &LeaseOptions,
        stored: Option<&StoredLeaseSettings>,
        at: &str,
    ) -> StoredLeaseSettings {
        let (current, scope) = effective(options, stored);
        StoredLeaseSettings {
            wire_inactivity_secs: self
                .wire_inactivity_secs
                .unwrap_or(current.wire_inactivity_secs),
            silent_window_secs: self
                .silent_window_secs
                .unwrap_or(current.silent_window_secs),
            sweep_scope: self.sweep_scope.unwrap_or(scope),
            updated_at: at.to_string(),
        }
    }
}

/// The options and scope the NEXT sweep tick uses: the stored settings
/// over the engine's own options (the Lease length and the sweep interval
/// are never stored).
pub(crate) fn effective(
    options: &LeaseOptions,
    stored: Option<&StoredLeaseSettings>,
) -> (LeaseOptions, SweepScope) {
    match stored {
        Some(row) => (
            LeaseOptions {
                wire_inactivity_secs: row.wire_inactivity_secs,
                silent_window_secs: row.silent_window_secs,
                ..*options
            },
            row.sweep_scope,
        ),
        None => (*options, SweepScope::default()),
    }
}

/// The silent window a read surface shows: the stored setting, else the
/// engine's own `options` window (the one the sweeper falls back to).
pub(crate) fn silent_window_in_force<S: RunRecords + ?Sized>(
    store: &S,
    options: &LeaseOptions,
) -> Result<u64, StoreError> {
    Ok(store
        .lease_settings()?
        .map_or(options.silent_window_secs, |row| row.silent_window_secs))
}

/// When a `silent` Run will end (RFC 3339): the later of its silent
/// marking (`updated_at`) and its last activity, plus the silent window —
/// the same two times the end pass compares. `None` for a Run that is not
/// `silent`.
pub(crate) fn silent_ends_at(
    record: &RunRecord,
    last_activity_at: Option<&str>,
    silent_window_secs: u64,
) -> Option<String> {
    if record.status != RunStatus::Silent {
        return None;
    }
    let base = [Some(record.updated_at.as_str()), last_activity_at]
        .into_iter()
        .flatten()
        .filter_map(|raw| crate::time::parse_rfc3339(raw).map(|(secs, _)| secs))
        .max()?;
    Some(plus(base, silent_window_secs))
}

impl Default for LeaseOptions {
    fn default() -> Self {
        LeaseOptions {
            lease_secs: LEASE_SECS,
            wire_inactivity_secs: WIRE_INACTIVITY_SECS,
            silent_window_secs: SILENT_WINDOW_SECS,
            sweep_interval_secs: SWEEP_INTERVAL_SECS,
        }
    }
}

/// `at` plus `secs`, in the stored format.
pub(crate) fn plus(at_unix: u64, secs: u64) -> String {
    crate::time::format_rfc3339(at_unix.saturating_add(secs))
}

/// `at` minus `secs`, in the stored format.
fn minus(at_unix: u64, secs: u64) -> String {
    crate::time::format_rfc3339(at_unix.saturating_sub(secs))
}

/// Activity on a Run (story 23-2): an identified proxied call, a heartbeat
/// or an announce. Records `last_activity_at`, extends the Lease when the Run
/// holds one (or when `grant` asks for one — an announce, or a heartbeat on
/// a wire Run; an opened child's heartbeat is activity only), and returns a
/// `silent` Run to `active` (one `StatusChanged`). An ended Run is left
/// alone.
pub(crate) fn note_activity<S: RunRecords + ?Sized>(
    store: &S,
    changes: &mut RunChanges,
    run_id: &RunId,
    options: &LeaseOptions,
    now_unix: u64,
    grant: bool,
) -> Result<(), StoreError> {
    let Some(record) = store.run_record(run_id)? else {
        return Ok(());
    };
    if record.is_ended() {
        return Ok(());
    }
    let at = crate::time::format_rfc3339(now_unix);
    let (lease, _) = store.run_lease(run_id)?;
    if record.process_owner {
        // Supervision owns a process-owning Run's aliveness: activity only.
        return store.touch_run_activity(run_id, &at);
    }
    if lease.is_some() || grant {
        store.set_run_lease(run_id, Some(&plus(now_unix, options.lease_secs)), Some(&at))?;
    } else {
        store.touch_run_activity(run_id, &at)?;
    }
    if record.status == RunStatus::Silent {
        let anomalies = record.anomalies.clone();
        move_to(
            store,
            changes,
            record,
            RunStatus::Active,
            anomalies,
            Some("renewed".to_string()),
            &at,
        )?;
    }
    Ok(())
}

/// An identified proxied call on a Run (story 23-2): the wire move and the
/// activity note of [`note_wire_call`] and [`note_activity`] without a Lease
/// grant. Almost every call finds an `active` Run that needs only its
/// activity recorded and a held Lease extended, so that is ONE statement in
/// the store writer, which every call's record waits behind; a Run that
/// needs more (`silent`, `observed` under a Lease) or that the statement
/// does not match (ended, missing, or a row the code cannot read) takes the
/// full path, which moves it, leaves it alone, or refuses it as corrupt.
pub(crate) fn note_call_activity<S: RunRecords + ?Sized>(
    store: &S,
    changes: &mut RunChanges,
    run_id: &RunId,
    options: &LeaseOptions,
    now_unix: u64,
) -> Result<(), StoreError> {
    let at = crate::time::format_rfc3339(now_unix);
    let lease_until = plus(now_unix, options.lease_secs);
    if store.touch_wire_activity(run_id, &at, &lease_until)? {
        return Ok(());
    }
    note_wire_call(store, changes, run_id, now_unix)?;
    note_activity(store, changes, run_id, options, now_unix, false)
}

/// A proxied call on a Run that announced without traffic (story 23-2):
/// its first identified call gives it a wire path, so it moves `observed →
/// announced` (one `depth-changed`, id kept). Only a Run that holds a Lease
/// at `observed` — an endpoint announce — moves; a process-owning Run's
/// depth is supervision's.
pub(crate) fn note_wire_call<S: RunRecords + ?Sized>(
    store: &S,
    changes: &mut RunChanges,
    run_id: &RunId,
    now_unix: u64,
) -> Result<(), StoreError> {
    let Some(record) = store.run_record(run_id)? else {
        return Ok(());
    };
    if record.is_ended()
        || record.process_owner
        || record.control_depth != super::ControlDepth::Observed
        || store.run_lease(run_id)?.0.is_none()
    {
        return Ok(());
    }
    let at = crate::time::format_rfc3339(now_unix);
    changes.extend(super::ops::sync_depth(
        store,
        record,
        super::ControlDepth::Announced,
        true,
        &at,
    )?);
    Ok(())
}

/// The Lease term a lift renews a lapsed Lease for (the engine's
/// [`LeaseOptions::lease_secs`]): the writer's store carries it, set once
/// the engine knows its options; [`LEASE_SECS`] until then.
#[derive(Debug)]
pub(crate) struct LeaseTerm(std::sync::atomic::AtomicU64);

impl Default for LeaseTerm {
    fn default() -> Self {
        LeaseTerm(std::sync::atomic::AtomicU64::new(LEASE_SECS))
    }
}

impl LeaseTerm {
    /// The term, in seconds.
    pub(crate) fn get(&self) -> u64 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Set the term, in seconds.
    pub(crate) fn set(&self, secs: u64) {
        self.0.store(secs, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The open Runs beneath `root` that own no process and are parked or
/// `held` now: the Runs a lift there may free (read BEFORE the lift, so
/// [`restart_idle`] touches only Runs that really were parked). Empty, after
/// one indexed read, when nothing is open beneath `root`.
pub(crate) fn parked_below<S: RunRecords + ?Sized>(
    store: &S,
    root: &RunId,
) -> Result<Vec<RunId>, StoreError> {
    let below = store.open_descendant_runs(root)?;
    if below.is_empty() {
        return Ok(Vec::new());
    }
    let parked = store.parked_runs()?;
    Ok(below
        .into_iter()
        .filter(|run| {
            !run.process_owner && (run.status == RunStatus::Held || parked.contains(&run.run_id))
        })
        .map(|run| run.run_id)
        .collect())
}

/// The Runs an agent's resume, or the lift of a `pause` latched on its own
/// Run, may free, for its process-owning Run `root`: [`parked_below`], plus
/// the `held` or parked Runs inside the agent beneath an ended Run, which
/// [`parked_below`]'s walk through open Runs misses (the pause holds every
/// Run the agent started, even past one that has ended; the pause cascade
/// reads them the same way). A Run's end now ends the Runs beneath it, so
/// only state an earlier version wrote has such a Run. Read before the lift
/// frees them.
pub(crate) fn parked_under_agent<S: RunRecords + ?Sized>(
    store: &S,
    root: &RunId,
) -> Result<Vec<RunId>, StoreError> {
    let mut lifted = parked_below(store, root)?;
    let inside = store.open_in_process_descendants(root)?;
    if inside.is_empty() {
        return Ok(lifted);
    }
    let parked = store.parked_runs()?;
    for run in inside {
        if (run.status == RunStatus::Held || parked.contains(&run.run_id))
            && !lifted.contains(&run.run_id)
        {
            lifted.push(run.run_id);
        }
    }
    Ok(lifted)
}

/// [`parked_below`], with `root` itself first when it owns no process and
/// is parked or `held`.
pub(crate) fn parked_from<S: RunRecords + ?Sized>(
    store: &S,
    root: &RunId,
) -> Result<Vec<RunId>, StoreError> {
    let mut runs = Vec::new();
    if let Some(record) = store.run_record(root)? {
        let parked = record.status == RunStatus::Held
            || (matches!(record.status, RunStatus::Active | RunStatus::Silent)
                && store.parked_runs()?.contains(root));
        if !record.process_owner && parked {
            runs.push(record.run_id);
        }
    }
    runs.extend(parked_below(store, root)?);
    Ok(runs)
}

/// After a lift (a release, a resume or a re-arm that clears a `pause`
/// latch), restart the idle window of each Run of
/// `before` (read with [`parked_from`] or [`parked_below`] before the lift)
/// that is now `active` or `silent` and parked by nothing else (the ruling
/// of 2026-12-03: a pause or hold stays until someone lifts it, and a Run
/// freed after hours parked is not silenced at the next tick): `at` becomes
/// its last activity, and a Lease that lapsed while it was parked (its calls
/// could not renew it) is renewed for one Lease term from `at`. A Run still
/// held, or parked by another hold or `pause`, is left as it is; the sweep
/// keeps sparing it.
pub(crate) fn restart_idle<S: RunRecords + ?Sized>(
    store: &S,
    before: &[RunId],
    at: &str,
) -> Result<(), StoreError> {
    if before.is_empty() {
        return Ok(());
    }
    let parked = store.parked_runs()?;
    let at_unix = crate::time::parse_rfc3339(at).map_or(0, |(secs, _)| secs);
    let term = store.lease_term_secs();
    for run_id in before {
        let Some(run) = store.run_record(run_id)? else {
            continue;
        };
        let free = !run.process_owner
            && matches!(run.status, RunStatus::Active | RunStatus::Silent)
            && !parked.contains(run_id);
        if !free {
            continue;
        }
        match store.run_lease(run_id)?.0 {
            Some(lease) if lease.as_str() < at => {
                store.set_run_lease(run_id, Some(&plus(at_unix, term)), Some(at))?
            }
            _ => store.touch_run_activity(run_id, at)?,
        }
    }
    Ok(())
}

/// The Runs the sweep spares because of a Run beneath them (ruling
/// dec-camzqw), each with its status: those with an open Run at any depth
/// beneath them that has had a call or a heartbeat within the idle window (or
/// holds a Lease that has not lapsed), is `held`, or is parked (`parked`, the
/// caller's [`RunRecords::parked_runs`]). Opening a Run is its first
/// activity, and a lift restarts the idle window, so both count.
pub(crate) fn kept_from_below<S: RunRecords + ?Sized>(
    store: &S,
    options: &LeaseOptions,
    now_unix: u64,
    parked: &HashSet<RunId>,
) -> Result<HashMap<RunId, RunStatus>, StoreError> {
    store.runs_kept_from_below(
        &minus(now_unix, options.wire_inactivity_secs),
        &crate::time::format_rfc3339(now_unix),
        parked,
    )
}

/// [`kept_from_below`] as of `now_unix` under the settings in force (the
/// stored row over `options`): what a read surface asks before it names when
/// a `silent` Run will end.
pub(crate) fn kept_in_force<S: RunRecords + ?Sized>(
    store: &S,
    options: &LeaseOptions,
    now_unix: u64,
) -> Result<HashMap<RunId, RunStatus>, StoreError> {
    let (options, _) = effective(options, store.lease_settings()?.as_ref());
    kept_from_below(store, &options, now_unix, &store.parked_runs()?)
}

/// One sweep (story 23-2): Runs whose Lease expired (cause `lease-expired`),
/// or that hold none, are in `scope` and were idle past the inactivity window
/// (cause `idle`), go `silent` with the `going-silent` Anomaly (naming when
/// they will end); Runs `silent` past
/// the silent window end (`silent-window`). Process-owning Runs are never
/// read (the predicates exclude them), and under [`SweepScope::Wire`] neither
/// are child Runs opened over the Control API. A Run the sweep ends takes
/// every open Run beneath it ([`super::ops::move_to`]), whatever the scope.
///
/// A Run whose calls are parked is never swept itself (the ruling of
/// 2026-12-03): an Operator's hold or a breach latched under `pause` on it or
/// on a Run above it, or a paused agent above it
/// ([`RunRecords::parked_runs`]).
///
/// Nor is a Run swept while one beneath it is in use, held or parked
/// ([`kept_from_below`], ruling dec-camzqw): its end would end that one. A
/// kept Run already `silent` goes back to `active` (cause `kept-by-child`,
/// at most one batch a pass) with no activity stamped and no Lease renewed,
/// so once everything beneath it is quiet it goes `silent` again and ends,
/// with every Run beneath it. A `silent` Run that is itself parked is left
/// as it is. Only the sweep is held back: a close, a binding removal and a
/// stop end the Runs beneath whatever they are doing.
///
/// The indexed reads stay as they are and the parked and kept Runs are
/// filtered out after them; each read asks for the batch PLUS both counts, so
/// spared Runs at the old end of the index can never crowd the batch out and
/// starve the Runs behind them.
pub(crate) fn sweep<S: RunRecords + ?Sized>(
    store: &S,
    options: &LeaseOptions,
    scope: SweepScope,
    now_unix: u64,
) -> Result<RunChanges, StoreError> {
    let mut changes = RunChanges::default();
    let at = crate::time::format_rfc3339(now_unix);
    let silent_before = minus(now_unix, options.silent_window_secs);
    let inactive_before = minus(now_unix, options.wire_inactivity_secs);

    // Phase 3B candidate-first fast path: if there are zero `silent`
    // non-owner Runs (nothing can be revived by `kept-by-child` and nothing
    // can expire past `silent_window_secs`) AND zero `active` Runs due to go
    // silent right now, skip `PARKED_RUNS_SQL` and `KEPT_FROM_BELOW_SQL`
    // completely.
    let has_silent = store.has_silent_non_owner_runs()?;
    let has_going_silent = !store
        .runs_going_silent(&at, &inactive_before, scope, 1)?
        .is_empty();
    if !has_silent && !has_going_silent {
        return Ok(changes);
    }

    let parked = store.parked_runs()?;
    let kept = kept_from_below(store, options, now_unix, &parked)?;
    let mut revived: Vec<&RunId> = kept
        .iter()
        .filter(|(id, status)| **status == RunStatus::Silent && !parked.contains(*id))
        .map(|(id, _)| id)
        .collect();
    revived.sort();
    for run_id in revived.into_iter().take(SWEEP_BATCH) {
        let current = store.run_record(run_id)?;
        let Some(record) = current.filter(|r| r.status == RunStatus::Silent) else {
            continue;
        };
        let anomalies = record.anomalies.clone();
        move_to(
            store,
            &mut changes,
            record,
            RunStatus::Active,
            anomalies,
            Some("kept-by-child".to_string()),
            &at,
        )?;
    }
    let read = SWEEP_BATCH
        .saturating_add(parked.len())
        .saturating_add(kept.len());
    let swept = |ids: Vec<RunId>| -> Vec<RunId> {
        ids.into_iter()
            .filter(|id| !parked.contains(id) && !kept.contains_key(id))
            .take(SWEEP_BATCH)
            .collect()
    };
    if has_silent {
        for run_id in swept(store.silent_runs_past(&silent_before, read)?) {
            // Re-read: skip a Run that changed since the index read.
            let current = store.run_record(&run_id)?;
            let Some(record) =
                current.filter(|r| !r.process_owner && r.status == RunStatus::Silent)
            else {
                continue;
            };
            let anomalies = record.anomalies.clone();
            move_to(
                store,
                &mut changes,
                record,
                RunStatus::Ended,
                anomalies,
                Some("silent-window".to_string()),
                &at,
            )?;
            store.set_run_lease(&run_id, None, None)?;
        }
    }
    if has_going_silent {
        for run_id in swept(store.runs_going_silent(&at, &inactive_before, scope, read)?) {
            // Re-read: skip a Run that changed since the index read.
            let current = store.run_record(&run_id)?;
            let Some(record) =
                current.filter(|r| !r.process_owner && r.status == RunStatus::Active)
            else {
                continue;
            };
            let mut anomalies = record.anomalies.clone();
            anomalies.push(Anomaly::GoingSilent);
            // The two reads behind `runs_going_silent` are exclusive (a lapsed
            // Lease, or no Lease), so the stored Lease says why the Run is quiet.
            let cause = match store.run_lease(&run_id)?.0 {
                Some(_) => "lease-expired",
                None => "idle",
            };
            let first_event = changes.events.len();
            move_to(
                store,
                &mut changes,
                record,
                RunStatus::Silent,
                anomalies,
                Some(cause.to_string()),
                &at,
            )?;
            // The marking's own event names when the Run will end.
            if let Some(event) = changes.events.get_mut(first_event) {
                event.silent_ends_at = Some(plus(now_unix, options.silent_window_secs));
            }
        }
    }
    Ok(changes)
}

#[cfg(test)]
#[path = "lease_stand_tests.rs"]
mod stand_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_change_must_name_something_and_keep_windows_sensible() {
        let none = LeaseSettingsChange::default();
        assert_eq!(none.validate(5).unwrap_err().code(), "invalid-sweep");
        // Only the scope is a complete change.
        let scope = LeaseSettingsChange {
            sweep_scope: Some(SweepScope::WireAndChildren),
            ..Default::default()
        };
        scope.validate(5).unwrap();
        for bad in [0, 1, 4, SWEEP_WINDOW_MAX_SECS + 1, u64::MAX] {
            for change in [
                LeaseSettingsChange {
                    wire_inactivity_secs: Some(bad),
                    ..Default::default()
                },
                LeaseSettingsChange {
                    silent_window_secs: Some(bad),
                    ..Default::default()
                },
            ] {
                let err = change.validate(5).unwrap_err().to_string();
                assert!(err.contains("between 5 seconds"), "{bad}: {err}");
            }
        }
        for good in [5, 900, 3_600, SWEEP_WINDOW_MAX_SECS] {
            LeaseSettingsChange {
                wire_inactivity_secs: Some(good),
                silent_window_secs: Some(good),
                sweep_scope: None,
            }
            .validate(5)
            .unwrap();
        }
        // A zero sweep interval still floors a window at one second.
        assert!(LeaseSettingsChange {
            silent_window_secs: Some(0),
            ..Default::default()
        }
        .validate(0)
        .is_err());
    }

    #[test]
    fn the_stored_row_overlays_the_options_and_a_change_merges_over_what_is_in_force() {
        let options = LeaseOptions::default();
        let view = LeaseSettings::of(&options, None);
        assert_eq!(
            (
                view.wire_inactivity_secs,
                view.silent_window_secs,
                view.sweep_scope,
                view.updated_at
            ),
            (900, 3_600, SweepScope::Wire, None)
        );
        let change = LeaseSettingsChange {
            silent_window_secs: Some(120),
            ..Default::default()
        };
        let row = change.applied(&options, None, "2026-12-01T00:00:00Z");
        // The unchanged window freezes at what was in force.
        assert_eq!(
            (row.wire_inactivity_secs, row.silent_window_secs),
            (900, 120)
        );
        assert_eq!(row.sweep_scope, SweepScope::Wire);
        let view = LeaseSettings::of(&options, Some(&row));
        assert_eq!(view.silent_window_secs, 120);
        assert_eq!(view.updated_at.as_deref(), Some("2026-12-01T00:00:00Z"));
        let next = LeaseSettingsChange {
            sweep_scope: Some(SweepScope::WireAndChildren),
            ..Default::default()
        }
        .applied(&options, Some(&row), "2026-12-01T00:01:00Z");
        assert_eq!(next.silent_window_secs, 120);
        assert_eq!(next.sweep_scope, SweepScope::WireAndChildren);
        // The Lease length and sweep interval are never stored.
        let (effective, _) = effective(&options, Some(&next));
        assert_eq!(effective.lease_secs, LEASE_SECS);
        assert_eq!(effective.sweep_interval_secs, SWEEP_INTERVAL_SECS);
        for scope in SweepScope::ALL {
            assert_eq!(SweepScope::from_wire(scope.as_str()), Some(scope));
        }
        assert_eq!(SweepScope::from_wire("children"), None);
    }

    #[test]
    fn a_silent_run_ends_at_the_later_of_its_marking_and_its_last_activity_plus_the_window() {
        let mut record = RunRecord {
            run_id: RunId::from_wire("run_X"),
            control_depth: super::super::ControlDepth::Wire,
            wire_path: true,
            status: RunStatus::Silent,
            anomalies: vec![Anomaly::GoingSilent],
            parent_run_id: None,
            instance: None,
            process_owner: false,
            end_cause: None,
            created_at: "2026-12-01T09:00:00Z".to_string(),
            updated_at: "2026-12-01T10:00:00Z".to_string(),
            ended_at: None,
        };
        let ends =
            |record: &RunRecord, activity: Option<&str>| silent_ends_at(record, activity, 3_600);
        assert_eq!(
            ends(&record, Some("2026-12-01T09:45:00Z")).as_deref(),
            Some("2026-12-01T11:00:00Z")
        );
        assert_eq!(
            ends(&record, Some("2026-12-01T10:30:00Z")).as_deref(),
            Some("2026-12-01T11:30:00Z")
        );
        assert_eq!(ends(&record, None).as_deref(), Some("2026-12-01T11:00:00Z"));
        record.updated_at = "t".to_string();
        assert_eq!(ends(&record, None), None, "an unreadable time names no end");
        record.updated_at = "2026-12-01T10:00:00Z".to_string();
        record.status = RunStatus::Active;
        assert_eq!(ends(&record, None), None, "only a silent Run ends");
    }
}
