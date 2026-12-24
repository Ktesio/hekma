//! The Run-scale storage port (story 21-1, spine AD-27).
//!
//! [`StateStore`](super::StateStore) is frozen (a published port since the
//! v0.7.0 freeze), so the reads and writes the store writer adds go behind
//! this second port. It is shaped for a later external database (AD-27's
//! deferred Postgres backend) in two ways:
//!
//! * **Writes are batch-scoped.** Every write method runs inside the
//!   transaction the store writer opened for its current batch (one
//!   `BEGIN IMMEDIATE`, one SAVEPOINT per message). An implementation never
//!   commits on its own; the writer drives begin, savepoints and commit.
//! * **Reads are keyset-paginated.** A list read takes an exclusive `after`
//!   key and a bounded page size and returns a [`Page`] carrying the next key,
//!   so no read is O(history) under a lock.
//!
//! The trait is synchronous: it lives behind the writer thread (and the
//! Registry's read-only connection). An async backend would wrap itself inside
//! the writer rather than change this shape. It is crate-private until the
//! Run and Policy tables of stories 21.2 and 21.3 settle its surface.

use super::StoreError;
use crate::domain::credential::{TokenClass, TokenHash, TokenState};
use crate::domain::runs::policy::{PolicyRecord, PolicyResolution, ResolveInputs, RunPolicy};
use crate::domain::{
    BreachAction, BudgetBreachEvent, EngineEvent, InstanceName, Label, LabelSource, LatchKey,
    Micros, OutboxEntry, Rate, RecordOutcome, RunId, RunLimits, RunRecord, Selector,
    TransitionEvent, UsageEvent, UsageTotals,
};

/// The largest page any keyset read returns, whatever the caller asks for.
pub(crate) const PAGE_MAX: usize = 1_000;

/// Clamp a requested page size into `1..=PAGE_MAX` (`0` takes the maximum).
pub(crate) fn clamp_page(limit: usize) -> usize {
    if limit == 0 {
        PAGE_MAX
    } else {
        limit.min(PAGE_MAX)
    }
}

/// One keyset page: the items after the request key, in key order, plus the
/// key to pass as `after` for the next page (`None` once the read is caught
/// up — the page was not full).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<i64>,
}

impl<T> Page<T> {
    /// Build a page from `(key, item)` rows read with `LIMIT limit`: a full
    /// page carries its last key as `next`, a short one ends the read.
    pub(crate) fn from_rows(rows: Vec<(i64, T)>, limit: usize) -> Self {
        let next = if rows.len() == limit {
            rows.last().map(|(key, _)| *key)
        } else {
            None
        };
        Self {
            items: rows.into_iter().map(|(_, item)| item).collect(),
            next,
        }
    }
}

/// The outbox's retention facts (the old journal view's derived fields).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OutboxBounds {
    /// The first retained seq, or 1 when the outbox holds nothing.
    pub retained_from: u64,
    /// The last retained seq, or 0 when the outbox holds nothing.
    pub tail: u64,
    /// The durable ack cursor (`None` = never acknowledged).
    pub ack: Option<u64>,
}

/// What one outbox append did: the seq it minted and how many entries the
/// retention cap evicted to make room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OutboxAppend {
    pub seq: u64,
    pub dropped_acked: u64,
    pub dropped_unacked: u64,
}

/// A rollup's usage totals plus the derived cost (each row priced at its own
/// stored Rate when it was committed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rollup {
    pub totals: UsageTotals,
    pub cost: Micros,
}

impl Rollup {
    pub(crate) const fn zero() -> Self {
        Self {
            totals: UsageTotals::zero(),
            cost: Micros::ZERO,
        }
    }
}

/// How an agent's calls can reach the metering proxy, for what is said
/// about calls a budget `pause` parks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ProxyReach {
    /// No open Run of it can.
    Never,
    /// Only by its own launch's Run Key, which every launch gets and which
    /// it may never use.
    ByRunKey,
    /// Its own Run by a metered route, or a Run inside it by a wire path, a
    /// Lease or a Run Key.
    Reaches,
}

impl ProxyReach {
    /// The calls to name as parked: never stated as a fact about an agent
    /// that may make none. `None` when it can make none.
    pub(crate) fn calls(self) -> Option<&'static str> {
        match self {
            ProxyReach::Never => None,
            ProxyReach::ByRunKey => {
                Some("calls it makes through the metering proxy, with its Run Key included,")
            }
            ProxyReach::Reaches => Some("its calls through the metering proxy"),
        }
    }
}

/// What became of a budget `pause` latched on an agent's own Run (ruling of
/// 2026-12-07: an Operator's resume overrides the cap). A latch with neither
/// (no outcome stored: the pause paused the agent, or has not been applied
/// yet) parks the agent's calls until a resume of that agent lifts it or the
/// ceiling is raised or cleared; `Unpaused` is lifted only by a raised or
/// cleared ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PauseOutcome {
    /// The pause could not pause the agent (unsupported, or it failed): the
    /// calls stay parked until the ceiling is raised or cleared.
    Unpaused,
    /// An Operator resumed the agent: the latch parks nothing any more.
    Resumed,
}

/// Post-fold rollups returned in memory by [`SqliteStore::insert_usage_with_rollups`]
/// so [`crate::domain::pipeline::evaluate`] can reuse the freshly folded totals
/// without re-querying SQLite on the hot proxy path.
#[derive(Clone, Debug, Default)]
pub(crate) struct FoldedRollups {
    /// Post-fold per-Run subtree rollups keyed by `run_id`.
    pub by_run: std::collections::HashMap<String, Rollup>,
    /// Post-fold cumulative rollup for the usage event's instance, when present.
    pub instance_rollup: Option<Rollup>,
}

/// Bulk-fetched enrichment tables for a page of [`RunRecord`]s in
/// [`crate::domain::runs::listing::assemble`], collapsing 12*N per-row queries
/// into O(1) `json_each` batch queries.
#[derive(Clone, Debug, Default)]
pub(crate) struct PageEnrichment {
    pub labels: std::collections::HashMap<RunId, Vec<Label>>,
    pub policies: std::collections::HashMap<RunId, crate::domain::runs::PolicyResolution>,
    pub latches: std::collections::HashMap<RunId, Vec<(LatchKey, BreachAction)>>,
    pub run_rollups: std::collections::HashMap<RunId, Rollup>,
    pub instance_rollups: std::collections::HashMap<InstanceName, Rollup>,
    pub kept_on_pause: std::collections::HashSet<String>,
    pub identities: std::collections::HashMap<RunId, (String, String)>,
    pub custodies: std::collections::HashMap<RunId, RunCustodyRow>,
    pub bypasses: std::collections::HashMap<RunId, RunBypassRow>,
    pub held: std::collections::HashMap<RunId, (u64, Option<String>, Option<String>)>,
    pub dispositions: std::collections::HashMap<RunId, Vec<String>>,
}

/// The Run-scale storage port (AD-27). See the module docs.
pub(crate) trait RunStore {
    /// Insert one usage row stamped with its launch generation and the Rate
    /// in force, and fold it into the per-instance and per-Run rollups. A
    /// dedup-key hit is [`RecordOutcome::DuplicateReplay`] and touches
    /// nothing.
    fn insert_usage(
        &self,
        event: &UsageEvent,
        rate: Option<Rate>,
        generation: u64,
    ) -> Result<RecordOutcome, StoreError>;

    /// Cumulative rollups for every instance that has recorded usage.
    /// Default returns `None` so lightweight test stubs fall back to per-row reads.
    fn all_instance_rollups(
        &self,
    ) -> Result<Option<std::collections::HashMap<InstanceName, Rollup>>, StoreError> {
        Ok(None)
    }

    /// Subtree rollups for a batch of Run ids.
    /// Default returns `None` so lightweight test stubs fall back to per-row reads.
    fn run_rollups_batch(
        &self,
        _run_ids: &[RunId],
    ) -> Result<Option<std::collections::HashMap<RunId, Rollup>>, StoreError> {
        Ok(None)
    }

    /// The cumulative rollup for an instance (zero when it has no rows).
    fn instance_rollup(&self, name: &InstanceName) -> Result<Rollup, StoreError>;

    /// The rollup for one Run of an instance (zero when it has no rows).
    fn run_rollup(&self, name: &InstanceName, run_id: &RunId) -> Result<Rollup, StoreError>;

    /// The rollup for one Run by id alone (story 23-1, schema v18: an
    /// instance-less wire Run has a rollup too).
    fn run_rollup_by_id(&self, run_id: &RunId) -> Result<Rollup, StoreError>;

    /// A Run's `(namespace, external id)` identity, when it has one (story
    /// 23-1: the wire Runs).
    fn run_identity(&self, run_id: &RunId) -> Result<Option<(String, String)>, StoreError>;

    /// Bump the instance's launch generation and return the new value.
    fn bump_launch_generation(&self, name: &InstanceName) -> Result<u64, StoreError>;

    /// Record one transition event for its instance.
    fn append_transition(&self, event: &TransitionEvent) -> Result<(), StoreError>;

    /// Record one breach event for its instance.
    fn append_breach(&self, event: &BudgetBreachEvent) -> Result<(), StoreError>;

    /// One keyset page of an instance's transition events (key = row id).
    fn transitions_page(
        &self,
        name: &InstanceName,
        after: i64,
        limit: usize,
    ) -> Result<Page<TransitionEvent>, StoreError>;

    /// One keyset page of an instance's breach events (key = row id).
    fn breaches_page(
        &self,
        name: &InstanceName,
        after: i64,
        limit: usize,
    ) -> Result<Page<BudgetBreachEvent>, StoreError>;

    /// The breach events recorded for one Run of an instance, in order.
    fn run_breaches(
        &self,
        name: &InstanceName,
        run_id: &RunId,
    ) -> Result<Vec<BudgetBreachEvent>, StoreError>;

    /// Latch `(dimension, scope)` for a Run under `action` (idempotent).
    fn latch(
        &self,
        run_id: &RunId,
        key: LatchKey,
        action: BreachAction,
        at: &str,
    ) -> Result<(), StoreError>;

    /// Unlatch one `(dimension, scope)` under `action` (the raise re-arm,
    /// story 21-3): the pair may fire again under the same action.
    fn unlatch(
        &self,
        run_id: &RunId,
        key: LatchKey,
        action: BreachAction,
    ) -> Result<(), StoreError>;

    /// How the agent's open Runs can send a call through the metering proxy.
    fn agent_proxy_reach(&self, instance: &InstanceName) -> Result<ProxyReach, StoreError>;

    /// Every latch recorded for a Run.
    fn latches(&self, run_id: &RunId) -> Result<Vec<(LatchKey, BreachAction)>, StoreError>;

    /// What became of the Run's `pause` latches, for those it is known of.
    fn pause_outcomes(&self, run_id: &RunId) -> Result<Vec<(LatchKey, PauseOutcome)>, StoreError>;

    /// Record that this latch's pause happened after all (the agent is
    /// paused): a resume lifts it again. Returns whether anything changed.
    fn clear_pause_outcome(&self, run_id: &RunId, key: LatchKey) -> Result<bool, StoreError>;

    /// Record that the budget `pause` of this latch could not pause the
    /// agent: it holds the calls until the ceiling is raised or cleared. A
    /// latch a resume lifted keeps that.
    fn mark_unpaused(&self, run_id: &RunId, key: LatchKey) -> Result<(), StoreError>;

    /// An Operator's resume lifts every `pause` latch of the Run that did
    /// pause the agent. Returns whether any was lifted.
    fn resume_pause_latches(&self, run_id: &RunId) -> Result<bool, StoreError>;

    /// Append one committed event to the outbox, evicting under `cap` first
    /// (acked prefix, then the oldest un-acked, never the last entry).
    fn append_outbox(&self, event: &EngineEvent, cap: u64) -> Result<OutboxAppend, StoreError>;

    /// One keyset page of outbox entries with seq strictly after `after`.
    fn outbox_page(&self, after: u64, limit: usize) -> Result<Page<OutboxEntry>, StoreError>;

    /// The outbox's retention facts and ack cursor.
    fn outbox_bounds(&self) -> Result<OutboxBounds, StoreError>;

    /// Persist the ack cursor (the caller has already validated it).
    fn set_outbox_ack(&self, seq: u64) -> Result<(), StoreError>;
}

/// A Run to insert (story 21-2): its row, its labels, the limits set on it
/// and an optional `(binding, external id)` identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewRun {
    pub record: RunRecord,
    pub labels: Vec<Label>,
    pub limits: RunLimits,
    pub identity: Option<(String, String)>,
}

/// The Policies and their per-Run resolutions (story 21-3, schema v15).
/// Reads run on either connection; writes run inside the store writer's
/// batch, like [`RunRecords`]'.
pub(crate) trait PolicyRecords {
    /// Every Policy, `default` included, ordered by name.
    fn policies(&self) -> Result<Vec<PolicyRecord>, StoreError>;

    /// One Policy by name.
    fn policy(&self, name: &str) -> Result<Option<PolicyRecord>, StoreError>;

    /// The RAW stored Selector text of one Policy, undecoded (`None` when
    /// no row has the name) — the corrupt-row delete path's read: a row
    /// whose Selector no longer parses fails every DECODED read, so the
    /// remediation (delete by name) must not depend on decoding.
    fn policy_selector_raw(&self, name: &str) -> Result<Option<Option<String>>, StoreError>;

    /// Insert or update a Policy and its Rate table.
    fn put_policy(&self, record: &PolicyRecord) -> Result<(), StoreError>;

    /// Delete a Policy (`default` is refused above this layer).
    fn delete_policy(&self, name: &str) -> Result<(), StoreError>;

    /// A Run's stored resolution, with the inputs that produced it.
    fn run_policy(&self, run_id: &RunId) -> Result<Option<RunPolicy>, StoreError>;

    /// Write a Run's stored resolution (replace wholesale).
    fn set_run_policy(
        &self,
        run_id: &RunId,
        resolution: &PolicyResolution,
        inputs: &ResolveInputs,
        at: &str,
    ) -> Result<(), StoreError>;

    /// Whether the instance is kept on `pause` by the FR-21 upgrade (a
    /// pending or finished marker row): the action resolves `pause` at the
    /// explicit level until a Breach Action is set explicitly.
    fn breach_default_kept(&self, instance: &str) -> Result<bool, StoreError>;

    /// The instances whose upgrade has not finished (the resume list).
    fn breach_default_pending(&self) -> Result<Vec<String>, StoreError>;

    /// Mark the named instances' upgrade finished, claiming only rows
    /// still pending, and return the names THIS call finished (stage 3's
    /// cross-open idempotence: the event fires for exactly these).
    fn finish_breach_default(
        &self,
        written: &[(String, bool)],
        at: &str,
    ) -> Result<Vec<String>, StoreError>;

    /// Clear an instance's marker (an explicit `budget.breach_action` write).
    fn clear_breach_default(&self, instance: &str) -> Result<(), StoreError>;

    /// One Run's resolution facts in one read: its row, labels, Run limits
    /// and whether its instance is kept on `pause` by the upgrade (the
    /// pipeline's live per-event resolution).
    fn run_resolution_facts(&self, run_id: &RunId) -> Result<Option<ResolutionFacts>, StoreError>;

    /// Every open process-owning Run's resolution facts plus every
    /// instance kept on `pause` by the upgrade, in a fixed handful of
    /// queries (the Fleet read's batch: one pass for the whole Fleet, not
    /// one per row). Each entry equals what [`Self::run_resolution_facts`]
    /// reads for that Run.
    fn open_owner_resolution_facts(&self) -> Result<OpenOwnerFacts, StoreError>;
}

/// The Fleet read's batched resolution facts (story 21-3's perf pass):
/// what [`PolicyRecords::open_owner_resolution_facts`] reads.
pub(crate) struct OpenOwnerFacts {
    /// Every open process-owning Run's facts (at most one per instance,
    /// the partial unique index), each as `run_resolution_facts` reads it.
    pub runs: Vec<ResolutionFacts>,
    /// The names of every instance kept on `pause` by the upgrade.
    pub kept: std::collections::HashSet<String>,
}

/// One Run's resolution facts (story 21-3): everything the live per-event
/// resolution reads in one store pass. The `labels` and `kept_on_pause`
/// arms are read by the stored-resolution path (`resolve_run`), which
/// re-reads them through its own store handle today.
#[allow(dead_code)]
pub(crate) struct ResolutionFacts {
    /// The Run's row.
    pub record: RunRecord,
    /// Its labels, sorted by key.
    pub labels: Vec<Label>,
    /// The limits set directly on it (the Operator/Host layer).
    pub limits: RunLimits,
    /// The limits a Caller set on it (their own layer: they apply only
    /// where tighter than the resolved value).
    pub caller_limits: RunLimits,
    /// Its instance is kept on `pause` by the FR-21 upgrade.
    pub kept_on_pause: bool,
}

/// Which layer of a Run's own limits a write replaces (story 21-6): the
/// Operator/Host layer outranks configuration and Policies; the Caller
/// layer applies only where it is tighter than everything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LimitSlot {
    /// Set by an Operator or a Host.
    Run,
    /// Set by a Caller.
    Caller,
}

/// The Run registry's storage (story 21-2, AD-25): the Run rows, their labels,
/// limits and identities. Writes run inside the store writer's batch, like
/// [`RunStore`]'s. Policies and their resolutions (21-3) ride along.
pub(crate) trait RunRecords: PolicyRecords {
    /// Insert a new Run with its labels, limits and identity.
    fn insert_run(&self, run: &NewRun) -> Result<(), StoreError>;

    /// One Run's row.
    fn run_record(&self, run_id: &RunId) -> Result<Option<RunRecord>, StoreError>;

    /// A Run's labels, sorted by key.
    fn run_labels(&self, run_id: &RunId) -> Result<Vec<Label>, StoreError>;

    /// The limits set directly on a Run (the Operator/Host layer).
    fn run_limits(&self, run_id: &RunId) -> Result<RunLimits, StoreError>;

    /// The limits a Caller set on a Run (story 21-6: their own layer, kept
    /// apart so they apply only while tighter than the resolved value).
    fn run_caller_limits(&self, run_id: &RunId) -> Result<RunLimits, StoreError>;

    /// Replace one layer of a Run's `run_limits` (story 21-6, the budget
    /// job): `limits` becomes that layer's whole set, plus the action row
    /// that decides the layer's Breach Action (set or explicitly unset). A
    /// row whose value does not change keeps its `source` and `set_at`;
    /// a new or changed row is written with `source` (the actor) and `at`.
    /// An empty `limits` deletes the layer's rows. The other layer is never
    /// touched.
    fn replace_run_limits(
        &self,
        run_id: &RunId,
        slot: LimitSlot,
        limits: &RunLimits,
        source: &str,
        at: &str,
    ) -> Result<(), StoreError>;

    /// The Run and its ancestors, the Run first.
    fn run_chain(&self, run_id: &RunId) -> Result<Vec<RunRecord>, StoreError>;

    /// The instance's open process-owning Run.
    fn open_process_run(&self, instance: &InstanceName) -> Result<Option<RunRecord>, StoreError>;

    /// The instance's NEWEST process-owning Run, ended or not (story 21-5):
    /// the subject of a transition published after its owner Run's end
    /// committed (a `stopped` or `failed` transition), so a Selector-
    /// filtered event stream still sees it. ULID ids sort by creation, and
    /// at most one owner is open, so the open owner is the newest when it
    /// exists.
    fn latest_process_run(&self, instance: &InstanceName) -> Result<Option<RunRecord>, StoreError>;

    /// The non-ended descendants of a Run hosted in the same process (same
    /// instance, not process owners), oldest first.
    fn open_in_process_descendants(&self, run_id: &RunId) -> Result<Vec<RunRecord>, StoreError>;

    /// Persist a Run's mutable fields (depth, wire path, status, Anomalies,
    /// end fields, update time).
    fn save_run(&self, record: &RunRecord) -> Result<(), StoreError>;

    /// Replace every label of one source on a Run. A Caller write never
    /// replaces a bound row (story 21-9): a Caller label on a key already
    /// bound is skipped at the SQL level, behind the domain's
    /// `check_caller_labels` refusal. The Caller-label write the announce and
    /// identity-header paths will use; tests exercise it until they land.
    #[cfg_attr(not(test), allow(dead_code))]
    fn replace_labels(
        &self,
        run_id: &RunId,
        source: LabelSource,
        labels: &[Label],
    ) -> Result<(), StoreError>;

    /// Replace one Run's whole label set (story 21-9): the label verb's and
    /// the configuration re-sync's one write.
    fn set_run_labels(&self, run_id: &RunId, labels: &[Label]) -> Result<(), StoreError>;

    /// The non-ended Runs carrying every `key=value` term of `selector`
    /// (bound or Caller), ordered by run id, at most `limit` (story 21-9).
    fn select_runs(&self, selector: &Selector, limit: usize) -> Result<Vec<RunRecord>, StoreError>;

    /// One keyset page of the Run listing (story 21-5): the view's rows
    /// after `after` (the decoded cursor's run id, `None` = the first
    /// page), newest run id first, plus the run id the next page resumes
    /// after (`None` when the read is exhausted). Reads the v16 partial
    /// indexes — no `SCAN` on `runs` (pinned by tests).
    fn list_runs(
        &self,
        view: crate::domain::runs::ListingView,
        selector: Option<&Selector>,
        after: Option<&str>,
        limit: usize,
        cutoff: &str,
    ) -> Result<(Vec<RunRecord>, Option<String>), StoreError>;

    /// The listing's counts (story 21-5): how many Runs the view lists and
    /// how many are healthy and open, both subject to `selector`.
    fn listing_counts(
        &self,
        view: crate::domain::runs::ListingView,
        selector: Option<&Selector>,
        cutoff: &str,
    ) -> Result<crate::domain::runs::ListingCounts, StoreError>;

    /// The Run an external id maps to under a binding.
    fn identity_run(&self, binding: &str, external_id: &str) -> Result<Option<RunId>, StoreError>;

    /// A Run's Lease and last activity (story 23-2): `(lease_expires_at,
    /// last_activity_at)`, RFC 3339; `None` for a Run that holds no Lease
    /// or has had no activity recorded.
    fn run_lease(&self, run_id: &RunId) -> Result<(Option<String>, Option<String>), StoreError>;

    /// Set a Run's Lease expiry (`Some` renews; `None` drops it) and, when
    /// given, its last activity (story 23-2).
    fn set_run_lease(
        &self,
        run_id: &RunId,
        lease_expires_at: Option<&str>,
        last_activity_at: Option<&str>,
    ) -> Result<(), StoreError>;

    /// Record a Run's last activity without touching its Lease (story
    /// 23-2): every identified proxied call.
    fn touch_run_activity(&self, run_id: &RunId, at: &str) -> Result<(), StoreError>;

    /// The hot path of [`touch_run_activity`](Self::touch_run_activity) for a
    /// proxied call (story 23-2): ONE cached statement that records `at` as
    /// the Run's last activity, extends a held Lease on a non-process-owning
    /// Run to `lease_until`, and reports `true` — but only for a Run whose
    /// call needs nothing more (not `silent`, not ended, and not an
    /// `observed` Run holding a Lease, which the call moves to `announced`).
    /// `false` means nothing was written and the caller takes the full path.
    fn touch_wire_activity(
        &self,
        run_id: &RunId,
        at: &str,
        lease_until: &str,
    ) -> Result<bool, StoreError>;

    /// The sweep's first pass (story 23-2): open, ACTIVE, non-process-
    /// owning Runs whose Lease expired before `now`, or that hold no Lease,
    /// are in `scope` (`wire`: depth `wire` only; `wire-and-children`: any
    /// depth) and saw no activity since `inactive_before` — at most
    /// `limit`, read off the two partial indexes.
    fn runs_going_silent(
        &self,
        now: &str,
        inactive_before: &str,
        scope: crate::domain::runs::lease::SweepScope,
        limit: usize,
    ) -> Result<Vec<RunId>, StoreError>;

    /// The Operator's stored sweep settings, `None` while never set.
    fn lease_settings(
        &self,
    ) -> Result<Option<crate::domain::runs::lease::StoredLeaseSettings>, StoreError>;

    /// The sweep's second pass (story 23-2): non-process-owning Runs
    /// `silent` since before `silent_before` — at most `limit`.
    fn silent_runs_past(&self, silent_before: &str, limit: usize)
        -> Result<Vec<RunId>, StoreError>;

    /// O(1) candidate check for the Lease sweeper: whether any non-process-owning
    /// Run is currently `silent`. Defaults to `true` (conservative) for mock stores.
    fn has_silent_non_owner_runs(&self) -> Result<bool, StoreError> {
        Ok(true)
    }

    /// Bulk-fetch all per-row listing enrichment for a page of Runs in O(1)
    /// queries. Returns `Ok(None)` on stub stores so callers fall back to
    /// per-row reads.
    fn batch_page_enrichment(
        &self,
        _records: &[RunRecord],
    ) -> Result<Option<PageEnrichment>, StoreError> {
        Ok(None)
    }

    /// The open `active` or `silent` Runs whose model calls are parked: an
    /// Operator's hold, or a breach latched under `pause` on a Run that owns
    /// no process, on them or on a Run above them, or a paused agent above
    /// them. The sweep spares them.
    fn parked_runs(&self) -> Result<std::collections::HashSet<RunId>, StoreError>;

    /// The open `active` or `silent` Runs that own no process and have, at
    /// any depth beneath them through open Runs, one that is in use: activity
    /// at or after `active_since`, a Lease that has not lapsed at `now`,
    /// status `held`, or in `parked` ([`Self::parked_runs`]). Each with its
    /// status. The sweep spares them. Reads open Runs only.
    fn runs_kept_from_below(
        &self,
        active_since: &str,
        now: &str,
        parked: &std::collections::HashSet<RunId>,
    ) -> Result<std::collections::HashMap<RunId, crate::domain::RunStatus>, StoreError>;

    /// Every open Run beneath `root`, of any instance, through open Runs
    /// only, at most [`crate::domain::MAX_RUN_NESTING`] levels down.
    fn open_descendant_runs(&self, root: &RunId) -> Result<Vec<RunRecord>, StoreError>;

    /// Whether a Run can send a call through the metering proxy (a wire
    /// path, a Lease, or an active Run Key), so a hold or a `pause` above it
    /// can park one. `false` for a Run with no row.
    fn reaches_proxy(&self, run_id: &RunId) -> Result<bool, StoreError>;

    /// Whether any open Run beneath `root` (through open Runs only, at most
    /// [`crate::domain::MAX_RUN_NESTING`] levels) can send a call through the
    /// proxy, in one read: [`Self::reaches_proxy`]'s test, except that an
    /// `observed` Run counts only with a wire path or an active Run Key (its
    /// Lease is its telemetry's heartbeat).
    fn any_open_descendant_reaches_proxy(&self, root: &RunId) -> Result<bool, StoreError>;

    /// The Lease term, in seconds, a lift renews a lapsed Lease for (the
    /// engine's `LeaseOptions::lease_secs`).
    fn lease_term_secs(&self) -> u64;

    /// Record which announce credential created a Run (story 23-2), by its
    /// token hash.
    fn set_run_created_by(&self, run_id: &RunId, hash: &[u8]) -> Result<(), StoreError>;

    /// The announce credential's hash that created a Run, if one did.
    fn run_created_by(&self, run_id: &RunId) -> Result<Option<Vec<u8>>, StoreError>;

    /// How many of a Run's children have not ended.
    fn open_children(&self, run_id: &RunId) -> Result<u64, StoreError>;

    /// How many open Runs nest beneath `root` through open Runs, at any
    /// depth up to [`crate::domain::MAX_RUN_NESTING`] (story 23-2: the
    /// per-root cap).
    fn open_descendants(&self, root: &RunId) -> Result<u64, StoreError>;

    /// A Run's held-call figures (story 23-4): the parked count, the oldest
    /// parked call's start, and how its most recent held call ended.
    fn run_held(&self, run_id: &RunId)
        -> Result<(u64, Option<String>, Option<String>), StoreError>;

    /// A Run's verb disposition reasons (story 23-4): `hold`, `reject`, or
    /// `reroute <binding>/<route>`.
    fn run_disposition_reasons(&self, run_id: &RunId) -> Result<Vec<String>, StoreError>;

    /// Every non-ended Run (the snapshot's initial load).
    fn open_runs(&self) -> Result<Vec<RunRecord>, StoreError>;

    /// Make sure a run id the pipeline is about to latch has a Run row: an id
    /// with none (usage an older engine recorded under its own id after the
    /// upgrade) gets an `ended` placeholder, end cause `unregistered`, so the
    /// latch's reference holds and the usage commit never fails on it.
    fn ensure_run_row(&self, run_id: &RunId, instance: &InstanceName) -> Result<(), StoreError>;

    // Story 22-1: the credential port (`tokens`, schema v17). A hash leaves
    // the store layer only as a [`TokenHash`] (for the snapshot); every read
    // a surface renders is metadata.

    /// Insert one token row.
    fn insert_token(&self, token: &TokenRow) -> Result<(), StoreError>;

    /// The row for one hash — the in-transaction validity read every
    /// Caller-authorized job makes.
    fn token(&self, hash: &TokenHash) -> Result<Option<TokenRow>, StoreError>;

    /// Move one token to `state` (`retired` or `revoked`) at `at`, with its
    /// cause. Only an `active` row moves; returns whether it did.
    fn set_token_state(
        &self,
        hash: &TokenHash,
        state: TokenState,
        at: &str,
        cause: &str,
    ) -> Result<bool, StoreError>;

    /// Move one `retired` token (a used refresh credential) to `revoked`
    /// at `at`, with its cause: once revoked, presenting it again is a plain
    /// refusal, never reuse. Returns whether it moved.
    fn revoke_retired(&self, hash: &TokenHash, at: &str, cause: &str) -> Result<bool, StoreError>;

    /// A Run's active tokens, oldest first.
    fn active_tokens(&self, run_id: &RunId) -> Result<Vec<TokenRow>, StoreError>;

    /// Every token of a Run, any state, oldest first (the metadata listing
    /// and the cascade's roots).
    fn run_tokens(&self, run_id: &RunId) -> Result<Vec<TokenRow>, StoreError>;

    /// Every ACTIVE token whose `issued_by` chain starts at one of `roots`
    /// (the cascade walk: recursive over `issued_by_hash`), oldest first.
    fn active_issued_under(&self, roots: &[TokenHash]) -> Result<Vec<TokenRow>, StoreError>;

    /// Every RETIRED token (a used refresh credential) on the same walk as
    /// [`Self::active_issued_under`], oldest first.
    fn retired_issued_under(&self, roots: &[TokenHash]) -> Result<Vec<TokenRow>, StoreError>;

    /// Every active Run Key and announce credential of a non-ended Run (the
    /// snapshot's key index at open).
    fn active_key_rows(&self) -> Result<Vec<TokenRow>, StoreError>;

    /// Record a process-owning Run's upstream base URL (story 23-1).
    fn set_run_upstream(&self, run_id: &RunId, upstream: Option<&str>) -> Result<(), StoreError>;

    /// Record a Run's custody row (story 22-2, its launch job): the state
    /// (`on`/`off`), the reason (`held`/`no-held-key`/`opted-out`), the
    /// origin frozen for the Run's life and the `secret:NAME` reference —
    /// references only, never a value.
    fn set_run_custody(
        &self,
        run_id: &RunId,
        custody: Option<RunCustodyRow>,
    ) -> Result<(), StoreError>;

    /// A Run's stored custody row (story 22-2): the relaunch freeze check
    /// and the listing's custody field. `None` when the Run predates
    /// custody (`pre-custody`) or stores none.
    fn run_custody(&self, run_id: &RunId) -> Result<Option<RunCustodyRow>, StoreError>;

    /// Record a Run's bypass detection slice (story 22-4, schema v28).
    fn set_run_bypass(&self, run_id: &RunId, row: &RunBypassRow) -> Result<(), StoreError>;

    /// A Run's stored bypass detection slice (story 22-4); `None` for an
    /// unknown Run. A row never reported reads `unreported` with no hosts.
    fn run_bypass(&self, run_id: &RunId) -> Result<Option<RunBypassRow>, StoreError>;

    /// The Run Keys revoked at or after `since` (RFC 3339), newest first,
    /// at most `limit` (story 23-1: the recently-revoked set at open).
    fn recently_revoked_keys(
        &self,
        since: &str,
        limit: usize,
    ) -> Result<Vec<TokenHash>, StoreError>;

    /// What a Run's snapshot entry carries beyond its row (story 23-1):
    /// the disposition from its latch rows, its recorded upstream and its
    /// identity.
    fn entry_extras(
        &self,
        run_id: &RunId,
    ) -> Result<crate::domain::runs::snapshot::EntryExtras, StoreError>;
}

/// One stored credential (story 22-1, `tokens`): its hash and metadata,
/// never its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TokenRow {
    pub hash: TokenHash,
    pub token_id: String,
    pub class: TokenClass,
    pub run_id: RunId,
    pub launch_generation: Option<u64>,
    pub paired_hash: Option<TokenHash>,
    pub issued_by_hash: Option<TokenHash>,
    pub custody_eligible: bool,
    pub state: TokenState,
    pub issued_at: String,
    pub revoked_at: Option<String>,
    pub revoke_cause: Option<String>,
}

/// One Run's bypass detection slice (story 22-4, schema v28): host names
/// and a state only — never an address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunBypassRow {
    /// `unreported`, `active` or `unavailable`.
    pub detection: String,
    /// Why detection is `unavailable`.
    pub reason: Option<String>,
    /// The listed hosts its tree reached directly, sorted, at most
    /// [`crate::domain::bypass::MAX_BYPASS_HOSTS_PER_RUN`].
    pub hosts: Vec<String>,
}

/// One stored Run custody row (story 22-2, schema v19): what a launch froze
/// on its Run. References only — `key_ref` is a `secret:NAME` string, never
/// a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunCustodyRow {
    /// `on` or `off`.
    pub state: String,
    /// `held`, `no-held-key` or `opted-out` (`pre-custody` is the honest
    /// derivation for a row that stores none).
    pub reason: String,
    /// The canonical origin frozen at start, when custody is on.
    pub origin: Option<String>,
    /// The `secret:NAME` reference, when a key is held.
    pub key_ref: Option<String>,
}
