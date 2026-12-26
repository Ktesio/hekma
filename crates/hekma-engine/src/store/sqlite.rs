//! SQLite [`StateStore`] implementation (spine AD-6).
//!
//! One database holds all registry + lifecycle state. Opened with the ratified
//! pragmas: `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`.
//! SQLite is bundled (compiled from source via `libsqlite3-sys`) so there is
//! no system-SQLite dependency — good for Windows CI.
//!
//! ## Schema & migration
//!
//! Schema version is tracked with `PRAGMA user_version` (chosen over a `_meta`
//! table for simplicity — no extra table, atomic with the connection). On open,
//! the migrator STEPS from the DB's current `user_version` up to
//! [`SCHEMA_VERSION`], applying each version's DDL in order. Each step is ONE
//! `BEGIN IMMEDIATE` transaction covering BOTH the step's DDL and its
//! `user_version` stamp (story 11-3, B3): a process death mid-step rolls the
//! whole step back, so a crashed migration leaves the DB at the last COMPLETED
//! version and the reopen re-runs only the steps it still needs. The CREATE
//! statements are `IF NOT EXISTS`, so a DB frozen by the PRE-TRANSACTIONAL
//! migrator before the last ALTER (DDL applied, stamp lost) reopens cleanly
//! instead of dying on "table already exists" — with one stated residual
//! boundary: a legacy freeze AFTER v3/v4's `ADD COLUMN` still fails the reopen
//! (SQLite has no `IF NOT EXISTS` for ADD COLUMN, so the re-run dies on
//! "duplicate column name"). That legacy state predates this migrator, is
//! unreachable for crashes under the transactional steps, and healing it would
//! need column probing — the fail-loud error is the honest contract (pinned by
//! `migration_legacy_freeze_in_the_alter_window_fails_loud`). Reopening an
//! existing DB is idempotent (already at the target → no DDL runs). Story 1-6
//! adds v2: the `agent_runtime`
//! write-ahead spawn-record table (AD-5/AD-6). Story 3-1 adds v3: the Usage
//! Ledger's `sequence` ordinal column + a `UNIQUE(instance_id, run_id,
//! sequence)` dedup index, so a replayed usage batch is a DB-level no-op
//! (AC-A). A DB ahead of this build is refused (forward-compat guard). Story
//! 14-6 adds v7: the Usage Ledger's additive `cached_tokens` +
//! `cached_micros_per_1m` columns (both NULLABLE — a pre-v7 row's cached count
//! is UNKNOWN, never a fabricated zero). Story 14-2 adds v8: the spawn
//! record's NULLABLE `acp_session_id` (the last established ACP session id —
//! NULL = never established, or a pre-v8 record).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

use super::run_store_sqlite::LegacySource;
use super::run_store_sqlite::NoLegacy;
use crate::domain::{
    AgentInstance, InstanceName, LifecycleState, Micros, Rate, RecordOutcome, RestartPolicy, RunId,
    UsageEvent, UsageTotals,
};
use crate::ports::{
    MemoryBacking, MemoryBackingKind, MemoryBackingTxn, ProcessFingerprint, RunStore, SpawnRecord,
    StateStore, StoreError,
};

/// Current schema version applied by this build.
///
/// v1: registry + lifecycle + Usage Ledger. v2 (story 1-6): the `agent_runtime`
/// write-ahead spawn-record table (AD-5). v3 (story 3-1): the Usage Ledger's
/// `sequence` dedup ordinal column + a `UNIQUE(instance_id, run_id, sequence)`
/// index (the no-double-count invariant, AC-A). v4 (story 3-3): two NULLABLE
/// per-event effective-Rate columns (`input_micros_per_1m`/`output_micros_per_1m`)
/// so historical dollars keep the Rate in force when consumed — no retroactive
/// repricing (AC-A). A NULL rate means "no Rate configured at commit" → that event
/// contributes $0 to the derived cost. v5 (story 5-1, AD-11): the
/// `agent_memory_backing` table — one Memory Backing attachment row per instance
/// as TYPED columns (never a JSON blob, DC-2), UNIQUE on the instance FK with
/// `ON DELETE CASCADE`. v6 (story 12-1 AMENDMENT): the spawn record's `detached`
/// flag. v7 (story 14-6, D8): two NULLABLE `usage_events` columns —
/// `cached_tokens` (the event's cached-token subset under the INPUT-INCLUSIVE
/// invariant; NULL = a pre-v7 row whose cached count is UNKNOWN) and
/// `cached_micros_per_1m` (the cached-token Rate in force at commit, the v4
/// no-retro-repricing pattern extended to the new price; NULL = unset → cached
/// tokens price at that row's stored input rate). The dedup UNIQUE key
/// `(instance_id, run_id, sequence)` is UNCHANGED. v8 (story 14-2, D4): the
/// spawn record's NULLABLE `acp_session_id` — the last ACP session id the
/// engine established for the instance, persisted so the NEXT start can offer
/// it back via `session/load` (the resumed session; the ACP transport itself
/// is a pipe pair that dies with the engine that held it, so the resume rides
/// the next handshake, not the adopted process). NULL = a pre-v8 record, or no
/// session established yet. Not part of any key; no column renamed/removed.
/// v9 (story 15-2): the spawn record's NULLABLE `run_id` — the Run identity
/// (spine AD-7) the start path minted for this spawn, committed WITH the
/// write-ahead record so ADOPTION can RESUME the Run instead of minting a
/// fresh one per command (per-run budgets/usage and the breach latch then
/// survive across the N commands of a detached instance's life). NULL = a
/// pre-v9 record (adoption mints + writes back + one-time note), or a
/// policy/settle pid-0 seed row (no current Run). Not part of any key; no
/// column renamed/removed.
/// v12 (story 21-1, AD-27): the store writer's tables — see
/// [`super::run_store_sqlite::SCHEMA_V12`].
/// v13 (story 21-2, AD-25): the Run registry's tables and their backfill —
/// see [`super::runs_sqlite`].
/// v14 (story 21-9): `run_labels.origin`, each bound label's origin —
/// see [`super::runs_sqlite`].
/// v15 (story 21-3): Policies, the per-Run resolutions, and the FR-21
/// upgrade marker — see [`super::runs_sqlite`].
/// v16 (story 21-5): the Run listing's three partial indexes —
/// see [`super::runs_sqlite`].
/// v17 (story 22-1): `tokens`, the credential hashes and their metadata —
/// see [`super::tokens_sqlite`].
/// v18 (story 23-1): the shared proxy's tables — see
/// [`super::proxy_sqlite`].
/// v19 (story 22-2): the Run custody columns —
/// `runs.custody_state`/`custody_reason`/`custody_origin`/`custody_key_ref`
/// (additive, no backfill: a Run live at upgrade honestly reads
/// `pre-custody`) — see [`super::runs_sqlite`].
/// v20 (story 23-2): Leases — `runs.last_activity_at`
/// (seeded with the migration's time for open Runs), `created_by_hash`, and the two
/// partial indexes the sweeper reads (`lease_expires_at` exists since v13) — see [`super::runs_sqlite`].
/// v21 (story 23-3): `telemetry_counters`, the last cumulative token count
/// inbound telemetry reported per (Run, token type) — see
/// [`super::runs_sqlite`].
/// v22 (story 23-4): wire dispositions — `run_dispositions` (the verb
/// hold/reject/reroute reasons) and the held-call columns on `runs` — see
/// [`super::runs_sqlite`].
/// v23 (story 21-8): the outbound identity-header switch —
/// `proxy_state.identity_headers` (the root, on by default) and
/// `run_bindings.identity_headers` (the per-binding override) — see
/// [`super::runs_sqlite`].
/// v28 (story 22-4): each Run's bypass detection slice —
/// `runs.bypass_detection` (`unreported` for every existing row),
/// `bypass_reason` and `bypass_hosts` (additive, no backfill).
/// v29 (story 24-3): the host posture row — `host_state` (see
/// [`super::host_sqlite`]).
/// v30 (story 23-2): the Operator's sweep settings — `lease_settings` (see
/// [`super::lease_sqlite`]).
/// v31: `compacted_runs.priced`, whether a compacted Run was priced (one
/// way; a pre-v31 summary with a cost is priced, a zero one stays unknown)
/// — see [`super::retention_sqlite`].
/// v32: `run_latches.pause_outcome`, what became of a `pause` latched on an
/// agent's own Run (additive; every existing latch reads as pending) — see
/// [`super::runs_sqlite`].
/// v33 (Phase 3B): partial indexes `idx_runs_open_parent` (speeds up
/// descendant walks without scanning ended history) and `idx_runs_open_silent`
/// (O(1) candidate check in the Lease sweeper) — see [`super::runs_sqlite`].
pub(crate) const SCHEMA_VERSION: i64 = 34;

/// Schema v1 DDL: registry+lifecycle table and the append-only Usage Ledger.
///
/// `usage_events` froze its columns per AD-7's minimum UsageEvent fields in Epic
/// 1; story 3-1 POPULATES it (and adds a `sequence` column + dedup index as the
/// additive v3 step below — no breaking change). `ON DELETE CASCADE` +
/// `foreign_keys=ON` makes removing an instance clean up its ledger rows
/// automatically.
const SCHEMA_V1: &str = "\
CREATE TABLE IF NOT EXISTS agent_instances (
    id           INTEGER PRIMARY KEY,
    name         TEXT NOT NULL UNIQUE,
    kind         TEXT NOT NULL,
    state        TEXT NOT NULL,
    agent_home   TEXT NOT NULL,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS usage_events (
    id              INTEGER PRIMARY KEY,
    instance_id     INTEGER NOT NULL REFERENCES agent_instances(id) ON DELETE CASCADE,
    run_id          TEXT NOT NULL,
    input_tokens    INTEGER NOT NULL,
    output_tokens   INTEGER NOT NULL,
    metering_source TEXT NOT NULL,
    occurred_at     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_usage_events_instance ON usage_events(instance_id);
";

/// Schema v2 DDL (story 1-6): the write-ahead spawn-record table (spine AD-5).
///
/// One row per SUPERVISED instance, keyed by `instance_id` (UNIQUE, FK with
/// `ON DELETE CASCADE` so removing an instance drops its record). Holds the
/// process fingerprint (`pid` + opaque `start_time`), the per-instance Restart
/// Policy (AD-15), the consecutive-failure `restart_count` (survives an engine
/// restart), and the `last_known_cause`. The row EXISTS only while the instance
/// is supervised (`running`/`paused`); a clean stop deletes it, so a
/// normally-stopped instance is never later adopted/failed as an orphan.
const SCHEMA_V2: &str = "\
CREATE TABLE IF NOT EXISTS agent_runtime (
    id               INTEGER PRIMARY KEY,
    instance_id      INTEGER NOT NULL UNIQUE REFERENCES agent_instances(id) ON DELETE CASCADE,
    pid              INTEGER NOT NULL,
    start_time       INTEGER NOT NULL,
    restart_policy   TEXT NOT NULL,
    restart_count    INTEGER NOT NULL DEFAULT 0,
    last_known_cause TEXT
);
";

/// Schema v3 DDL (story 3-1): the Usage Ledger's replay-dedup discipline (spine
/// AD-6/AD-7, AC-A).
///
/// ADDITIVE over the frozen v1 `usage_events` columns: add a `sequence` ordinal
/// column (the agent-supplied, per-Run-monotonic key) DEFAULT 0 so any pre-
/// existing rows migrate cleanly, then a `UNIQUE(instance_id, run_id, sequence)`
/// index. The index makes "no double-count on replay" a DATABASE INVARIANT: a
/// re-delivered event hits the constraint and `record_usage_event` classifies it
/// as a duplicate replay (a no-op), exactly the way `classify_insert` maps a
/// `UNIQUE` violation for duplicate instance names. No column is renamed/removed,
/// so v1/v2 → v3 preserves every existing row.
const SCHEMA_V3: &str = "\
ALTER TABLE usage_events ADD COLUMN sequence INTEGER NOT NULL DEFAULT 0;
CREATE UNIQUE INDEX IF NOT EXISTS idx_usage_events_dedup
    ON usage_events(instance_id, run_id, sequence);
";

/// Schema v4 DDL (story 3-3): the per-event EFFECTIVE-RATE columns for
/// no-retroactive-repricing (spine AD-6/AD-9, AC-A).
///
/// ADDITIVE over the frozen `usage_events` columns: two NULLABLE integer columns
/// carrying the input/output micro-dollar-per-1M-token Rate IN FORCE when the event
/// was committed. This is an ENGINE-SIDE ledger concern — the adapter-facing
/// [`UsageEvent`] wire type stays token-only (3-1 frozen, AD-6); the Rate is
/// stamped by the SOLE ledger writer (`record_usage_event`) from the config
/// resolved AT COMMIT. "The Rate in force when consumed" is then LITERAL: the
/// derived cost sums each row priced at ITS OWN stored Rate, so a later Rate change
/// re-prices FUTURE events only and NEVER re-walks history. A NULL pair (no Rate at
/// commit, or a pre-v4 row) contributes $0 (an honestly-absent dollar figure —
/// AC-B). No column is renamed/removed, so v1..v3 → v4 preserves every row (old
/// rows read as NULL rate = $0, exactly the honest "no Rate then" state).
const SCHEMA_V4: &str = "\
ALTER TABLE usage_events ADD COLUMN input_micros_per_1m INTEGER;
ALTER TABLE usage_events ADD COLUMN output_micros_per_1m INTEGER;
";

/// Schema v5 DDL (story 5-1): the Memory Backing attachment table (spine
/// AD-11/AD-6).
///
/// ADDITIVE: one new table, no existing column touched, so v1..v4 → v5 preserves
/// every row. `agent_runtime` (`SCHEMA_V2`) is the exact structural precedent —
/// one row per instance, UNIQUE FK, cascade. The attachment is METADATA only
/// (kind + when); the managed directory itself is a FILE inside the Agent Home
/// (AD-6 "memory dirs … are files inside the Agent Home — never blobs in the
/// DB"), and its CONTENTS are operator data the engine never copies or deletes.
/// `ON DELETE CASCADE` + `foreign_keys=ON` (set per-connection in `configure`)
/// makes removing an instance drop its attachment automatically.
const SCHEMA_V5: &str = "\
CREATE TABLE IF NOT EXISTS agent_memory_backing (
    id           INTEGER PRIMARY KEY,
    instance_id  INTEGER NOT NULL UNIQUE REFERENCES agent_instances(id) ON DELETE CASCADE,
    kind         TEXT NOT NULL,
    attached_at  TEXT NOT NULL
);
";

/// Schema v6 DDL (story 12-1 AMENDMENT, review loop 1): the spawn record's
/// detached-ness flag.
///
/// ADDITIVE over the frozen `agent_runtime` columns: one INTEGER boolean
/// column (`0`/`1`, `NOT NULL` with `DEFAULT 0` so pre-v6 rows read as the
/// supervised, non-detached shape they were — review round 2 fixed this
/// comment, which wrongly said "nullable"; the DDL was always NOT NULL).
/// Detached-ness must RIDE THE RECORD because it
/// is a cross-lifetime property: every later engine open re-adopts the live
/// detached process and must re-hold the handle DISARMED, or the first benign
/// intervening command's engine exit would kill the agent (the durable-detach
/// promise, story 12-1). No column is renamed/removed, so v1..v5 → v6 preserves
/// every row.
const SCHEMA_V6: &str = "\
ALTER TABLE agent_runtime ADD COLUMN detached INTEGER NOT NULL DEFAULT 0;
";

/// Schema v7 DDL (story 14-6, D8): the Usage Ledger's cached-token columns.
///
/// ADDITIVE over the frozen `usage_events` columns, following the v4
/// NULLABLE-column precedent exactly. TWO columns, because the cached PRICE
/// must ride the row beside the cached COUNT for the same no-retro-repricing
/// reason the v4 rate columns exist: the derived cost prices each row at the
/// Rate in force at ITS commit, and the cached rate is part of that Rate —
/// without the column, a later-set cached rate would silently re-price
/// history.
///
/// * `cached_tokens INTEGER` (NULLABLE) — the event's cached-token SUBSET of
///   `input_tokens` under the INPUT-INCLUSIVE invariant
///   (`0 <= cached_tokens <= input_tokens`, enforced by the parse layer).
///   NULL = a pre-v7 row (or an unknown count) — the honest absence a surface
///   renders as `—`, never a fabricated zero. NOT part of the dedup UNIQUE key
///   (the `(instance_id, run_id, sequence)` index is untouched).
/// * `cached_micros_per_1m INTEGER` (NULLABLE) — the cached-token Rate in
///   force at commit. NULL = unset at commit → the row's cached tokens price
///   at its stored INPUT rate (the conservative default: overstates, never
///   understates — AD-8).
///
/// No column is renamed/removed, so v1..v6 → v7 preserves every row (old rows
/// read as NULL = unknown cached / unset cached rate).
const SCHEMA_V7: &str = "\
ALTER TABLE usage_events ADD COLUMN cached_tokens INTEGER;
ALTER TABLE usage_events ADD COLUMN cached_micros_per_1m INTEGER;
";

/// Schema v8 DDL (story 14-2, D4): the spawn record's ACP session id.
///
/// ADDITIVE over the frozen `agent_runtime` columns, following the v6
/// (single-column ALTER on the same table) and v7 (NULLABLE honesty) patterns
/// exactly: ONE NULLABLE TEXT column.
///
/// * `acp_session_id TEXT` (NULLABLE) — the last ACP session id this engine
///   established for the instance, written by the start path at the point the
///   handshake establishes it (post-`session/new` / post-`session/load`).
///   NULL = a pre-v8 record, or no session was established. The id is the
///   durable input for the NEXT start's `session/load` resume offer (spine
///   AD-19: the ACP transport is a pipe pair that dies with the engine that
///   held it, so the session resume rides the next handshake — the adopted
///   PROCESS itself is not re-piped). NOT part of any UNIQUE key; the
///   `settle_spawn_record` retention re-seed (story 14-2) carries it onto the
///   pid-0 seed row across a stop/crash settle so a later start can still
///   offer it. No column is renamed/removed, so v1..v7 → v8 preserves every
///   row (old rows read as NULL = no session on record).
const SCHEMA_V8: &str = "\
ALTER TABLE agent_runtime ADD COLUMN acp_session_id TEXT;
";

/// Schema v9 DDL (story 15-2): the spawn record's Run id — the durable Run
/// identity (spine AD-7).
///
/// ADDITIVE over the frozen `agent_runtime` columns, following the v8
/// (single NULLABLE TEXT column on the same table) pattern exactly: ONE
/// NULLABLE TEXT column.
///
/// * `run_id TEXT` (NULLABLE) — the Run id the start/restart path minted for
///   this spawn, committed WITH the write-ahead record (before the process is
///   treated as supervised, AD-5's ordering). ADOPTION resumes it instead of
///   minting, which is what makes a detached instance ONE Run across the N
///   commands of its life: per-run token/dollar totals keep accumulating
///   under the same id, and an already-recorded breach for that Run is spent
///   (the latch seeds from breaches.log, which keys events by run_id). NULL =
///   a pre-v9 record (adoption mints + writes back + one-time note), or a
///   pid-0 policy/settle seed row (a stopped or never-started instance has no
///   current Run; the next `start` mints fresh and RESETS the latch — the
///   genuine-restart semantics are unchanged). NOT part of any UNIQUE key; no
///   column is renamed/removed, so v1..v8 → v9 preserves every row.
const SCHEMA_V9: &str = "\
ALTER TABLE agent_runtime ADD COLUMN run_id TEXT;
";

/// Schema v10 DDL (the live-owner adoption boundary): the spawn record's
/// SUPERVISING-OWNER fingerprint.
///
/// ADDITIVE over the frozen `agent_runtime` columns, following the v6/v8/v9
/// (nullable ALTERs on the same table) pattern exactly: TWO NULLABLE INTEGER
/// columns.
///
/// * `owner_pid INTEGER` (NULLABLE) — the pid of the ENGINE PROCESS that
///   spawned (or, after a cross-engine adoption, re-holds) the supervised
///   process. NULL = a pre-v10 record (written before the boundary existed)
///   or a spawn whose own start-time token could not be read — both keep the
///   pre-boundary adoption posture (adopt armed), never a refusal.
/// * `owner_start_time INTEGER` (NULLABLE) — the owner process's start-time
///   token (the same opaque per-OS unit `start_time` uses), the PID-reuse
///   guard for the owner: a recycled owner pid whose start-time differs is
///   NOT the recorded owner (dead for adoption purposes).
///
/// Read by `Engine::open`'s orphan adoption for every NON-detached record: a
/// LIVE owner that is not this process means the agent is supervised by a
/// live engine elsewhere, so the record is SKIPPED (never re-held armed —
/// the kill-on-drop teardown of a re-adopted handle was stopping other
/// processes' attached agents, e.g. `hekma agent list` killing an agent a
/// running `hekma serve` was supervising). A dead owner adopts exactly as
/// before (the story 1-6 crash-recovery contract is unchanged); the adopter
/// deliberately does NOT re-stamp the owner (see the note at the adoption
/// site in `reaper.rs`) — concurrent adoption is arbitrated by the v11
/// lease columns instead. Detached records ignore the owner
/// (their adoption is disarmed by the detach flag regardless). No column
/// renamed/removed, so v1..v9 → v10 preserves every row.
const SCHEMA_V10: &str = "\
ALTER TABLE agent_runtime ADD COLUMN owner_pid INTEGER;
ALTER TABLE agent_runtime ADD COLUMN owner_start_time INTEGER;
";

/// Schema v11 DDL (the adoption lease, issue #328): the spawn record's
/// ADOPTION-LEASE fingerprint — the durable answer to "which engine won the
/// race to re-adopt this dead-owner record?".
///
/// ADDITIVE over the frozen `agent_runtime` columns, following the
/// v6/v8/v9/v10 (nullable ALTERs on the same table) pattern exactly: TWO
/// NULLABLE INTEGER columns.
///
/// * `lease_pid INTEGER` (NULLABLE) — the pid of the ENGINE PROCESS that won
///   the compare-and-set to re-adopt the record (`try_acquire_adoption_
///   lease`). NULL = no live lease (a fresh spawn — the lease is adoption-
///   only — or a pre-v11 record).
/// * `lease_start_time INTEGER` (NULLABLE) — the leaseholder's start-time
///   token, the PID-reuse guard (a recycled leaseholder pid with a different
///   start-time is NOT the recorded leaseholder — it is a dead lease the
///   next adoption compare-and-sets over).
///
/// The lease arbitrates the CONCURRENT-OPEN race the live-owner boundary
/// (v10) could not see: two engines opening over a crashed owner's record
/// both passed the owner gate and both re-held armed kill-on-drop handles,
/// so whichever engine exited first killed the group out from under the
/// other (its own teardown then hit a no-op ESRCH). With the lease, the
/// adoption pass compare-and-sets BEFORE re-holding a handle: exactly one
/// engine adopts armed, the loser holds nothing and skips with a surfaced
/// diagnostic. The OWNER columns are deliberately untouched by adoption (the
/// v10 boundary stays scoped to the ORIGINAL spawning owner); a lease held
/// by a live engine skips exactly like a live owner does, and a dead or
/// stale lease is compare-and-set over (self-healing, no explicit release).
/// Detached records ignore the lease (disarmed adoption cannot arm the
/// race). No column renamed/removed, so v1..v10 → v11 preserves every row.
const SCHEMA_V11: &str = "\
ALTER TABLE agent_runtime ADD COLUMN lease_pid INTEGER;
ALTER TABLE agent_runtime ADD COLUMN lease_start_time INTEGER;
";

/// The AD-17 bounded-wait bound (story 15-6): how long a writer waits for
/// another process's write transaction before surfacing the typed
/// [`StoreError::Busy`]. 5000ms — the stop ladder's bounded-wait precedent
/// (`kt agent stop`'s default graceful window): long enough for a realistic
/// attach-vs-start collision to resolve, short enough to never feel hung.
/// Set as the connection's `busy_timeout` at open; named in
/// `docs/architecture.md`'s concurrency section.
pub(crate) const BUSY_TIMEOUT_MS: u64 = 5_000;

/// A SQLite-backed state store over a single connection.
///
/// One handle owns one connection. This story is single-threaded per handle
/// (no `Send + Sync` sharing requirement yet); story 1.4 decides pooling when
/// the engine goes async and blocking DB calls move to a blocking pool.
pub struct SqliteStore {
    conn: Connection,
    /// Story 24-4: the calls segment this (writer) connection has attached,
    /// so the writer can roll it on the UTC date boundary.
    pub(super) calls_head: std::sync::Mutex<super::calls_sqlite::CallsHead>,
    /// Where the calls store's own notices go (the engine's diagnostic sink,
    /// installed once the engine has one).
    pub(super) calls_diagnostics: super::calls_sqlite::DiagnosticSlot,
    /// The Lease term a lift renews a lapsed Lease for (the engine sets it
    /// on its writer's store at open).
    pub(super) lease_term: crate::domain::runs::lease::LeaseTerm,
}

/// The import notes a v12 upgrade produced (story 21-1): legacy event-file
/// lines that could not be imported, phrased for the engine's diagnostic
/// surface. Empty on every open that runs no v12 step.
pub(crate) type OpenNotes = Vec<String>;

impl SqliteStore {
    /// Open (creating if absent) the DB at `path`, set pragmas, and migrate.
    ///
    /// The parent directory must already exist — the registry facade creates
    /// the state dir before opening. Idempotent across reopens.
    #[cfg(test)]
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::open_with_legacy(path, &NoLegacy, &super::runs_sqlite::NoBreachDefault)
            .map(|(store, _notes)| store)
    }

    /// Open read-write and migrate, importing the pre-v12 event files from
    /// `legacy` if the v12 step runs (story 21-1) and reading the persisted
    /// config layers through `breach` if the v15 step runs (story 21-3).
    /// The store writer's open.
    pub(crate) fn open_with_legacy(
        path: &Path,
        legacy: &dyn LegacySource,
        breach: &dyn super::runs_sqlite::BreachDefaultSource,
    ) -> Result<(Self, OpenNotes), StoreError> {
        let conn = Connection::open(path).map_err(backend)?;
        Self::configure(&conn)?;
        let notes = migrate(&conn, legacy, breach)?;
        // Fold any usage row another writer left unfolded (an older engine
        // still running against this database after the upgrade).
        in_immediate_txn(&conn, || super::run_store_sqlite::fold_unfolded_rows(&conn))?;
        Ok((
            Self {
                conn,
                calls_head: Default::default(),
                calls_diagnostics: Default::default(),
                lease_term: Default::default(),
            },
            notes,
        ))
    }

    /// Open the Registry's READ-ONLY connection (story 21-1, AD-27): the DB
    /// must already be migrated (the writer opens first). `query_only` makes
    /// SQLite itself refuse every write on this connection, so a write that
    /// bypasses the store writer fails loudly instead of racing it.
    pub(crate) fn open_read_only(path: &Path) -> Result<Self, StoreError> {
        let conn = Connection::open(path).map_err(backend)?;
        Self::configure(&conn)?;
        conn.pragma_update(None, "query_only", "ON")
            .map_err(backend)?;
        Ok(Self {
            conn,
            calls_head: Default::default(),
            calls_diagnostics: Default::default(),
            lease_term: Default::default(),
        })
    }

    /// Open a database for a READ-ONLY engine (story 21-4,
    /// [`crate::Engine::open_read_only`]): `SQLITE_OPEN_READ_ONLY` (the file is
    /// never created) plus `query_only`, and no pragma that writes (the WAL
    /// switch is a writer's job). The schema is checked, never migrated: a
    /// database below [`SCHEMA_VERSION`] answers [`StoreError::NeedsMigration`]
    /// and one above it [`StoreError::SchemaTooNew`].
    pub(crate) fn open_existing_read_only(path: &Path) -> Result<Self, StoreError> {
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(backend)?;
        conn.busy_timeout(std::time::Duration::from_millis(BUSY_TIMEOUT_MS))
            .map_err(backend)?;
        conn.pragma_update(None, "query_only", "ON")
            .map_err(backend)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(backend)?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::SchemaTooNew {
                found: version,
                supported: SCHEMA_VERSION,
            });
        }
        if version < SCHEMA_VERSION {
            return Err(StoreError::NeedsMigration {
                found: version,
                current: SCHEMA_VERSION,
            });
        }
        Ok(Self {
            conn,
            calls_head: Default::default(),
            calls_diagnostics: Default::default(),
            lease_term: Default::default(),
        })
    }

    /// The empty fleet a READ-ONLY engine reads when no state database exists
    /// yet (story 21-4): an in-memory database at the current schema, then
    /// `query_only` — nothing is created on disk.
    pub(crate) fn open_empty_read_only() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory().map_err(backend)?;
        migrate(&conn, &NoLegacy, &super::runs_sqlite::NoBreachDefault)?;
        conn.pragma_update(None, "query_only", "ON")
            .map_err(backend)?;
        Ok(Self {
            conn,
            calls_head: Default::default(),
            calls_diagnostics: Default::default(),
            lease_term: Default::default(),
        })
    }

    /// The connection, for the sibling Run-scale implementation.
    pub(super) fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Open an in-memory DB (unit tests that do not need a file). Migrated.
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory().map_err(backend)?;
        Self::configure(&conn)?;
        migrate(&conn, &NoLegacy, &super::runs_sqlite::NoBreachDefault)?;
        Ok(Self {
            conn,
            calls_head: Default::default(),
            calls_diagnostics: Default::default(),
            lease_term: Default::default(),
        })
    }

    /// Apply the AD-6 connection pragmas.
    ///
    /// `foreign_keys` is OFF by default in SQLite and must be enabled on every
    /// connection. `journal_mode=WAL` is a persistent DB property but is set
    /// here so a freshly created file adopts it immediately. Story 15-6 adds
    /// the `busy_timeout` (absent repo-wide before it — the AI-63a sweep's
    /// only genuine pragma gap): a concurrent writer degrades to the
    /// [`BUSY_TIMEOUT_MS`] bounded wait and then the TYPED
    /// [`StoreError::Busy`], never an instant raw `SQLITE_BUSY`.
    ///
    /// ORDER (review round 1): the `busy_timeout` installs FIRST, before the
    /// `journal_mode=WAL` pragma. Entering WAL can itself need the write lock
    /// (it writes the DB header), so on a FIRST open that races another
    /// process's write transaction the WAL pragma would return an instant
    /// `SQLITE_BUSY` with no busy handler installed — bypassing the typed
    /// bounded-wait contract at exactly the moment it exists for. With the
    /// handler installed first, that race degrades to the bounded wait and
    /// the typed error like every other writer collision.
    fn configure(conn: &Connection) -> Result<(), StoreError> {
        // Story 15-6: the AD-17 bounded-wait bound. rusqlite installs the
        // busy handler directly; every subsequent blocked write (including a
        // `BEGIN IMMEDIATE` that loses the race for the write lock, and the
        // WAL pragma below) waits this long before surfacing
        // [`StoreError::Busy`].
        conn.busy_timeout(std::time::Duration::from_millis(BUSY_TIMEOUT_MS))
            .map_err(backend)?;
        // WAL returns the resulting mode as a row; query_row consumes it.
        let mode: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
            .map_err(backend)?;
        if !mode.eq_ignore_ascii_case("wal") {
            // In-memory DBs report "memory" and cannot use WAL; that is fine
            // for tests. A file DB that failed to enter WAL is a real problem.
            if !mode.eq_ignore_ascii_case("memory") {
                return Err(StoreError::Backend(format!(
                    "expected WAL journal mode, got '{mode}'"
                )));
            }
        }
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(backend)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(backend)?;
        // Keep temporary B-trees (sorting/GROUP BY) in memory instead of
        // spilling temp files to disk.
        let _ = conn.pragma_update(None, "temp_store", "MEMORY");
        // Cap WAL file growth at 64 MiB after checkpoints so long-lived hosts
        // never grow state.db-wal unboundedly on disk.
        conn.pragma_update(None, "journal_size_limit", 64 * 1024 * 1024i64)
            .map_err(backend)?;
        Ok(())
    }

    /// Best-effort passive WAL checkpoint (non-blocking to concurrent readers),
    /// called periodically during retention to reclaim WAL pages.
    pub(crate) fn checkpoint_wal_passive(&self) {
        let _ = self
            .conn
            .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()));
    }

    /// Look up the internal row id for a name (used to scope ledger queries).
    pub(super) fn instance_id(&self, name: &InstanceName) -> Result<Option<i64>, StoreError> {
        self.conn
            .query_row(
                "SELECT id FROM agent_instances WHERE name = ?1",
                [name.as_str()],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(backend)
    }

    /// Test-only fault injection: install a `BEFORE DELETE` trigger that aborts
    /// every delete on `agent_instances`, so [`StateStore::delete_instance`]
    /// fails deterministically. Used to exercise the registration rollback's
    /// orphan-row branch (the compensating delete failing) portably, without a
    /// mock store. Inserts still succeed.
    #[cfg(test)]
    pub(crate) fn break_deletes_for_test(&self) {
        self.conn
            .execute_batch(
                "CREATE TRIGGER block_delete BEFORE DELETE ON agent_instances \
                 BEGIN SELECT RAISE(ABORT, 'delete blocked for test'); END",
            )
            .expect("install delete-blocking trigger");
    }

    /// The committed [`UsageEvent`] ROWS for an instance, in COMMIT ORDER
    /// (story 10-3: the resync helper's ledger read) — one struct per
    /// `usage_events` row, ordered by the rows' insertion order (`rowid`), the
    /// same order the commit choke point appended them in and therefore the
    /// same order the 7-2 bus published them. An absent instance (or one with
    /// no rows) reads as an empty vec. Read-only — never mutates the ledger.
    ///
    /// Deliberately an INHERENT method, not a [`StateStore`] trait method: the
    /// trait is the published port surface (frozen since the v0.7.0 freeze —
    /// adding a required method would be a semver break for its implementors),
    /// and this read has exactly one caller, the engine-internal registry
    /// (which holds the concrete store).
    pub(crate) fn usage_events(&self, name: &InstanceName) -> Result<Vec<UsageEvent>, StoreError> {
        // An absent instance has no rows (mirrors count_usage_events).
        let Some(id) = self.instance_id(name)? else {
            return Ok(Vec::new());
        };
        // COMMIT ORDER is the rows' insertion order (`rowid` — SQLite assigns
        // monotonically on INSERT and the ledger is append-only: rows are never
        // updated or deleted in the shipping engine), i.e. the exact order the
        // commit choke point inserted them and the bus published them.
        let mut stmt = self
            .conn
            .prepare(
                "SELECT run_id, input_tokens, output_tokens, metering_source, sequence, \
                 occurred_at, cached_tokens, call_id FROM usage_events WHERE instance_id = ?1 \
                 ORDER BY rowid",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map([id], |row| {
                Ok(UsageEvent {
                    // The instance name round-trips from the lookup (the
                    // column itself is the FK's `agent_instances.id`, not a
                    // string).
                    instance: Some(name.as_str().to_string()),
                    call_id: row.get::<_, Option<String>>(7)?,
                    run_id: RunId::from_wire(row.get::<_, String>(0)?),
                    // The store clamps on WRITE (saturating into the signed
                    // column), so a stored count is always a faithful u64 —
                    // mirror the `.max(0)` read discipline the totals use
                    // against any pre-clamping (pre-v3) row.
                    input_tokens: row.get::<_, i64>(1)?.max(0) as u64,
                    output_tokens: row.get::<_, i64>(2)?.max(0) as u64,
                    // Story 14-6: a NULL cached column (a pre-v7 row) reads as
                    // the UNKNOWN absence (None), never a fabricated zero.
                    cached_tokens: row.get::<_, Option<i64>>(6)?.map(|c| c.max(0) as u64),
                    metering_source: row.get::<_, String>(3)?,
                    sequence: row.get::<_, i64>(4)?.max(0) as u64,
                    occurred_at: row.get::<_, String>(5)?,
                })
            })
            .map_err(backend)?;
        let mut events = Vec::new();
        for row in rows {
            events.push(row.map_err(backend)?);
        }
        Ok(events)
    }

    /// Test-only fault injection: DROP the `agent_instances` table so every
    /// subsequent read/write of it fails with a SQL error. Used to exercise the
    /// config surface's store-error arms (`require_instance`'s
    /// [`StoreError`]-mapping branch) deterministically, without a mock store —
    /// mirrors [`SqliteStore::break_deletes_for_test`]. Irreversible for the
    /// connection; call it last in a test.
    #[cfg(test)]
    pub(crate) fn break_instance_reads_for_test(&self) {
        self.conn
            .execute_batch("DROP TABLE agent_instances")
            .expect("drop agent_instances for test");
    }
}

/// Run any outstanding migrations to bring the DB to [`SCHEMA_VERSION`].
///
/// Forward compatibility: a DB whose `user_version` is *ahead* of
/// [`SCHEMA_VERSION`] was written by a newer ktesio. We refuse it with
/// [`StoreError::SchemaTooNew`] rather than skip the DDL and stamp the version
/// back down — the old behavior silently downgraded a forward schema.
fn migrate(
    conn: &Connection,
    legacy: &dyn LegacySource,
    breach: &dyn super::runs_sqlite::BreachDefaultSource,
) -> Result<OpenNotes, StoreError> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(backend)?;

    if version > SCHEMA_VERSION {
        return Err(StoreError::SchemaTooNew {
            found: version,
            supported: SCHEMA_VERSION,
        });
    }

    // Step up one version at a time, applying each version's DDL in order. A DB
    // already at SCHEMA_VERSION runs no DDL (idempotent reopen). Each step is
    // additive and CRASH-ATOMIC (story 11-3, B3): the step's DDL and its
    // `user_version` stamp commit together inside one `BEGIN IMMEDIATE`
    // transaction, so a process death mid-step rolls the whole step back and
    // the DB stays at the last COMPLETED version — a reopened migration re-runs
    // exactly the steps it still needs, never a half-applied one. The CREATE
    // statements are additionally `IF NOT EXISTS`, so a DB frozen by the older
    // batch-then-stamp migrator (DDL applied, final stamp lost — its crash
    // window left `user_version` at 0 with the v1 objects already on disk)
    // reopens cleanly instead of dying on "table already exists". The ADD
    // COLUMN steps keep no such tolerance: under THIS migrator a column-already-
    // added state is unreachable (the ALTER and its stamp commit or roll back
    // together) — but a LEGACY freeze in the v3/v4 ALTER window (old migrator,
    // `user_version` 0 with the column already on disk) still fails the reopen
    // on "duplicate column name". That state predates this migrator; the
    // fail-loud error is the documented contract (see the module doc and
    // `migration_legacy_freeze_in_the_alter_window_fails_loud`), not a silent
    // mis-recovery.
    if version < 1 {
        migrate_step(conn, 1, SCHEMA_V1)?;
    }
    if version < 2 {
        migrate_step(conn, 2, SCHEMA_V2)?;
    }
    if version < 3 {
        migrate_step(conn, 3, SCHEMA_V3)?;
    }
    if version < 4 {
        migrate_step(conn, 4, SCHEMA_V4)?;
    }
    if version < 5 {
        migrate_step(conn, 5, SCHEMA_V5)?;
    }
    if version < 6 {
        migrate_step(conn, 6, SCHEMA_V6)?;
    }
    if version < 7 {
        migrate_step(conn, 7, SCHEMA_V7)?;
    }
    if version < 8 {
        migrate_step(conn, 8, SCHEMA_V8)?;
    }
    if version < 9 {
        migrate_step(conn, 9, SCHEMA_V9)?;
    }
    if version < 10 {
        migrate_step(conn, 10, SCHEMA_V10)?;
    }
    if version < 11 {
        migrate_step(conn, 11, SCHEMA_V11)?;
    }
    // Story 21-1: v12 imports the legacy event files inside its own step
    // transaction (DDL + import + stamp, crash-atomic like every step).
    let mut notes = Vec::new();
    if version < 12 {
        notes = super::run_store_sqlite::migrate_v12(conn, legacy)?;
    }
    // Story 21-2: v13 adds the Run tables and backfills the run ids already
    // recorded (one crash-atomic step).
    if version < 13 {
        super::runs_sqlite::migrate_v13(conn)?;
    }
    // Story 21-9: v14 records each bound label's origin, backfilling
    // `config` (one crash-atomic step).
    if version < 14 {
        super::runs_sqlite::migrate_v14(conn)?;
    }
    // Story 21-3: v15 adds Policies, the per-Run resolutions, and the FR-21
    // breach-default upgrade's pending list (one crash-atomic step; the
    // config.toml writes and the closing transaction run after the writer
    // opens — see the registry's finish pass).
    if version < 15 {
        super::runs_sqlite::migrate_v15(conn, breach)?;
    }
    // Story 21-5: v16 adds the Run listing's three partial indexes (one
    // crash-atomic step, additive DDL only).
    if version < 16 {
        super::runs_sqlite::migrate_v16(conn)?;
    }
    // Story 22-1: v17 adds `tokens` and its three indexes (one crash-atomic
    // step, additive DDL only, no backfill).
    if version < 17 {
        super::tokens_sqlite::migrate_v17(conn)?;
    }
    // Story 23-1: v18 adds the shared proxy's bindings, routes, binding
    // credentials, the Run upstream and the sticky port, and re-keys the
    // Run rollup by run id (one crash-atomic step, one-way).
    if version < 18 {
        super::proxy_sqlite::migrate_v18(conn)?;
    }
    // Story 22-2: v19 adds the Run custody columns (one crash-atomic step,
    // additive ALTER TABLEs only, no backfill — `pre-custody` is the honest
    // default for existing rows).
    if version < 19 {
        super::runs_sqlite::migrate_v19(conn)?;
    }
    if version < 20 {
        super::runs_sqlite::migrate_v20(conn)?;
    }
    // Story 23-3: v21 adds the inbound-telemetry counters (one
    // crash-atomic step, one-way, no backfill).
    if version < 21 {
        super::runs_sqlite::migrate_v21(conn)?;
    }
    // Story 23-4: v22 adds the wire dispositions (one crash-atomic step,
    // one-way, no backfill).
    if version < 22 {
        super::runs_sqlite::migrate_v22(conn)?;
    }
    // Story 21-8: v23 adds the identity-header switch (one crash-atomic
    // step, one-way, no backfill: the root reads on, every binding inherits).
    if version < 23 {
        super::runs_sqlite::migrate_v23(conn)?;
    }
    // Story 24-4: v24 adds the retention windows, the compaction state and
    // the compacted Runs (one crash-atomic step, one-way, no backfill: no
    // row reads as the 7-day defaults).
    if version < 24 {
        super::retention_sqlite::migrate_v24(conn)?;
    }
    // Story 24-4: v25 adds the healthy-count covering index (one
    // crash-atomic step, additive).
    if version < 25 {
        super::retention_sqlite::migrate_v25(conn)?;
    }
    // Story 19-5: v26 adds the reconciliation submissions (additive).
    if version < 26 {
        super::reconcile_sqlite::migrate_v26(conn)?;
    }
    // Story 24-1: v27 records the Shim a process was launched through
    // (additive; NULL for every process held directly).
    if version < 27 {
        super::runs_sqlite::migrate_runs_step(
            conn,
            27,
            "ALTER TABLE agent_runtime ADD COLUMN shim_socket TEXT;\n\
             ALTER TABLE agent_runtime ADD COLUMN shim_launch_id TEXT;",
        )?;
    }
    // Story 22-4: v28 adds each Run's bypass detection slice (additive; an
    // existing Run honestly reads `unreported`).
    if version < 28 {
        super::runs_sqlite::migrate_runs_step(conn, 28, super::runs_sqlite::V28_DDL)?;
    }
    // Story 24-3: v29 adds the host posture row (additive; a directory
    // without one reads "unknown", and the next open adopts).
    if version < 29 {
        super::runs_sqlite::migrate_runs_step(conn, 29, super::host_sqlite::V29_DDL)?;
    }
    // Story 23-2 (the sweep ruling): v30 adds the Operator's sweep settings
    // (additive; no row reads as the engine's own windows and the `wire`
    // scope).
    if version < 30 {
        super::runs_sqlite::migrate_runs_step(conn, 30, super::lease_sqlite::V30_DDL)?;
    }
    // v31 records whether a compacted Run was priced (one way: a summary
    // with a cost is priced, a zero one stays unknown).
    if version < 31 {
        super::retention_sqlite::migrate_v31(conn)?;
    }
    // v32 records what became of a `pause` latched on an agent's own Run
    // (additive; NULL until the pause fails or an Operator resumes).
    if version < 32 {
        super::runs_sqlite::migrate_runs_step(conn, 32, super::runs_sqlite::V32_DDL)?;
    }
    // v33 adds partial indexes on open parent chains and open silent non-owner
    // Runs so the Lease sweeper and descendant walks avoid scanning ended history.
    if version < 33 {
        super::runs_sqlite::migrate_runs_step(conn, 33, super::runs_sqlite::V33_DDL)?;
    }
    // v34 adds rolling UTC time-window / binding rollups, per-Policy window
    // limits, and per-model rate tiers / pricing catalog provenance.
    if version < 34 {
        super::window_sqlite::migrate_v34(conn)?;
    }
    Ok(notes)
}

/// Apply ONE schema-version step atomically (story 11-3, B3): the step's DDL
/// and its `user_version = to_version` stamp run inside ONE `BEGIN IMMEDIATE`
/// transaction, so they commit together or not at all — a crash mid-step
/// cannot leave the DDL applied with the stamp missing. The last executed step
/// stamps [`SCHEMA_VERSION`], so a fully-migrated DB reads the target version
/// exactly as the previous single final stamp did. `PRAGMA user_version`
/// writes the database header through the pager and participates in the
/// transaction like any other write.
fn migrate_step(conn: &Connection, to_version: i64, ddl: &str) -> Result<(), StoreError> {
    conn.execute_batch(&format!(
        "BEGIN IMMEDIATE;\n{ddl}\nPRAGMA user_version = {to_version};\nCOMMIT;"
    ))
    .map_err(backend)
}

/// Test-only: create a state DB at schema v11 (the last pre-store-writer
/// version), for the v12 upgrade tests.
#[cfg(test)]
pub(crate) fn create_v11_for_test(path: &Path) -> Connection {
    let conn = Connection::open(path).expect("open a v11 test db");
    SqliteStore::configure(&conn).expect("configure");
    for (version, ddl) in [
        (1, SCHEMA_V1),
        (2, SCHEMA_V2),
        (3, SCHEMA_V3),
        (4, SCHEMA_V4),
        (5, SCHEMA_V5),
        (6, SCHEMA_V6),
        (7, SCHEMA_V7),
        (8, SCHEMA_V8),
        (9, SCHEMA_V9),
        (10, SCHEMA_V10),
        (11, SCHEMA_V11),
    ] {
        migrate_step(&conn, version, ddl).expect("a v11 step");
    }
    conn
}

/// Map an arbitrary `rusqlite::Error` into a backend [`StoreError`].
///
/// Story 15-6: `SQLITE_BUSY` is classified into the typed
/// [`StoreError::Busy`] (the AD-17 bounded-wait contract — the operator never
/// sees a raw `SQLITE_BUSY`/`database is locked` string), everything else
/// stays a [`StoreError::Backend`].
pub(super) fn backend(err: rusqlite::Error) -> StoreError {
    if let rusqlite::Error::SqliteFailure(e, _) = &err {
        if e.code == rusqlite::ErrorCode::DatabaseBusy {
            return StoreError::Busy {
                waited_ms: BUSY_TIMEOUT_MS,
            };
        }
    }
    StoreError::Backend(err.to_string())
}

/// Saturate-clamp a token `u64` into the signed `i64` a SQLite `INTEGER` column
/// stores (story 3-1 billing-corruption guard, C1/C2).
///
/// SQLite integers are signed-64 only. A raw `value as i64` on a `u64` above
/// `i64::MAX` (e.g. `u64::MAX`, or a buggy agent reporting a giant cumulative
/// counter) BIT-WRAPS to a NEGATIVE `i64` — which would poison the per-instance /
/// Run `SUM` and then be hidden by the read's `.max(0)` clamp (a silent
/// under-count). Clamping to `i64::MAX` instead makes a negative row impossible:
/// `i64::MAX` tokens (~9.2e18) is implausibly large for a real per-event count, so
/// the clamp loses nothing real. This is the SOLE conversion used to write a token
/// column — never a bare `as i64`.
pub(super) fn clamp_tokens(value: u64) -> i64 {
    value.min(i64::MAX as u64) as i64
}

/// Classify an insert failure: a `UNIQUE` (or primary-key) constraint
/// violation becomes [`StoreError::DuplicateName`]; any other constraint
/// violation (or non-constraint failure) falls through to a backend error.
///
/// Matching the *extended* result code (not just the primary
/// `ConstraintViolation` class) keeps unrelated constraint failures — a
/// future `CHECK`, `NOT NULL`, or foreign-key violation — from masquerading
/// as a duplicate-name error.
fn classify_insert(err: rusqlite::Error, name: &str) -> StoreError {
    if let rusqlite::Error::SqliteFailure(inner, _) = &err {
        let ext = inner.extended_code.get();
        if ext == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
            || ext == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
        {
            return StoreError::DuplicateName {
                name: name.to_string(),
            };
        }
    }
    backend(err)
}

/// Classify a `usage_events` insert failure (story 3-1, AC-A). A
/// `UNIQUE(instance_id, run_id, sequence)` violation means the event's dedup key
/// already exists — a re-delivered batch — so it maps to
/// `Some(RecordOutcome::DuplicateReplay)` (a no-op, the no-double-count invariant),
/// mirroring how [`classify_insert`] maps a duplicate-name `UNIQUE`. Any OTHER
/// failure (a non-unique constraint, a SQL error) maps to `None`, which the caller
/// surfaces as a backend error — the same discipline
/// [`non_unique_constraint_maps_to_backend_not_duplicate`] guards for names.
pub(super) fn classify_usage_insert(err: &rusqlite::Error) -> Option<RecordOutcome> {
    if let rusqlite::Error::SqliteFailure(inner, _) = err {
        let ext = inner.extended_code.get();
        if ext == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
            || ext == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
        {
            return Some(RecordOutcome::DuplicateReplay);
        }
    }
    None
}

/// Sum the `(input_tokens, output_tokens, cached_tokens)` columns of a
/// per-instance/Run scope into [`UsageTotals`], with SATURATING `u64` semantics
/// (story 3-1 overflow-safe read, C1/C2) and the story-14-6 unknown-cached
/// propagation.
///
/// Deliberately NOT a SQL `SUM(...)`: SQLite's `SUM` over `INTEGER`s accumulates in
/// a signed `i64` and, on overflow, silently switches the result to a lossy
/// floating-point value — either way the surfaced number could go wrong (a
/// negative that the old `.max(0)` masked, or a float that loses low-order token
/// counts). Post the write-side `clamp_tokens` guard each row is already a
/// non-negative `i64`, so we read the rows and fold them in Rust with
/// `saturating_add` on `u64`: an astronomically large scope caps at `u64::MAX`
/// rather than wrapping or turning lossy. `stmt` is the caller's prepared statement
/// (the scope predicate + its bound params differ between cumulative and per-Run).
///
/// The cached rollup (14-6): a row with a NULL `cached_tokens` (a pre-v7 row)
/// has an UNKNOWN cached count — it poisons the scope's cached total into
/// `None` (the honest absence a surface renders as `—`), NEVER a fabricated
/// zero contribution. A scope with no rows at all keeps the truthful
/// `Some(0)` from [`UsageTotals::zero`].
#[cfg(test)]
fn sum_tokens_saturating(
    stmt: &mut rusqlite::Statement<'_>,
    params: impl rusqlite::Params,
) -> Result<UsageTotals, StoreError> {
    let rows = stmt
        .query_map(params, |row| {
            let input: i64 = row.get(0)?;
            let output: i64 = row.get(1)?;
            // Nullable cached column → Option (a pre-v7 row reads None = unknown).
            let cached: Option<i64> = row.get(2)?;
            // Each stored value is non-negative (clamp_tokens on write), so `.max(0)`
            // is belt-and-suspenders against a hand-written legacy row.
            Ok((
                input.max(0) as u64,
                output.max(0) as u64,
                cached.map(|c| c.max(0) as u64),
            ))
        })
        .map_err(backend)?;
    let mut totals = UsageTotals::zero();
    for row in rows {
        let (input, output, cached) = row.map_err(backend)?;
        totals.input_tokens = totals.input_tokens.saturating_add(input);
        totals.output_tokens = totals.output_tokens.saturating_add(output);
        match (cached, totals.cached_tokens) {
            (Some(c), Some(sum)) => totals.cached_tokens = Some(sum.saturating_add(c)),
            // One unknown-cached row makes the WHOLE scope's cached rollup
            // unknown — never a partial sum masquerading as complete.
            _ => totals.cached_tokens = None,
        }
    }
    Ok(totals)
}

/// Sum the DERIVED DOLLAR cost over a scope's rows, each row priced at ITS OWN
/// persisted Rate (story 3-3, no-retro-repricing AC-A) — the billing-safe read.
///
/// For each row: if BOTH rate columns are present (a Rate was in force at commit),
/// derive that row's cost via the pure [`cost_micros`] (round-half-up, `u128`
/// intermediate saturating — the SAME derivation enforcement uses); if either is
/// NULL (no Rate at commit, or a pre-v4 row), the row contributes [`Micros::ZERO`]
/// (an honestly-absent dollar figure — AC-B). The running sum saturates
/// ([`Micros::saturating_add`]) so an astronomically large cost caps rather than
/// wrapping. Deliberately NOT a SQL expression: the rounding + saturation are the
/// same pure Rust the evaluator trusts, so the Fleet cost + the enforced cost
/// AGREE exactly (FR-22 "totals equal the Usage Ledger"). `stmt` selects
/// `(input_tokens, output_tokens, input_micros_per_1m, output_micros_per_1m,
/// cached_tokens, cached_micros_per_1m)` — the two story-14-6 columns feed
/// [`crate::domain::cost_micros_with_cached`]: a row with a KNOWN cached subset prices its
/// non-cached remainder at its input rate and its cached subset at its OWN
/// stored cached rate (NULL cached rate → the conservative input-rate default;
/// NULL cached COUNT → the whole input at the input rate).
///
/// ## Rounding DIRECTION: per-row rounding ⇒ the total is an UPPER BOUND
///
/// The cost is summed PER ROW — each row's `cost_micros` rounds half-up at the
/// micro-dollar quantum INDEPENDENTLY, then the rounded micros are added. This is a
/// DELIBERATE per-event billing quantum, NOT an accident of iteration: it differs
/// (by at most a sub-cent-per-event bias) from pricing the scope's tokens
/// aggregated ONCE, and it always differs in ONE direction — UP. Because
/// round-half-up never rounds a positive value DOWN, the per-row total is `>=` the
/// single-aggregate-pricing of the identical tokens; it is an upper bound that NEVER
/// under-counts. (Pinned by `cost_totals_per_row_rounding_is_an_upper_bound`.)
///
/// The consequence is a SAFETY property, not a bug: the SAME per-row sum feeds both
/// [`super::super::domain::cost::CostEvaluator`] enforcement and the Fleet cost
/// DISPLAY, so the number a human sees and the number a cap is checked against are
/// byte-identical (they never disagree). And because the total only ever rounds UP,
/// a dollar Cost Cap can only ever breach MARGINALLY EARLY (by the accumulated
/// sub-cent bias) — never late, and never fail to breach a cost that genuinely
/// reached the cap. Erring toward the guardrail is the correct direction for a
/// spend limit.
#[cfg(test)]
fn sum_cost_saturating(
    stmt: &mut rusqlite::Statement<'_>,
    params: impl rusqlite::Params,
) -> Result<Micros, StoreError> {
    let rows = stmt
        .query_map(params, |row| {
            let input: i64 = row.get(0)?;
            let output: i64 = row.get(1)?;
            // Nullable rate columns → Option (a pre-v4 / no-Rate row reads None).
            let rate_input: Option<i64> = row.get(2)?;
            let rate_output: Option<i64> = row.get(3)?;
            // Story-14-6 columns: the nullable cached subset + the nullable
            // cached rate in force at commit (both NULL on a pre-v7 row).
            let cached: Option<i64> = row.get(4)?;
            let rate_cached: Option<i64> = row.get(5)?;
            Ok((
                input.max(0) as u64,
                output.max(0) as u64,
                rate_input,
                rate_output,
                cached.map(|c| c.max(0) as u64),
                rate_cached.map(|r| r.max(0) as u64),
            ))
        })
        .map_err(backend)?;
    let mut total = Micros::ZERO;
    for row in rows {
        let (input, output, rate_input, rate_output, cached, rate_cached) = row.map_err(backend)?;
        // Only a row with BOTH directions priced contributes a cost; else $0 (the
        // honest "no Rate when consumed" state — AC-B).
        if let (Some(ri), Some(ro)) = (rate_input, rate_output) {
            let mut rate = Rate::new(ri.max(0) as u64, ro.max(0) as u64);
            if let Some(rc) = rate_cached {
                rate = rate.with_cached(rc);
            }
            total = total.saturating_add(crate::domain::cost_micros_with_cached(
                input, output, cached, &rate,
            ));
        }
    }
    Ok(total)
}

/// Build an [`AgentInstance`] from a result row, decoding domain types.
fn row_to_instance(row: &rusqlite::Row<'_>) -> Result<AgentInstance, StoreError> {
    let name_raw: String = row.get("name").map_err(backend)?;
    let state_raw: String = row.get("state").map_err(backend)?;
    let name = InstanceName::new(name_raw.clone()).map_err(|e| StoreError::CorruptRow {
        name: name_raw.clone(),
        detail: format!("invalid stored name: {e}"),
    })?;
    let state = LifecycleState::from_wire(&state_raw).ok_or_else(|| StoreError::CorruptRow {
        name: name_raw.clone(),
        detail: format!("unknown lifecycle state '{state_raw}'"),
    })?;
    Ok(AgentInstance {
        name,
        kind: row.get("kind").map_err(backend)?,
        state,
        agent_home: row.get("agent_home").map_err(backend)?,
        created_at: row.get("created_at").map_err(backend)?,
        updated_at: row.get("updated_at").map_err(backend)?,
    })
}

impl StateStore for SqliteStore {
    fn create_instance(&self, instance: &AgentInstance) -> Result<(), StoreError> {
        self.conn
            .execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    instance.name.as_str(),
                    instance.kind,
                    instance.state.as_str(),
                    instance.agent_home,
                    instance.created_at,
                    instance.updated_at,
                ],
            )
            .map_err(|e| classify_insert(e, instance.name.as_str()))?;
        Ok(())
    }

    fn set_state(&self, name: &InstanceName, state: LifecycleState) -> Result<(), StoreError> {
        // Persist the new Lifecycle State (as its wire string) and bump
        // updated_at. A row-count of 0 means the instance is gone → NotFound.
        let affected = self
            .conn
            .execute(
                "UPDATE agent_instances SET state = ?1, updated_at = ?2 WHERE name = ?3",
                rusqlite::params![state.as_str(), crate::time::now_rfc3339(), name.as_str(),],
            )
            .map_err(backend)?;
        if affected == 0 {
            return Err(StoreError::NotFound {
                name: name.as_str().to_string(),
            });
        }
        Ok(())
    }

    fn get_instance(&self, name: &InstanceName) -> Result<Option<AgentInstance>, StoreError> {
        self.conn
            .query_row(
                "SELECT name, kind, state, agent_home, created_at, updated_at \
                 FROM agent_instances WHERE name = ?1",
                [name.as_str()],
                |row| Ok(row_to_instance(row)),
            )
            .optional()
            .map_err(backend)?
            .transpose()
    }

    fn list_instances(&self) -> Result<Vec<AgentInstance>, StoreError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT name, kind, state, agent_home, created_at, updated_at \
                 FROM agent_instances ORDER BY name",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map([], |row| Ok(row_to_instance(row)))
            .map_err(backend)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(backend)??);
        }
        Ok(out)
    }

    fn delete_instance(&self, name: &InstanceName) -> Result<(), StoreError> {
        let affected = self
            .conn
            .execute(
                "DELETE FROM agent_instances WHERE name = ?1",
                [name.as_str()],
            )
            .map_err(backend)?;
        if affected == 0 {
            return Err(StoreError::NotFound {
                name: name.as_str().to_string(),
            });
        }
        Ok(())
    }

    fn count_usage_events(&self, name: &InstanceName) -> Result<u64, StoreError> {
        // Scope by the instance's row id. An absent instance has zero events.
        let Some(id) = self.instance_id(name)? else {
            return Ok(0);
        };
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM usage_events WHERE instance_id = ?1",
                [id],
                |row| row.get(0),
            )
            .map_err(backend)?;
        Ok(count.max(0) as u64)
    }

    fn record_usage_event(
        &self,
        event: &UsageEvent,
        rate: Option<Rate>,
    ) -> Result<RecordOutcome, StoreError> {
        // Story 21-1: the one usage insert path is the Run-scale port's
        // (dedup, launch generation, rollups in the same transaction). The
        // frozen trait method has no generation, so it writes generation 0 —
        // the engine itself commits through the store writer's pipeline job,
        // which carries the real one.
        self.insert_usage(event, rate, 0)
    }

    // Story 21-1 (AD-27, AD-18 carried debt): the four totals reads serve from
    // the rollups folded at commit — O(1) per read instead of a scan of the
    // instance's whole ledger. The rollup folds each row with the same
    // clamping, per-row pricing and saturation the scans used, so the values
    // are identical (pinned by `rollups_equal_the_row_scan`).
    fn usage_totals(&self, name: &InstanceName) -> Result<UsageTotals, StoreError> {
        Ok(self.instance_rollup(name)?.totals)
    }

    fn run_usage_totals(
        &self,
        name: &InstanceName,
        run_id: &RunId,
    ) -> Result<UsageTotals, StoreError> {
        Ok(self.run_rollup(name, run_id)?.totals)
    }

    fn cost_totals(&self, name: &InstanceName) -> Result<Micros, StoreError> {
        Ok(self.instance_rollup(name)?.cost)
    }

    fn run_cost_totals(&self, name: &InstanceName, run_id: &RunId) -> Result<Micros, StoreError> {
        Ok(self.run_rollup(name, run_id)?.cost)
    }

    fn upsert_spawn_record(&self, record: &SpawnRecord) -> Result<(), StoreError> {
        // Resolve the instance row id (the FK). An absent instance is NotFound.
        let id = self
            .instance_id(&record.name)?
            .ok_or_else(|| StoreError::NotFound {
                name: record.name.as_str().to_string(),
            })?;
        // Insert-or-replace on the UNIQUE instance_id, in one statement (AD-6:
        // one transaction per event — a single INSERT ... ON CONFLICT is atomic).
        // `acp_session_id` rides the record (story 14-2): the start path commits
        // the record BEFORE the handshake with None (clearing any retained id —
        // this Run's session is being (re)established) and then UPDATEs the
        // established id post-handshake via `set_acp_session_id`.
        self.conn
            .execute(
                "INSERT INTO agent_runtime \
                 (instance_id, pid, start_time, restart_policy, restart_count, last_known_cause, \
                  detached, acp_session_id, run_id, owner_pid, owner_start_time, \
                  lease_pid, lease_start_time, shim_socket, shim_launch_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15) \
                 ON CONFLICT(instance_id) DO UPDATE SET \
                 pid = excluded.pid, start_time = excluded.start_time, \
                 restart_policy = excluded.restart_policy, \
                 restart_count = excluded.restart_count, \
                 last_known_cause = excluded.last_known_cause, \
                 detached = excluded.detached, \
                 acp_session_id = excluded.acp_session_id, \
                 run_id = excluded.run_id, \
                 owner_pid = excluded.owner_pid, \
                 owner_start_time = excluded.owner_start_time, \
                 lease_pid = excluded.lease_pid, \
                 lease_start_time = excluded.lease_start_time, \
                 shim_socket = excluded.shim_socket, \
                 shim_launch_id = excluded.shim_launch_id",
                rusqlite::params![
                    id,
                    record.fingerprint.pid as i64,
                    record.fingerprint.start_time as i64,
                    record.restart_policy.as_str(),
                    record.restart_count as i64,
                    record.last_known_cause,
                    record.detach as i64,
                    record.acp_session_id,
                    record.run_id.as_ref().map(|run| run.as_str()),
                    record.owner.map(|owner| owner.pid as i64),
                    record.owner.map(|owner| owner.start_time as i64),
                    // The lease is ADOPTION-ONLY (schema v11): every spawn
                    // path constructs the record with `lease: None`, so this
                    // column pair is NULL on a fresh spawn AND reset to NULL
                    // on every genuine (re)spawn — a stale lease from a dead
                    // supervised lifetime must never outlive the process it
                    // arbitrated. The adoption path is the ONLY lease writer,
                    // through the compare-and-set below.
                    record.lease.map(|lease| lease.pid as i64),
                    record.lease.map(|lease| lease.start_time as i64),
                    record
                        .shim
                        .as_ref()
                        .map(|shim| shim.socket.to_string_lossy().into_owned()),
                    record.shim.as_ref().map(|shim| shim.launch_id.clone()),
                ],
            )
            .map_err(backend)?;
        Ok(())
    }

    fn set_acp_session_id(
        &self,
        name: &InstanceName,
        session_id: Option<&str>,
    ) -> Result<(), StoreError> {
        // The record must exist (the start path calls this right after the
        // handshake, with the write-ahead record committed at spawn time; the
        // settle-retention seed row is also a live row). A missing record is
        // NotFound — the caller surfaces it (surfaced-not-silent); a silent
        // no-op here would drop the resume id without a trace (AI-18).
        let id = self
            .instance_id(name)?
            .ok_or_else(|| StoreError::NotFound {
                name: name.as_str().to_string(),
            })?;
        let rows = self
            .conn
            .execute(
                "UPDATE agent_runtime SET acp_session_id = ?1 WHERE instance_id = ?2",
                rusqlite::params![session_id, id],
            )
            .map_err(backend)?;
        if rows == 0 {
            return Err(StoreError::NotFound {
                name: name.as_str().to_string(),
            });
        }
        Ok(())
    }

    fn set_spawn_run_id(
        &self,
        name: &InstanceName,
        run_id: &RunId,
        fingerprint: &ProcessFingerprint,
    ) -> Result<(), StoreError> {
        // Story 15-2: the durable Run identity's focused UPDATE — written by
        // the start path (via the full record upsert, which carries the id) is
        // NOT this method's caller; this is the ADOPTION path's back-compat
        // write for a pre-v9 record (whose column reads NULL), so the mint +
        // its one-time note are genuinely one-time. A missing record row is
        // NotFound — the caller surfaces it (surfaced-not-silent, AI-18): a
        // dropped Run identity must never vanish silently.
        //
        // Story 15-2 review round 1 — the CAS: the UPDATE matches the
        // FINGERPRINT the caller read the record under, so a concurrent
        // stop→start's FRESH record (new pid + start-time, carrying its own
        // minted Run id) can never be stomped by this stale adoption mint.
        // A zero-row outcome is then disambiguated: row gone → NotFound; row
        // present under a DIFFERENT fingerprint → the concurrent start won,
        // surfaced as a Backend error naming the race (never a silent Ok —
        // the caller's "persisted" note must not lie, AI-18).
        let id = self
            .instance_id(name)?
            .ok_or_else(|| StoreError::NotFound {
                name: name.as_str().to_string(),
            })?;
        let rows = self
            .conn
            .execute(
                "UPDATE agent_runtime SET run_id = ?1 \
                 WHERE instance_id = ?2 AND pid = ?3 AND start_time = ?4",
                rusqlite::params![
                    run_id.as_str(),
                    id,
                    fingerprint.pid as i64,
                    fingerprint.start_time as i64
                ],
            )
            .map_err(backend)?;
        if rows == 0 {
            // Disambiguate the miss: a vanished row is the honest NotFound;
            // a row that MOVED (a fresh fingerprint) means a concurrent
            // stop→start won the race — its fresh Run id stands.
            let moved = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM agent_runtime WHERE instance_id = ?1",
                    [id],
                    |row| row.get::<_, i64>(0),
                )
                .map_err(backend)?;
            if moved > 0 {
                return Err(StoreError::Backend(format!(
                    "the spawn record for '{}' changed while its Run id was being \
                     persisted (a concurrent stop→start won the race) — the fresh \
                     record's own Run id stands; the stale mint was not written",
                    name.as_str()
                )));
            }
            return Err(StoreError::NotFound {
                name: name.as_str().to_string(),
            });
        }
        Ok(())
    }

    fn try_acquire_adoption_lease(
        &self,
        name: &InstanceName,
        expected: Option<ProcessFingerprint>,
        leaseholder: ProcessFingerprint,
    ) -> Result<bool, StoreError> {
        // Schema v11 (issue #328): the CONCURRENT-ADOPTION arbiter. The
        // UPDATE fires only when the row's lease still equals the value the
        // caller READ (`expected`) — `IS` on both columns so a NULL expected
        // matches only a NULL lease. A concurrent adopter's winning write
        // leaves the guard stale, the UPDATE misses, and the caller reads
        // `Ok(false)` — an EXPECTED race outcome (skip the record), never an
        // error. Unlike `set_spawn_run_id` there is nothing to disambiguate
        // on a miss: row gone, row re-spawned, and row leased-elsewhere all
        // mean the same thing here — this engine must not re-hold the
        // process — so they are uniformly `Ok(false)` and the caller's
        // diagnostic names the lost race.
        //
        // One transaction per event (AD-6): a single UPDATE is atomic, and
        // SQLite's serialized writes make the read-guard-write indivisible
        // against other writers (the BUSY_TIMEOUT bounded wait covers a
        // writer-write collision).
        let Some(id) = self.instance_id(name)? else {
            // A vanished record adopts nothing — not an error (the caller
            // treats false as "skip", and the record's disappearance is its
            // own truthful event).
            return Ok(false);
        };
        let rows = self
            .conn
            .execute(
                "UPDATE agent_runtime SET lease_pid = ?1, lease_start_time = ?2 \
                 WHERE instance_id = ?3 AND lease_pid IS ?4 AND lease_start_time IS ?5",
                rusqlite::params![
                    leaseholder.pid as i64,
                    leaseholder.start_time as i64,
                    id,
                    expected.map(|fp| fp.pid as i64),
                    expected.map(|fp| fp.start_time as i64),
                ],
            )
            .map_err(backend)?;
        Ok(rows == 1)
    }

    fn release_spawn_hold(
        &self,
        name: &InstanceName,
        releaser: Option<ProcessFingerprint>,
        owner_too: bool,
    ) -> Result<(), StoreError> {
        // One UPDATE (every SET expression reads the row as it was): the
        // owner goes when asked, and the lease only while it still names
        // the releaser, so a lease another engine took between this
        // engine's last read and now is kept.
        let Some(id) = self.instance_id(name)? else {
            return Ok(());
        };
        self.conn
            .execute(
                "UPDATE agent_runtime SET \
                 owner_pid = CASE WHEN ?4 THEN NULL ELSE owner_pid END, \
                 owner_start_time = CASE WHEN ?4 THEN NULL ELSE owner_start_time END, \
                 lease_pid = CASE WHEN lease_pid IS ?2 AND lease_start_time IS ?3 \
                     THEN NULL ELSE lease_pid END, \
                 lease_start_time = CASE WHEN lease_pid IS ?2 AND lease_start_time IS ?3 \
                     THEN NULL ELSE lease_start_time END \
                 WHERE instance_id = ?1",
                rusqlite::params![
                    id,
                    releaser.map(|fp| fp.pid as i64),
                    releaser.map(|fp| fp.start_time as i64),
                    owner_too,
                ],
            )
            .map_err(backend)?;
        Ok(())
    }

    fn settle_spawn_record(&self, name: &InstanceName) -> Result<bool, StoreError> {
        // The story-14-2 settle: clear the live record (a clean stop, a crash
        // reconcile, a terminal settle — the supervision facts die with the
        // process) while RETAINING an established acp session id for the next
        // start's resume offer. Returns whether an id was retained.
        //
        // For a record with NO acp session id (every non-acp kind, and an acp
        // instance that never completed a handshake) this is byte-identical to
        // `clear_spawn_record`: the row is deleted, nothing re-seeded. For a
        // record WITH an id, a policy-only seed row (pid 0 — the exact shape
        // `set_restart_policy` seeds and `adopt_orphans` already skips) is
        // re-persisted carrying {policy, count, acp_session_id}, so the next
        // start reads the id and offers it via `session/load`. Read + delete +
        // (at most) one single-row INSERT — bounded metadata work (AD-17).
        let Some(record) = self.get_spawn_record(name)? else {
            return Ok(false);
        };
        // The record exists, so the instance row does too (the FK guarantees it).
        let id = self
            .instance_id(name)?
            .ok_or_else(|| StoreError::NotFound {
                name: name.as_str().to_string(),
            })?;
        self.conn
            .execute("DELETE FROM agent_runtime WHERE instance_id = ?1", [id])
            .map_err(backend)?;
        if let Some(session_id) = record.acp_session_id.as_deref() {
            self.conn
                .execute(
                    "INSERT INTO agent_runtime \
                     (instance_id, pid, start_time, restart_policy, restart_count, \
                      last_known_cause, acp_session_id) \
                     VALUES (?1, 0, 0, ?2, ?3, NULL, ?4)",
                    rusqlite::params![
                        id,
                        record.restart_policy.as_str(),
                        record.restart_count as i64,
                        session_id,
                    ],
                )
                .map_err(backend)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn clear_spawn_record(&self, name: &InstanceName) -> Result<(), StoreError> {
        // Idempotent: clearing an absent record (or an absent instance) is
        // success — the desired end state (no record) already holds.
        let Some(id) = self.instance_id(name)? else {
            return Ok(());
        };
        self.conn
            .execute("DELETE FROM agent_runtime WHERE instance_id = ?1", [id])
            .map_err(backend)?;
        Ok(())
    }

    fn get_spawn_record(&self, name: &InstanceName) -> Result<Option<SpawnRecord>, StoreError> {
        let Some(id) = self.instance_id(name)? else {
            return Ok(None);
        };
        self.conn
            .query_row(
                "SELECT pid, start_time, restart_policy, restart_count, last_known_cause, \
                 detached, acp_session_id, run_id, owner_pid, owner_start_time, \
                 lease_pid, lease_start_time, shim_socket, shim_launch_id \
                 FROM agent_runtime WHERE instance_id = ?1",
                [id],
                |row| Ok(row_to_spawn_record(name.clone(), row)),
            )
            .optional()
            .map_err(backend)?
            .transpose()
    }

    fn list_spawn_records(&self) -> Result<Vec<SpawnRecord>, StoreError> {
        // Join to the instance name (the domain key), ordered by name.
        let mut stmt = self
            .conn
            .prepare(
                "SELECT i.name, r.pid, r.start_time, r.restart_policy, r.restart_count, \
                 r.last_known_cause, r.detached, r.acp_session_id, r.run_id, \
                 r.owner_pid, r.owner_start_time, r.lease_pid, r.lease_start_time, \
                 r.shim_socket, r.shim_launch_id \
                 FROM agent_runtime r JOIN agent_instances i ON i.id = r.instance_id \
                 ORDER BY i.name",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map([], |row| {
                let name_raw: String = row.get("name")?;
                let name =
                    InstanceName::new(name_raw.clone()).map_err(|e| StoreError::CorruptRow {
                        name: name_raw,
                        detail: format!("invalid stored name: {e}"),
                    });
                Ok(name.and_then(|n| row_to_spawn_record(n, row)))
            })
            .map_err(backend)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(backend)??);
        }
        Ok(out)
    }

    fn set_restart_count(
        &self,
        name: &InstanceName,
        restart_count: u32,
        last_known_cause: Option<&str>,
    ) -> Result<(), StoreError> {
        // No-op if the instance has no spawn record (e.g. it was cleanly stopped
        // between the crash and this update). One UPDATE = one transaction.
        let Some(id) = self.instance_id(name)? else {
            return Ok(());
        };
        self.conn
            .execute(
                "UPDATE agent_runtime SET restart_count = ?1, last_known_cause = ?2 \
                 WHERE instance_id = ?3",
                rusqlite::params![restart_count as i64, last_known_cause, id],
            )
            .map_err(backend)?;
        Ok(())
    }

    fn set_restart_policy(
        &self,
        name: &InstanceName,
        policy: RestartPolicy,
    ) -> Result<(), StoreError> {
        // The instance must exist (the FK). An absent instance is NotFound.
        let id = self
            .instance_id(name)?
            .ok_or_else(|| StoreError::NotFound {
                name: name.as_str().to_string(),
            })?;
        // Upsert on UNIQUE(instance_id): if a record exists, update ONLY the
        // policy (preserving pid/start_time/count/cause); if none exists, create a
        // minimal record carrying just the policy (zero fingerprint, count 0) so
        // the per-instance config persists before the first start. On the insert
        // path we set pid/start_time to 0 (a not-yet-supervised placeholder;
        // `start` overwrites them with the real fingerprint).
        self.conn
            .execute(
                "INSERT INTO agent_runtime \
                 (instance_id, pid, start_time, restart_policy, restart_count, last_known_cause) \
                 VALUES (?1, 0, 0, ?2, 0, NULL) \
                 ON CONFLICT(instance_id) DO UPDATE SET restart_policy = excluded.restart_policy",
                rusqlite::params![id, policy.as_str()],
            )
            .map_err(backend)?;
        Ok(())
    }

    // ---- Memory Backing attachments (story 5-1, AD-11/AD-6) ----

    fn upsert_memory_backing(&self, backing: &MemoryBacking) -> Result<(), StoreError> {
        // Resolve the instance row id (the FK). An absent instance is NotFound.
        let id = self
            .instance_id(&backing.name)?
            .ok_or_else(|| StoreError::NotFound {
                name: backing.name.as_str().to_string(),
            })?;
        // Port-level A-6 (2026-09-22 hardening, below the registry): a
        // kind-CHANGE on an existing row is REJECTED with a typed error — the
        // registry's same-kind idempotent re-attach is the only sanctioned
        // re-attach, so a caller bypassing the registry cannot silently
        // replace the attachment's kind through this store. A same-kind
        // upsert keeps the store's documented REPLACE-on-re-attach shape (the
        // registry passes the ORIGINAL timestamp, so idempotence holds end to
        // end; see Registry::attach_memory).
        let existing_kind: Option<String> = self
            .conn
            .query_row(
                "SELECT kind FROM agent_memory_backing WHERE instance_id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(backend)?;
        if let Some(attached) = existing_kind {
            if attached != backing.kind.as_str() {
                return Err(StoreError::MemoryBackingKindConflict {
                    name: backing.name.as_str().to_string(),
                    attached,
                    requested: backing.kind.as_str().to_string(),
                });
            }
        }
        // Insert-or-replace on the UNIQUE instance_id, in one statement (AD-6:
        // one transaction per mutation). Exactly ONE backing per instance.
        self.conn
            .execute(
                "INSERT INTO agent_memory_backing (instance_id, kind, attached_at) \
                 VALUES (?1, ?2, ?3) \
                 ON CONFLICT(instance_id) DO UPDATE SET \
                 kind = excluded.kind, attached_at = excluded.attached_at",
                rusqlite::params![id, backing.kind.as_str(), backing.attached_at],
            )
            .map_err(backend)?;
        Ok(())
    }

    fn clear_memory_backing(&self, name: &InstanceName) -> Result<(), StoreError> {
        // Idempotent: clearing an absent attachment (or an absent instance) is
        // success — the desired end state (no attachment) already holds. This is
        // METADATA only: the managed directory on disk is never touched here.
        let Some(id) = self.instance_id(name)? else {
            return Ok(());
        };
        self.conn
            .execute(
                "DELETE FROM agent_memory_backing WHERE instance_id = ?1",
                [id],
            )
            .map_err(backend)?;
        Ok(())
    }

    fn get_memory_backing(&self, name: &InstanceName) -> Result<Option<MemoryBacking>, StoreError> {
        let Some(id) = self.instance_id(name)? else {
            return Ok(None);
        };
        self.conn
            .query_row(
                "SELECT kind, attached_at FROM agent_memory_backing WHERE instance_id = ?1",
                [id],
                |row| Ok(row_to_memory_backing(name.clone(), row)),
            )
            .optional()
            .map_err(backend)?
            .transpose()
    }

    // ---- Transactional memory/lifecycle seams (story 15-6) ----

    fn attach_memory_backing_txn(
        &self,
        name: &InstanceName,
        kind: MemoryBackingKind,
        terminal_states: &[LifecycleState],
    ) -> Result<MemoryBackingTxn, StoreError> {
        in_immediate_txn(&self.conn, || {
            self.attach_in_txn(name, kind, terminal_states)
        })
    }

    fn detach_memory_backing_txn(
        &self,
        name: &InstanceName,
        terminal_states: &[LifecycleState],
    ) -> Result<(), StoreError> {
        in_immediate_txn(&self.conn, || self.detach_in_txn(name, terminal_states))
    }

    fn set_state_snapshotting_memory_backing(
        &self,
        name: &InstanceName,
        expected_prior: LifecycleState,
        new_state: LifecycleState,
        expected_backing: Option<MemoryBacking>,
    ) -> Result<Option<MemoryBacking>, StoreError> {
        in_immediate_txn(&self.conn, || {
            self.transition_snapshot_in_txn(name, expected_prior, new_state, expected_backing)
        })
    }

    fn set_state_if_prior(
        &self,
        name: &InstanceName,
        expected_prior: LifecycleState,
        new_state: LifecycleState,
    ) -> Result<(), StoreError> {
        in_immediate_txn(&self.conn, || {
            self.set_state_if_prior_in_txn(name, expected_prior, new_state)
        })
    }
}

/// The story-15-6 transactional seams' statement-level internals: each txn is
/// `in_immediate_txn` — `begin_immediate` → one `_in_txn` body (guard +
/// checks + writes) → `commit`, with a `rollback` on EVERY failure path
/// (body refusals AND commit failures — see `in_immediate_txn`).
impl SqliteStore {
    /// The attach's guard + conflict/idempotence check + row write, all under
    /// the write lock `begin_immediate` already took. Any refusal returns
    /// `Err` so the caller rolls back — the row is byte-unchanged.
    fn attach_in_txn(
        &self,
        name: &InstanceName,
        kind: MemoryBackingKind,
        terminal_states: &[LifecycleState],
    ) -> Result<MemoryBackingTxn, StoreError> {
        // The guard re-evaluates UNDER THE WRITE LOCK (the whole point of the
        // txn — a lifecycle transition committed by another process between
        // the registry's pre-check and here is SEEN, never raced past).
        let state = self.state_in_txn(name)?;
        if !terminal_states.iter().any(|s| s.as_str() == state) {
            return Err(StoreError::MemoryBackingHotSwap {
                name: name.as_str().to_string(),
                state,
            });
        }
        // Conflict / idempotence against the EXISTING row, read under the
        // same lock (port-level A-6: a kind-CHANGE is refused below the
        // registry too).
        let id = self.instance_id(name)?.expect("guarded above: row exists");
        let existing_kind: Option<String> = self
            .conn
            .query_row(
                "SELECT kind FROM agent_memory_backing WHERE instance_id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(backend)?;
        if let Some(attached) = existing_kind {
            if attached != kind.as_str() {
                return Err(StoreError::MemoryBackingKindConflict {
                    name: name.as_str().to_string(),
                    attached,
                    requested: kind.as_str().to_string(),
                });
            }
            // Same kind again: idempotent success — NO rewrite (the original
            // attached_at stands, A-6).
            return Ok(MemoryBackingTxn::Idempotent);
        }
        self.conn
            .execute(
                "INSERT INTO agent_memory_backing (instance_id, kind, attached_at) \
                 VALUES (?1, ?2, ?3)",
                rusqlite::params![id, kind.as_str(), crate::time::now_rfc3339()],
            )
            .map_err(backend)?;
        Ok(MemoryBackingTxn::Attached)
    }

    /// The detach's guard + clear under the write lock (see
    /// [`SqliteStore::attach_in_txn`]).
    fn detach_in_txn(
        &self,
        name: &InstanceName,
        terminal_states: &[LifecycleState],
    ) -> Result<(), StoreError> {
        let state = self.state_in_txn(name)?;
        if !terminal_states.iter().any(|s| s.as_str() == state) {
            return Err(StoreError::MemoryBackingHotSwap {
                name: name.as_str().to_string(),
                state,
            });
        }
        // Idempotent clear (A-4 metadata-only): nothing attached → success.
        let id = self.instance_id(name)?.expect("guarded above: row exists");
        self.conn
            .execute(
                "DELETE FROM agent_memory_backing WHERE instance_id = ?1",
                [id],
            )
            .map_err(backend)?;
        Ok(())
    }

    /// The CONDITIONAL `→ starting` transition + the authoritative backing
    /// snapshot under the write lock. The transition commits only when the
    /// persisted state still equals `expected_prior` AND the backing row
    /// still equals the caller's pre-check view — either drift refuses with
    /// the typed error and everything rolls back.
    fn transition_snapshot_in_txn(
        &self,
        name: &InstanceName,
        expected_prior: LifecycleState,
        new_state: LifecycleState,
        expected_backing: Option<MemoryBacking>,
    ) -> Result<Option<MemoryBacking>, StoreError> {
        let found = self.state_in_txn(name)?;
        if found != expected_prior.as_str() {
            return Err(StoreError::StateConflict {
                name: name.as_str().to_string(),
                expected: expected_prior.as_str().to_string(),
                found,
            });
        }
        // The AUTHORITATIVE backing read — the same transaction that will
        // persist the transition, so no attach/detach can land between this
        // read and the state write.
        let snapshot = self.backing_in_txn(name)?;
        if snapshot != expected_backing {
            return Err(StoreError::MemoryBackingChangedUnderStart {
                name: name.as_str().to_string(),
                precheck: describe_backing(expected_backing.as_ref()),
                snapshot: describe_backing(snapshot.as_ref()),
            });
        }
        // Mirrors `set_state`'s persisted shape (state + updated_at bump).
        let affected = self
            .conn
            .execute(
                "UPDATE agent_instances SET state = ?1, updated_at = ?2 WHERE name = ?3",
                rusqlite::params![
                    new_state.as_str(),
                    crate::time::now_rfc3339(),
                    name.as_str(),
                ],
            )
            .map_err(backend)?;
        if affected == 0 {
            return Err(StoreError::NotFound {
                name: name.as_str().to_string(),
            });
        }
        Ok(snapshot)
    }

    /// The conditional state write under the write lock (story 18-2 review
    /// round 1, P3): the guarded liveness expiry's commit step. Mirrors
    /// `transition_snapshot_in_txn`'s guard + persisted shape, minus the
    /// backing read — the read and the write happen in ONE `BEGIN IMMEDIATE`
    /// transaction, so a concurrent transition between the reaper's phase-4
    /// lookup and this write is SEEN (typed refusal, nothing persisted),
    /// never raced past.
    fn set_state_if_prior_in_txn(
        &self,
        name: &InstanceName,
        expected_prior: LifecycleState,
        new_state: LifecycleState,
    ) -> Result<(), StoreError> {
        let found = self.state_in_txn(name)?;
        if found != expected_prior.as_str() {
            return Err(StoreError::StateConflict {
                name: name.as_str().to_string(),
                expected: expected_prior.as_str().to_string(),
                found,
            });
        }
        // Mirrors `set_state`'s persisted shape (state + updated_at bump).
        let affected = self
            .conn
            .execute(
                "UPDATE agent_instances SET state = ?1, updated_at = ?2 WHERE name = ?3",
                rusqlite::params![
                    new_state.as_str(),
                    crate::time::now_rfc3339(),
                    name.as_str(),
                ],
            )
            .map_err(backend)?;
        if affected == 0 {
            return Err(StoreError::NotFound {
                name: name.as_str().to_string(),
            });
        }
        Ok(())
    }

    /// The persisted Lifecycle State (wire form) of `name` inside the open
    /// transaction. Absent instance → [`StoreError::NotFound`].
    fn state_in_txn(&self, name: &InstanceName) -> Result<String, StoreError> {
        self.conn
            .query_row(
                "SELECT state FROM agent_instances WHERE name = ?1",
                [name.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(backend)?
            .ok_or_else(|| StoreError::NotFound {
                name: name.as_str().to_string(),
            })
    }

    /// The backing row read inside the open transaction (or `None`).
    fn backing_in_txn(&self, name: &InstanceName) -> Result<Option<MemoryBacking>, StoreError> {
        self.conn
            .query_row(
                "SELECT kind, attached_at FROM agent_memory_backing WHERE instance_id = \
                 (SELECT id FROM agent_instances WHERE name = ?1)",
                [name.as_str()],
                |row| Ok(row_to_memory_backing(name.clone(), row)),
            )
            .optional()
            .map_err(backend)?
            .transpose()
    }
}

/// One `BEGIN IMMEDIATE` step of the story-15-6 transactional seams — the
/// `migrate_step` pattern (story 11-3, B3) applied to a guard+write pair:
/// the statements that must be atomic with each other run inside ONE write
/// transaction and commit together or not at all.
fn begin_immediate(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch("BEGIN IMMEDIATE").map_err(backend)
}

fn commit(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch("COMMIT").map_err(backend)
}

/// Best-effort rollback on an abandonment path: the transaction is being
/// dropped with an error anyway, so the rollback's own failure (it cannot
/// meaningfully fail here — the connection is healthy enough to have run the
/// statements) must not MASK the real error.
fn rollback(conn: &Connection) {
    let _ = conn.execute_batch("ROLLBACK");
}

/// Run `body` inside ONE `BEGIN IMMEDIATE` write transaction (the story-15-6
/// seams' shared spine): `begin_immediate` → body → `commit`, with a
/// `rollback` on EVERY failure path.
///
/// Review round 1 (the bricking bug): a failed COMMIT must ROLL BACK before
/// the error returns. This connection is the LONG-LIVED engine handle, and a
/// SQLite commit CAN fail after the transaction stays open (a deferred
/// foreign-key violation surfacing at commit time is the portable example) —
/// returning the error with the transaction still open would brick every
/// later store call on the connection ("cannot start a transaction within a
/// transaction"), taking down the whole engine session, not just the one
/// refused operation. Both failure shapes therefore roll back: a body
/// refusal (the typed, row-unchanged contract) and a commit failure (the
/// write never landed; the connection stays usable).
fn in_immediate_txn<T>(
    conn: &Connection,
    body: impl FnOnce() -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    // Story 21-1: inside the store writer's batch transaction the guard and
    // the write run in a SAVEPOINT instead, so a refused guard rolls back
    // only its own message and the batch's other messages still commit. The
    // batch already holds the write lock (`BEGIN IMMEDIATE`).
    if !conn.is_autocommit() {
        return in_savepoint(conn, "guarded", body);
    }
    begin_immediate(conn)?;
    match body() {
        Ok(value) => match commit(conn) {
            Ok(()) => Ok(value),
            Err(err) => {
                rollback(conn);
                Err(err)
            }
        },
        Err(err) => {
            rollback(conn);
            Err(err)
        }
    }
}

/// Run `body` inside a named SAVEPOINT of the transaction already open on
/// `conn` (story 21-1): `RELEASE` on success; `ROLLBACK TO` + `RELEASE` on a
/// body failure, so only this body's statements are undone. A failed
/// `RELEASE` rolls back to the savepoint too, leaving the outer transaction
/// usable.
pub(crate) fn in_savepoint<T>(
    conn: &Connection,
    name: &str,
    body: impl FnOnce() -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    conn.execute_batch(&format!("SAVEPOINT {name}"))
        .map_err(backend)?;
    let undo = |conn: &Connection| {
        let _ = conn.execute_batch(&format!("ROLLBACK TO {name}; RELEASE {name}"));
    };
    match body() {
        Ok(value) => match conn.execute_batch(&format!("RELEASE {name}")) {
            Ok(()) => Ok(value),
            Err(err) => {
                undo(conn);
                Err(backend(err))
            }
        },
        Err(err) => {
            undo(conn);
            Err(err)
        }
    }
}

/// Format a backing view for [`StoreError::MemoryBackingChangedUnderStart`]
/// — the two "sides" the typed mismatch names (AI-18: surfaced, not silent).
fn describe_backing(backing: Option<&MemoryBacking>) -> String {
    match backing {
        None => "none".to_string(),
        Some(backing) => format!(
            "kind '{}' attached at {}",
            backing.kind.as_str(),
            backing.attached_at
        ),
    }
}

/// Build a [`SpawnRecord`] from a result row (the `pid, start_time,
/// restart_policy, restart_count, last_known_cause, detached, acp_session_id,
/// run_id` columns), decoding the policy wire form and clamping the integer
/// columns into domain types.
fn row_to_spawn_record(
    name: InstanceName,
    row: &rusqlite::Row<'_>,
) -> Result<SpawnRecord, StoreError> {
    let pid: i64 = row.get("pid").map_err(backend)?;
    let start_time: i64 = row.get("start_time").map_err(backend)?;
    let policy_raw: String = row.get("restart_policy").map_err(backend)?;
    let restart_count: i64 = row.get("restart_count").map_err(backend)?;
    let last_known_cause: Option<String> = row.get("last_known_cause").map_err(backend)?;
    let detached: i64 = row.get("detached").map_err(backend)?;
    let acp_session_id: Option<String> = row.get("acp_session_id").map_err(backend)?;
    // Story 15-2: NULL = a pre-v9 record or a pid-0 seed row (no current Run);
    // any other string is the persisted Run id verbatim (RunId::from_wire is
    // infallible for a non-empty string — the id is opaque, never re-derived).
    // Review round 1: an EMPTY-STRING raw value reads as None — a zero-length
    // id is never a Run (a hand-edited or damaged row degrades to the honest
    // "no Run" instead of minting a nonsense id that survives round-trips).
    let run_id_raw: Option<String> = row.get("run_id").map_err(backend)?;
    let run_id = run_id_raw
        .filter(|raw| !raw.is_empty())
        .map(RunId::from_wire);
    // The live-owner adoption boundary: NULL in either column = a pre-v10
    // record or a spawn whose own start-time token was unreadable (no owner
    // knowledge — the pre-boundary adopt-armed posture). A pid present with
    // a MISSING start-time degrades the same way (an owner identity that
    // cannot be verified against a live pid is no identity at all); a
    // zero/negative value in either column reads as None for the same
    // honest-degradation reason as the fingerprint fields above.
    let owner_pid: Option<i64> = row.get("owner_pid").map_err(backend)?;
    let owner_start: Option<i64> = row.get("owner_start_time").map_err(backend)?;
    let owner = match (owner_pid, owner_start) {
        (Some(pid), Some(start)) if pid > 0 && start > 0 => {
            Some(ProcessFingerprint::new(pid as u32, start as u64))
        }
        _ => None,
    };
    // The adoption lease (schema v11): same NULL-either-column semantics as
    // the owner above — NULL in either column is a pre-v11 record or an
    // un-leased (freshly spawned) record, a pid with a MISSING start-time
    // degrades to None (an unverifiable leaseholder is no leaseholder), and
    // zero/negative values read as None for the same honest-degradation
    // reason. Both adopt exactly as pre-v11: no lease means no concurrent
    // adoption to arbitrate.
    let lease_pid: Option<i64> = row.get("lease_pid").map_err(backend)?;
    let lease_start: Option<i64> = row.get("lease_start_time").map_err(backend)?;
    let lease = match (lease_pid, lease_start) {
        (Some(pid), Some(start)) if pid > 0 && start > 0 => {
            Some(ProcessFingerprint::new(pid as u32, start as u64))
        }
        _ => None,
    };
    // Story 24-1 (schema v27): the Shim the process was launched through.
    let shim_socket: Option<String> = row.get("shim_socket").map_err(backend)?;
    let shim_launch_id: Option<String> = row.get("shim_launch_id").map_err(backend)?;
    let shim = match (shim_socket, shim_launch_id) {
        (Some(socket), Some(launch_id)) => Some(crate::ports::ShimRecord {
            socket: std::path::PathBuf::from(socket),
            launch_id,
        }),
        _ => None,
    };
    let restart_policy =
        RestartPolicy::from_wire(&policy_raw).ok_or_else(|| StoreError::CorruptRow {
            name: name.as_str().to_string(),
            detail: format!("unknown restart policy '{policy_raw}'"),
        })?;
    Ok(SpawnRecord {
        name,
        fingerprint: ProcessFingerprint::new(pid.max(0) as u32, start_time.max(0) as u64),
        restart_policy,
        restart_count: restart_count.max(0) as u32,
        last_known_cause,
        detach: detached != 0,
        acp_session_id,
        run_id,
        owner,
        lease,
        shim,
    })
}

/// Build a [`MemoryBacking`] from a result row (the `kind, attached_at` columns),
/// decoding the kind wire form (story 5-1).
fn row_to_memory_backing(
    name: InstanceName,
    row: &rusqlite::Row<'_>,
) -> Result<MemoryBacking, StoreError> {
    let kind_raw: String = row.get("kind").map_err(backend)?;
    let attached_at: String = row.get("attached_at").map_err(backend)?;
    let kind = MemoryBackingKind::from_wire(&kind_raw).ok_or_else(|| StoreError::CorruptRow {
        name: name.as_str().to_string(),
        detail: format!("unknown memory backing kind '{kind_raw}'"),
    })?;
    Ok(MemoryBacking {
        name,
        kind,
        attached_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::cost_micros_with_cached;
    use tempfile::TempDir;

    fn name(s: &str) -> InstanceName {
        InstanceName::new(s).unwrap()
    }

    fn sample(n: &str, kind: &str, home: &str) -> AgentInstance {
        AgentInstance {
            name: name(n),
            kind: kind.to_string(),
            state: LifecycleState::Registered,
            agent_home: home.to_string(),
            created_at: "2026-07-03T00:00:00Z".to_string(),
            updated_at: "2026-07-03T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn create_get_list_delete_round_trip() {
        let store = SqliteStore::open_in_memory().unwrap();
        assert!(store.list_instances().unwrap().is_empty());

        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let got = store.get_instance(&name("demo")).unwrap().unwrap();
        assert_eq!(got.kind, "mock");
        assert_eq!(got.state, LifecycleState::Registered);
        assert_eq!(got.agent_home, "/x/agents/demo");

        store
            .create_instance(&sample("other", "mock", "/x/agents/other"))
            .unwrap();
        let list = store.list_instances().unwrap();
        // Ordered by name.
        assert_eq!(
            list.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            vec!["demo", "other"]
        );

        store.delete_instance(&name("demo")).unwrap();
        assert!(store.get_instance(&name("demo")).unwrap().is_none());
        assert_eq!(store.list_instances().unwrap().len(), 1);
    }

    #[test]
    fn get_missing_returns_none() {
        let store = SqliteStore::open_in_memory().unwrap();
        assert!(store.get_instance(&name("nope")).unwrap().is_none());
    }

    #[test]
    fn set_state_updates_the_state_column() {
        // Story 1.4: the supervisor persists lifecycle transitions via set_state.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert_eq!(
            store.get_instance(&name("demo")).unwrap().unwrap().state,
            LifecycleState::Registered
        );
        store
            .set_state(&name("demo"), LifecycleState::Running)
            .unwrap();
        assert_eq!(
            store.get_instance(&name("demo")).unwrap().unwrap().state,
            LifecycleState::Running
        );
        // A further transition also persists.
        store
            .set_state(&name("demo"), LifecycleState::Stopped)
            .unwrap();
        assert_eq!(
            store.get_instance(&name("demo")).unwrap().unwrap().state,
            LifecycleState::Stopped
        );
    }

    #[test]
    fn set_state_on_missing_instance_is_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store
            .set_state(&name("ghost"), LifecycleState::Running)
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn duplicate_name_is_rejected() {
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("dup", "mock", "/x/agents/dup"))
            .unwrap();
        let err = store
            .create_instance(&sample("dup", "other", "/x/agents/dup"))
            .unwrap_err();
        match err {
            StoreError::DuplicateName { name } => assert_eq!(name, "dup"),
            other => panic!("expected DuplicateName, got {other:?}"),
        }
    }

    #[test]
    fn delete_missing_returns_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store.delete_instance(&name("ghost")).unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn a_refused_immediate_transaction_rolls_back_its_writes_and_leaves_the_connection_usable() {
        // Cites int-hzymw7#ac2.
        // The guarded write's own transaction (a connection in autocommit): a
        // body that wrote a row and then refused has its write undone, its
        // refusal comes back as given, and the long-lived connection is back
        // in autocommit — the next guarded write on it starts and commits.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert!(store.conn.is_autocommit());
        let refused: Result<(), StoreError> = in_immediate_txn(&store.conn, || {
            store
                .conn
                .execute("DELETE FROM agent_instances WHERE name = 'demo'", [])
                .map_err(backend)?;
            Err(StoreError::NotFound {
                name: "demo".to_string(),
            })
        });
        assert!(
            matches!(refused, Err(StoreError::NotFound { ref name }) if name == "demo"),
            "the body's own refusal comes back unchanged"
        );
        assert!(
            store.conn.is_autocommit(),
            "the refused body's transaction is rolled back, not left open"
        );
        assert!(
            store.get_instance(&name("demo")).unwrap().is_some(),
            "the refused body's write is undone"
        );
        in_immediate_txn(&store.conn, || {
            store
                .conn
                .execute("DELETE FROM agent_instances WHERE name = 'demo'", [])
                .map(|_| ())
                .map_err(backend)
        })
        .unwrap();
        assert!(store.conn.is_autocommit());
        assert!(store.get_instance(&name("demo")).unwrap().is_none());
    }

    #[test]
    fn empty_ledger_counts_zero() {
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert_eq!(store.count_usage_events(&name("demo")).unwrap(), 0);
        // Absent instance also counts zero (no row id).
        assert_eq!(store.count_usage_events(&name("absent")).unwrap(), 0);
    }

    #[test]
    fn usage_events_cascade_on_delete() {
        // Prove ON DELETE CASCADE + foreign_keys=ON: seed a ledger row, delete
        // the instance, and confirm the ledger row is gone.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let id = store.instance_id(&name("demo")).unwrap().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO usage_events \
                 (instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at) \
                 VALUES (?1, 'run-1', 10, 20, 'self-reported', '2026-07-03T00:00:00Z')",
                [id],
            )
            .unwrap();
        assert_eq!(store.count_usage_events(&name("demo")).unwrap(), 1);
        store.delete_instance(&name("demo")).unwrap();
        let remaining: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM usage_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn wal_pragma_is_set_on_file_db() {
        let tmp = TempDir::new().unwrap();
        let store = SqliteStore::open(&tmp.path().join("state.db")).unwrap();
        let mode: String = store
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert!(mode.eq_ignore_ascii_case("wal"), "journal_mode={mode}");
        let fk: i64 = store
            .conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1, "foreign_keys should be ON");
        // AD-6 / story-1.7 AC-C durability substrate: WAL + synchronous=NORMAL is
        // what bounds the crash loss window to ≤1s (one committed transaction per
        // state mutation). synchronous=NORMAL reports as 1. Lifecycle state is
        // persisted per-event, and story 3-1's `record_usage_event` is likewise one
        // single-statement transaction per usage event, so the same ≤1s bound now
        // governs the Usage Ledger too (AD-6).
        let sync: i64 = store
            .conn
            .query_row("PRAGMA synchronous", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            sync, 1,
            "synchronous should be NORMAL (=1) for the ≤1s bound"
        );
    }

    #[test]
    fn migration_is_idempotent_on_reopen() {
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let store = SqliteStore::open(&db).unwrap();
            store
                .create_instance(&sample("demo", "mock", "/x/agents/demo"))
                .unwrap();
        }
        // Reopen: must NOT re-run DDL (that would error "table exists") and the
        // existing row must survive.
        let reopened = SqliteStore::open(&db).unwrap();
        let version: i64 = reopened
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        // PINNED LITERAL (AI-66 #5, review round 1): assert the actual
        // version — comparing to SCHEMA_VERSION would pass even if the
        // stamp and the constant drifted together. (The v12 step, the store
        // writer's tables, is the current last step; bump this literal when
        // the next step lands.)
        assert_eq!(version, SCHEMA_VERSION);
        assert!(reopened.get_instance(&name("demo")).unwrap().is_some());
    }

    #[test]
    fn newer_schema_db_is_refused_not_downgraded() {
        // Forward-compat guard: a DB whose user_version is ahead of this build
        // (e.g. written by a future ktesio with schema v2) must be refused with
        // SchemaTooNew, NOT silently stamped back to v1.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            // Materialize a valid current-schema DB, then bump user_version
            // ABOVE the current version to simulate a newer schema on disk.
            let store = SqliteStore::open(&db).unwrap();
            store
                .conn
                .execute_batch(&format!("PRAGMA user_version = {}", SCHEMA_VERSION + 1))
                .unwrap();
        }
        // Reopening must refuse rather than downgrade. (SqliteStore has no
        // Debug impl, so destructure the Result rather than unwrap_err.)
        let err = match SqliteStore::open(&db) {
            Ok(_) => panic!("expected SchemaTooNew, got Ok"),
            Err(e) => e,
        };
        assert!(
            matches!(err, StoreError::SchemaTooNew { found, supported }
                if found == SCHEMA_VERSION + 1 && supported == SCHEMA_VERSION),
            "got {err:?}"
        );
        // And the version on disk is untouched (not downgraded).
        let probe = Connection::open(&db).unwrap();
        let version: i64 = probe
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            version,
            SCHEMA_VERSION + 1,
            "user_version must not be downgraded"
        );
    }

    #[test]
    fn corrupt_name_row_is_reported() {
        // A stored name that violates the newtype rule is flagged CorruptRow on
        // read (the name-decode branch), not silently accepted.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('Bad Name', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
        let err = store.list_instances().unwrap_err();
        assert!(
            matches!(&err, StoreError::CorruptRow { name, detail }
                if name == "Bad Name" && detail.contains("invalid stored name")),
            "got {err:?}"
        );
    }

    #[test]
    fn non_constraint_insert_error_maps_to_backend() {
        // Drop the table so an insert fails with "no such table" — a
        // non-constraint SqliteFailure — exercising the classify_insert
        // fallthrough and the backend() mapper.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .conn
            .execute_batch("DROP TABLE agent_instances")
            .unwrap();
        let err = store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap_err();
        assert!(matches!(err, StoreError::Backend(_)), "got {err:?}");
    }

    #[test]
    fn non_unique_constraint_maps_to_backend_not_duplicate() {
        // A CHECK constraint violation is a ConstraintViolation *class* error
        // but NOT a UNIQUE/primary-key one; classify_insert must route it to
        // Backend, not mis-report it as DuplicateName.
        let store = SqliteStore::open_in_memory().unwrap();
        // A helper table whose only constraint is a CHECK that always fails.
        store
            .conn
            .execute_batch("CREATE TABLE check_probe (n INTEGER CHECK (n > 0))")
            .unwrap();
        let raw = store
            .conn
            .execute("INSERT INTO check_probe (n) VALUES (0)", [])
            .unwrap_err();
        // The extended code is SQLITE_CONSTRAINT_CHECK, not _UNIQUE.
        let mapped = classify_insert(raw, "demo");
        assert!(matches!(mapped, StoreError::Backend(_)), "got {mapped:?}");
    }

    #[test]
    fn corrupt_state_row_is_reported() {
        // Directly write an unknown lifecycle state, then confirm reads flag it
        // as CorruptRow rather than silently mis-decoding.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('demo', 'mock', 'teleporting', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
        let err = store.get_instance(&name("demo")).unwrap_err();
        assert!(matches!(err, StoreError::CorruptRow { name, detail }
                if name == "demo" && detail.contains("teleporting")),);
    }

    // ---- Story 1-6: write-ahead spawn records (AD-5/AD-6) ----

    fn record(n: &str, pid: u32, start: u64, count: u32) -> SpawnRecord {
        SpawnRecord {
            name: name(n),
            fingerprint: ProcessFingerprint::new(pid, start),
            restart_policy: RestartPolicy::OnFailure,
            restart_count: count,
            last_known_cause: None,
            detach: false,
            acp_session_id: None,
            run_id: None,
            owner: None,
            lease: None,
            shim: None,
        }
    }

    #[test]
    fn spawn_record_round_trips_and_clears() {
        // AD-5: write a record, read it back identically, then clear it.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert!(store.get_spawn_record(&name("demo")).unwrap().is_none());

        let rec = record("demo", 4321, 987_654, 0);
        store.upsert_spawn_record(&rec).unwrap();
        let back = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(back, rec);

        // Clear (a clean stop) → gone, and clearing again is idempotent.
        store.clear_spawn_record(&name("demo")).unwrap();
        assert!(store.get_spawn_record(&name("demo")).unwrap().is_none());
        store.clear_spawn_record(&name("demo")).unwrap(); // idempotent
    }

    #[test]
    fn spawn_record_detached_flag_round_trips() {
        // Story 12-1 AMENDMENT (review loop 1): the record carries the spawn's
        // detached-ness, and it survives the DB round-trip BOTH ways — this is
        // the durable input every later `adopt()` reads to re-hold the handle
        // DISARMED. A `false` flag (the pre-12-1 supervised shape) round-trips
        // in the sibling test; this pins the `true` arm.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("away", "mock", "/x/agents/away"))
            .unwrap();
        let mut rec = record("away", 111, 222, 0);
        rec.detach = true;
        store.upsert_spawn_record(&rec).unwrap();
        let back = store.get_spawn_record(&name("away")).unwrap().unwrap();
        assert!(back.detach, "the detached flag must ride the record");
        // And through the LIST path (the reconcile input on engine open).
        let listed = store.list_spawn_records().unwrap();
        assert_eq!(listed.len(), 1);
        assert!(listed[0].detach, "the list path keeps the detached flag");
    }

    // ---- Story 14-2 (D4): the spawn record's acp_session_id (schema v8) ----

    #[test]
    fn acp_session_id_round_trips_and_clears_with_the_record() {
        // The v8 column rides the record both ways: Some on write, Some on
        // read (get AND list — the reconcile input), None when absent, and a
        // plain clear removes it with the row.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("acp-1", "acp", "/x/agents/acp-1"))
            .unwrap();
        let mut rec = record("acp-1", 21, 220, 0);
        rec.acp_session_id = Some("fake-session-1".to_string());
        store.upsert_spawn_record(&rec).unwrap();
        let back = store.get_spawn_record(&name("acp-1")).unwrap().unwrap();
        assert_eq!(
            back.acp_session_id.as_deref(),
            Some("fake-session-1"),
            "the session id must ride the record"
        );
        let listed = store.list_spawn_records().unwrap();
        assert_eq!(listed[0].acp_session_id.as_deref(), Some("fake-session-1"));

        // set_acp_session_id is the single UPDATE writer: set, clear, and
        // None-reads honestly.
        store
            .set_acp_session_id(&name("acp-1"), Some("fake-session-2"))
            .unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("acp-1"))
                .unwrap()
                .unwrap()
                .acp_session_id
                .as_deref(),
            Some("fake-session-2")
        );
        store.set_acp_session_id(&name("acp-1"), None).unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("acp-1"))
                .unwrap()
                .unwrap()
                .acp_session_id,
            None
        );
        // And the fresh-start upsert (acp_session_id: None) overwrites any
        // retained id — the Run's handshake re-establishes it.
        rec.acp_session_id = Some("stale".to_string());
        store.upsert_spawn_record(&rec).unwrap();
        let mut fresh = record("acp-1", 22, 230, 0);
        fresh.acp_session_id = None;
        store.upsert_spawn_record(&fresh).unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("acp-1"))
                .unwrap()
                .unwrap()
                .acp_session_id,
            None,
            "the fresh-spawn upsert clears a stale id"
        );

        // A record with NO id clears exactly as before (byte-identical to the
        // pre-v8 clear: no seed row left behind).
        store.clear_spawn_record(&name("acp-1")).unwrap();
        assert!(store.get_spawn_record(&name("acp-1")).unwrap().is_none());
    }

    #[test]
    fn set_acp_session_id_for_a_missing_record_is_not_found() {
        // The start path calls set_acp_session_id right after the handshake
        // with the record committed; a missing row is an error the caller
        // SURFACES (a silently dropped resume id would be a lie — AI-18).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("ghost", "acp", "/x/agents/ghost"))
            .unwrap();
        let err = store
            .set_acp_session_id(&name("ghost"), Some("s-1"))
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn settle_spawn_record_retains_the_session_id_on_a_pid0_seed() {
        // THE 14-2 settle: a record WITH a session id settles to a pid-0 seed
        // row carrying {policy, count, acp_session_id} — the shape adoption
        // skips (pid 0) and the next start reads the id from. A record
        // WITHOUT an id settles byte-identically to a plain clear.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("acp-1", "acp", "/x/agents/acp-1"))
            .unwrap();
        let mut rec = record("acp-1", 31, 330, 2);
        rec.last_known_cause = Some("crashed with code 1".to_string());
        rec.acp_session_id = Some("fake-session-1".to_string());
        store.upsert_spawn_record(&rec).unwrap();

        let retained = store.settle_spawn_record(&name("acp-1")).unwrap();
        assert!(retained, "an id-bearing record reports retention");
        let back = store
            .get_spawn_record(&name("acp-1"))
            .unwrap()
            .expect("the retention seed row exists");
        assert_eq!(
            back.fingerprint.pid, 0,
            "the seed row is pid-0 (adoption skips it)"
        );
        assert_eq!(
            back.acp_session_id.as_deref(),
            Some("fake-session-1"),
            "the id survives the settle"
        );
        assert_eq!(back.restart_policy, RestartPolicy::OnFailure);
        assert_eq!(back.restart_count, 2, "the honest count rides the seed");
        // set_acp_session_id still targets the seed row (the next start's
        // post-handshake write lands on it after the fresh upsert replaces it).
        store
            .set_acp_session_id(&name("acp-1"), Some("next-run"))
            .unwrap();
        // Settling again is fine (idempotent in effect) and still retains.
        assert!(store.settle_spawn_record(&name("acp-1")).unwrap());
        assert_eq!(
            store
                .get_spawn_record(&name("acp-1"))
                .unwrap()
                .unwrap()
                .acp_session_id
                .as_deref(),
            Some("next-run")
        );

        // The id-less settle: nothing retained, no row left.
        store
            .create_instance(&sample("acp-2", "acp", "/x/agents/acp-2"))
            .unwrap();
        store
            .upsert_spawn_record(&record("acp-2", 32, 340, 0))
            .unwrap();
        let retained = store.settle_spawn_record(&name("acp-2")).unwrap();
        assert!(!retained);
        assert!(store.get_spawn_record(&name("acp-2")).unwrap().is_none());
        // Settling an absent record is a success no-op.
        assert!(!store.settle_spawn_record(&name("acp-2")).unwrap());
    }

    #[test]
    fn upsert_replaces_an_existing_record() {
        // The UNIQUE(instance_id) upsert replaces on conflict (a re-spawn or a
        // restart re-arming the record).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_spawn_record(&record("demo", 1, 100, 0))
            .unwrap();
        store
            .upsert_spawn_record(&record("demo", 2, 200, 3))
            .unwrap();
        let back = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(back.fingerprint, ProcessFingerprint::new(2, 200));
        assert_eq!(back.restart_count, 3);
        // Exactly one row (replaced, not duplicated).
        let all = store.list_spawn_records().unwrap();
        assert_eq!(all.len(), 1);
    }

    // ---- Story 15-2: the spawn record's run_id (schema v9) ----

    #[test]
    fn run_id_round_trips_and_resets_with_the_record() {
        // The v9 column rides the record both ways: Some on write, Some on
        // read (get AND list — the reconcile input), and a FRESH upsert (the
        // next genuine start/restart) replaces it with the new Run's id —
        // the Run resets exactly when a new process is spawned.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("away", "mock", "/x/agents/away"))
            .unwrap();
        let mut rec = record("away", 111, 222, 0);
        let first = crate::domain::RunId::mint();
        rec.run_id = Some(first.clone());
        store.upsert_spawn_record(&rec).unwrap();
        let back = store.get_spawn_record(&name("away")).unwrap().unwrap();
        assert_eq!(
            back.run_id.as_ref(),
            Some(&first),
            "the id must ride the record"
        );
        let listed = store.list_spawn_records().unwrap();
        assert_eq!(listed[0].run_id.as_ref(), Some(&first));

        // A genuine restart rewrites the record with a FRESH id.
        let second = crate::domain::RunId::mint();
        let mut restarted = record("away", 112, 223, 1);
        restarted.run_id = Some(second.clone());
        store.upsert_spawn_record(&restarted).unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("away"))
                .unwrap()
                .unwrap()
                .run_id,
            Some(second),
            "the fresh upsert replaces the Run id (the Run resets on respawn)"
        );

        // set_spawn_run_id is the adoption back-compat write: a minted id
        // lands on the row (pre-v9 records read None; the engine writes the
        // mint back so the note is one-time). The CAS matches the record's
        // OWN fingerprint — the read the adoption path performed.
        let minted = crate::domain::RunId::mint();
        store
            .set_spawn_run_id(&name("away"), &minted, &restarted.fingerprint)
            .unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("away"))
                .unwrap()
                .unwrap()
                .run_id,
            Some(minted)
        );

        // The settle drops the Run identity with the live record: the
        // retained pid-0 seed carries NO run id (a stopped instance has no
        // current Run).
        let mut settling = record("away", 113, 224, 1);
        settling.acp_session_id = Some("sess".to_string());
        settling.run_id = Some(crate::domain::RunId::mint());
        store.upsert_spawn_record(&settling).unwrap();
        assert!(store.settle_spawn_record(&name("away")).unwrap());
        let seed = store.get_spawn_record(&name("away")).unwrap().unwrap();
        assert_eq!(seed.fingerprint.pid, 0);
        assert_eq!(seed.run_id, None, "the settle seed carries no Run identity");
    }

    #[test]
    fn set_spawn_run_id_for_a_missing_record_is_not_found() {
        // The adoption path's back-compat write surfaces a missing row (a
        // silently dropped Run identity would re-break per-command Runs
        // with no trace — AI-18).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("ghost", "mock", "/x/agents/ghost"))
            .unwrap();
        let err = store
            .set_spawn_run_id(
                &name("ghost"),
                &crate::domain::RunId::mint(),
                &ProcessFingerprint::new(9, 99),
            )
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn set_spawn_run_id_never_stomps_a_concurrent_fresh_record() {
        // Review round 1 — the CAS: the adoption path read the record under
        // fingerprint A, but a CONCURRENT stop→start replaced the row with a
        // fresh fingerprint B carrying its OWN Run id before the adoption
        // mint was written. The stale mint must NOT land (the fresh record's
        // id stands) and the loss must SURFACE as a Backend error naming the
        // race — never a silent Ok (the "minted and persisted" note must not
        // lie, AI-18).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("racy", "mock", "/x/agents/racy"))
            .unwrap();
        // The record the adoption path read (fingerprint A, pre-v9 NULL id).
        store
            .upsert_spawn_record(&record("racy", 111, 222, 0))
            .unwrap();
        let stale_read = record("racy", 111, 222, 0).fingerprint;
        // The concurrent stop→start's FRESH record (fingerprint B + its own
        // minted Run id) — written between the adoption's read and its mint.
        let fresh_run = RunId::mint();
        let mut fresh = record("racy", 333, 444, 0);
        fresh.run_id = Some(fresh_run.clone());
        store.upsert_spawn_record(&fresh).unwrap();

        let err = store
            .set_spawn_run_id(&name("racy"), &RunId::mint(), &stale_read)
            .unwrap_err();
        match err {
            StoreError::Backend(detail) => {
                assert!(
                    detail.contains("concurrent stop→start won the race"),
                    "the losing write must NAME the race: {detail}"
                );
            }
            other => panic!("the CAS loss must surface as Backend, got {other:?}"),
        }
        // The fresh record's own Run id SURVIVED untouched.
        assert_eq!(
            store
                .get_spawn_record(&name("racy"))
                .unwrap()
                .unwrap()
                .run_id,
            Some(fresh_run),
            "a stale adoption mint must never stomp a concurrent fresh Run"
        );
    }

    #[test]
    fn an_empty_string_run_id_column_reads_as_none() {
        // Review round 1 — the row builder's honest degrade: a zero-length
        // raw value is never a Run id (a hand-edited or damaged row), so both
        // the single read and the reconcile list read None — adoption then
        // mints once through the normal pre-v9 back-compat path instead of
        // round-tripping a nonsense empty id.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("empty", "mock", "/x/agents/empty"))
            .unwrap();
        store
            .upsert_spawn_record(&record("empty", 111, 222, 0))
            .unwrap();
        store
            .conn
            .execute(
                "UPDATE agent_runtime SET run_id = '' \
                 WHERE instance_id = (SELECT id FROM agent_instances WHERE name = 'empty')",
                [],
            )
            .unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("empty"))
                .unwrap()
                .unwrap()
                .run_id,
            None,
            "an empty raw value reads as None on the single get"
        );
        let listed = store.list_spawn_records().unwrap();
        assert_eq!(
            listed[0].run_id, None,
            "an empty raw value reads as None on the reconcile list too"
        );
    }

    #[test]
    fn pre_v9_spawn_record_migrates_to_a_none_run_id() {
        // Back-compat (the I/O matrix's pre-v9 row): a v8 DB whose
        // agent_runtime rows predate the run_id column migrates additively —
        // every existing row reads run_id = None (adoption mints + writes
        // back), and user_version lands at 9.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            // Hand-build a v8-shaped DB: v1..v8 DDL + a spawn-record row with
            // the v8 column set, stamped at user_version 8.
            conn.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE agent_instances (
                     id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE,
                     kind TEXT NOT NULL, state TEXT NOT NULL,
                     agent_home TEXT NOT NULL, created_at TEXT NOT NULL,
                     updated_at TEXT NOT NULL);
                 CREATE TABLE usage_events (
                     id INTEGER PRIMARY KEY,
                     instance_id INTEGER NOT NULL REFERENCES agent_instances(id) ON DELETE CASCADE,
                     run_id TEXT NOT NULL, input_tokens INTEGER NOT NULL,
                     output_tokens INTEGER NOT NULL, metering_source TEXT NOT NULL,
                     occurred_at TEXT NOT NULL, sequence INTEGER NOT NULL DEFAULT 0,
                     input_micros_per_1m INTEGER, output_micros_per_1m INTEGER,
                     cached_tokens INTEGER, cached_micros_per_1m INTEGER);
                 CREATE INDEX idx_usage_events_instance ON usage_events(instance_id);
                 CREATE TABLE agent_runtime (
                     id INTEGER PRIMARY KEY,
                     instance_id INTEGER NOT NULL UNIQUE REFERENCES agent_instances(id) ON DELETE CASCADE,
                     pid INTEGER NOT NULL, start_time INTEGER NOT NULL,
                     restart_policy TEXT NOT NULL, restart_count INTEGER NOT NULL DEFAULT 0,
                     last_known_cause TEXT, detached INTEGER NOT NULL DEFAULT 0,
                     acp_session_id TEXT);
                 PRAGMA user_version = 8;
                 COMMIT;",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, updated_at) VALUES ('legacy', 'mock', 'running', '/x', '2026-10-16T00:00:00Z', '2026-10-16T00:00:00Z')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, restart_count, last_known_cause, detached, acp_session_id) VALUES (1, 4242, 77, 'on-failure', 0, NULL, 1, NULL)",
                [],
            )
            .unwrap();
        }
        // Reopen: the v9 ALTER adds the column (NULL for the legacy row).
        let store = SqliteStore::open(&db).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        // PINNED LITERAL (AI-66 #5, review round 1): the migrated version is
        // 11 (the v11 step, the adoption-lease columns, is the current last
        // step).
        assert_eq!(version, SCHEMA_VERSION);
        let rec = store.get_spawn_record(&name("legacy")).unwrap().unwrap();
        assert_eq!(rec.fingerprint.pid, 4242, "the legacy row survives");
        assert!(rec.detach, "the legacy detached flag survives");
        assert_eq!(rec.run_id, None, "a pre-v9 record reads run_id = None");
    }

    #[test]
    fn pre_v10_spawn_record_migrates_to_a_none_owner_and_round_trips() {
        // Back-compat (the live-owner adoption boundary): a v9 DB whose
        // agent_runtime rows predate the owner columns migrates additively —
        // every existing row reads owner = None (the pre-boundary adopt
        // posture), user_version lands at 10, and a record written WITH an
        // owner round-trips the fingerprint exactly (the pid + start-time
        // identity the adoption gate probes).
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            // Hand-build a v9-shaped DB: the v1..v8 DDL + the v9 run_id
            // column, stamped at user_version 9.
            conn.execute_batch(
                "BEGIN IMMEDIATE;\n                 CREATE TABLE agent_instances (\n                     id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE,\n                     kind TEXT NOT NULL, state TEXT NOT NULL,\n                     agent_home TEXT NOT NULL, created_at TEXT NOT NULL,\n                     updated_at TEXT NOT NULL);\n                 CREATE TABLE usage_events (\n                     id INTEGER PRIMARY KEY,\n                     instance_id INTEGER NOT NULL REFERENCES agent_instances(id) ON DELETE CASCADE,\n                     run_id TEXT NOT NULL, input_tokens INTEGER NOT NULL,\n                     output_tokens INTEGER NOT NULL, metering_source TEXT NOT NULL,\n                     occurred_at TEXT NOT NULL, sequence INTEGER NOT NULL DEFAULT 0,\n                     input_micros_per_1m INTEGER, output_micros_per_1m INTEGER,\n                     cached_tokens INTEGER, cached_micros_per_1m INTEGER);\n                 CREATE INDEX idx_usage_events_instance ON usage_events(instance_id);\n                 CREATE TABLE agent_runtime (\n                     id INTEGER PRIMARY KEY,\n                     instance_id INTEGER NOT NULL UNIQUE REFERENCES agent_instances(id) ON DELETE CASCADE,\n                     pid INTEGER NOT NULL, start_time INTEGER NOT NULL,\n                     restart_policy TEXT NOT NULL, restart_count INTEGER NOT NULL DEFAULT 0,\n                     last_known_cause TEXT, detached INTEGER NOT NULL DEFAULT 0,\n                     acp_session_id TEXT, run_id TEXT);\n                 PRAGMA user_version = 9;\n                 COMMIT;",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, updated_at) VALUES ('legacy', 'mock', 'running', '/x', '2026-10-22T00:00:00Z', '2026-10-22T00:00:00Z')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, restart_count, last_known_cause, detached, acp_session_id, run_id) VALUES (1, 4242, 77, 'on-failure', 0, NULL, 0, NULL, NULL)",
                [],
            )
            .unwrap();
        }
        // Reopen: the v10 ALTERs add the owner columns (NULL for the legacy
        // row), the v11 ALTERs add the lease columns (NULL likewise).
        let store = SqliteStore::open(&db).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        // PINNED LITERAL (AI-66 #5, review round 1): the migrated version is
        // 11 (the v11 step, the adoption-lease columns, is the current last
        // step).
        assert_eq!(version, SCHEMA_VERSION);
        let rec = store.get_spawn_record(&name("legacy")).unwrap().unwrap();
        assert_eq!(rec.fingerprint.pid, 4242, "the legacy row survives");
        assert!(!rec.detach, "the legacy attached flag survives");
        assert_eq!(
            rec.owner, None,
            "a pre-v10 record reads owner = None (the pre-boundary adopt posture)"
        );
        assert_eq!(
            rec.lease, None,
            "a pre-v11 record reads lease = None (the pre-lease adopt posture: no \
             concurrent adoption to arbitrate)"
        );
        // A record written WITH an owner round-trips the exact fingerprint —
        // the identity a later engine's live-owner probe compares against.
        let mut stamped = rec.clone();
        stamped.owner = Some(ProcessFingerprint::new(31337, 987_654_321));
        store.upsert_spawn_record(&stamped).unwrap();
        let back = store.get_spawn_record(&name("legacy")).unwrap().unwrap();
        assert_eq!(
            back.owner,
            Some(ProcessFingerprint::new(31337, 987_654_321)),
            "the owner fingerprint round-trips exactly"
        );
    }

    #[test]
    fn adoption_lease_round_trips_and_resets_on_a_genuine_respawn() {
        // Schema v11: the lease is a first-class record field — it round-trips
        // the exact fingerprint through the upsert, and a GENUINE (re)spawn
        // (the spawn paths always construct `lease: None`) RESETS it: a stale
        // lease from a dead supervised lifetime must never outlive the
        // process it arbitrated.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let mut rec = record("demo", 4321, 987_654, 0);
        rec.lease = Some(ProcessFingerprint::new(31337, 987_654_321));
        store.upsert_spawn_record(&rec).unwrap();
        let back = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(
            back.lease,
            Some(ProcessFingerprint::new(31337, 987_654_321)),
            "the leaseholder fingerprint round-trips exactly"
        );
        // A genuine respawn rewrites the record (new process lifetime) with
        // no lease — through the same upsert the spawn path uses.
        let mut fresh = record("demo", 5555, 111_222, 0);
        fresh.lease = None;
        store.upsert_spawn_record(&fresh).unwrap();
        let back = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(back.fingerprint.pid, 5555, "the respawned record stands");
        assert_eq!(back.lease, None, "the respawn reset the stale lease");
    }

    #[test]
    fn adoption_lease_cas_wins_exactly_once_and_turns_over_a_dead_holder() {
        // The concurrent-adoption arbiter (issue #328): the compare-and-set
        // fires only under the lease value the caller READ — so the FIRST
        // adopter from `None` wins, the SECOND (still expecting `None`)
        // loses without an error, and a later engine turns the lease over a
        // DEAD holder's stale fingerprint exactly once.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_spawn_record(&record("demo", 4321, 987_654, 0))
            .unwrap();

        let engine_a = ProcessFingerprint::new(101, 1_001);
        let engine_b = ProcessFingerprint::new(102, 1_002);
        // Winner: None -> A (the un-leased record's first adopter).
        assert!(
            store
                .try_acquire_adoption_lease(&name("demo"), None, engine_a)
                .unwrap(),
            "the first adopter from no lease wins"
        );
        assert_eq!(
            store
                .get_spawn_record(&name("demo"))
                .unwrap()
                .unwrap()
                .lease,
            Some(engine_a),
            "the winner's fingerprint is persisted"
        );
        // Loser: B still expects None — the guard moved, so the UPDATE
        // misses. Ok(false), never an error: the caller skips the record.
        assert!(
            !store
                .try_acquire_adoption_lease(&name("demo"), None, engine_b)
                .unwrap(),
            "a concurrent second adopter loses the race with Ok(false)"
        );
        assert_eq!(
            store
                .get_spawn_record(&name("demo"))
                .unwrap()
                .unwrap()
                .lease,
            Some(engine_a),
            "the loser's miss did not touch the lease"
        );
        // Turnover: after A dies, the next open reads Some(A) and
        // compare-and-sets over the dead holder's exact fingerprint.
        assert!(
            store
                .try_acquire_adoption_lease(&name("demo"), Some(engine_a), engine_b)
                .unwrap(),
            "a dead holder's lease turns over to the next adopter"
        );
        assert_eq!(
            store
                .get_spawn_record(&name("demo"))
                .unwrap()
                .unwrap()
                .lease,
            Some(engine_b),
            "the turnover stands"
        );
        // And the turnover is itself exclusive: a stale Some(A) expectation
        // now misses (B holds it).
        assert!(
            !store
                .try_acquire_adoption_lease(&name("demo"), Some(engine_a), engine_a)
                .unwrap(),
            "a stale expectation cannot re-acquire a turned-over lease"
        );
    }

    #[test]
    fn adoption_lease_cas_on_an_absent_record_is_not_an_error() {
        // A vanished record row adopts nothing: `Ok(false)`, never NotFound —
        // the caller treats false as "skip", and the record's disappearance
        // is its own truthful event.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("ghost", "mock", "/x/agents/ghost"))
            .unwrap();
        assert!(
            !store
                .try_acquire_adoption_lease(
                    &name("ghost"),
                    None,
                    ProcessFingerprint::new(101, 1_001)
                )
                .unwrap(),
            "an absent record row is Ok(false)"
        );
    }

    #[test]
    fn list_spawn_records_is_ordered_by_name() {
        let store = SqliteStore::open_in_memory().unwrap();
        for n in ["beta", "alpha", "gamma"] {
            store
                .create_instance(&sample(n, "mock", &format!("/x/agents/{n}")))
                .unwrap();
            store.upsert_spawn_record(&record(n, 10, 20, 0)).unwrap();
        }
        let names: Vec<String> = store
            .list_spawn_records()
            .unwrap()
            .iter()
            .map(|r| r.name.as_str().to_string())
            .collect();
        assert_eq!(names, vec!["alpha", "beta", "gamma"]);
    }

    #[test]
    fn upsert_spawn_record_for_missing_instance_is_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store
            .upsert_spawn_record(&record("ghost", 1, 1, 0))
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn set_restart_count_updates_count_and_cause() {
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_spawn_record(&record("demo", 5, 50, 0))
            .unwrap();
        store
            .set_restart_count(&name("demo"), 2, Some("crashed with code 1"))
            .unwrap();
        let back = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(back.restart_count, 2);
        assert_eq!(
            back.last_known_cause.as_deref(),
            Some("crashed with code 1")
        );
        // set_restart_count on an instance with no record is a harmless no-op.
        store
            .create_instance(&sample("norecord", "mock", "/x/agents/norecord"))
            .unwrap();
        store.set_restart_count(&name("norecord"), 9, None).unwrap();
        assert!(store.get_spawn_record(&name("norecord")).unwrap().is_none());
    }

    #[test]
    fn set_restart_policy_creates_then_updates_the_seed() {
        // AC4 per-instance config: setting the policy before a start creates a
        // policy-only record (pid 0); a later start-written record + a re-set
        // update only the policy, preserving the fingerprint + count.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        // No record yet → effective policy defaults (read via get_spawn_record).
        assert!(store.get_spawn_record(&name("demo")).unwrap().is_none());

        // Seed `never` before any start: creates a minimal policy-only record.
        store
            .set_restart_policy(&name("demo"), RestartPolicy::Never)
            .unwrap();
        let seed = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(seed.restart_policy, RestartPolicy::Never);
        assert_eq!(seed.fingerprint, ProcessFingerprint::new(0, 0));
        assert_eq!(seed.restart_count, 0);

        // A start writes the real fingerprint + count; then re-setting the policy
        // updates ONLY the policy.
        store
            .upsert_spawn_record(&record("demo", 99, 999, 4))
            .unwrap();
        store
            .set_restart_policy(&name("demo"), RestartPolicy::OnFailure)
            .unwrap();
        let back = store.get_spawn_record(&name("demo")).unwrap().unwrap();
        assert_eq!(back.restart_policy, RestartPolicy::OnFailure);
        assert_eq!(back.fingerprint, ProcessFingerprint::new(99, 999));
        assert_eq!(back.restart_count, 4, "count preserved across a policy set");
    }

    #[test]
    fn set_restart_policy_for_missing_instance_is_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store
            .set_restart_policy(&name("ghost"), RestartPolicy::Never)
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn set_restart_count_on_an_instance_without_a_record_is_a_noop() {
        // The no-record branch: setting a count for an instance that has no spawn
        // record (e.g. cleanly stopped between crash and update) is a harmless
        // no-op — no row is created, no error.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .set_restart_count(&name("demo"), 3, Some("ignored"))
            .unwrap();
        assert!(store.get_spawn_record(&name("demo")).unwrap().is_none());
        // Also a no-op for a wholly-absent instance.
        store.set_restart_count(&name("absent"), 1, None).unwrap();
    }

    #[test]
    fn list_spawn_records_flags_a_corrupt_name_row() {
        // The corrupt-name branch in list_spawn_records: a stored name that
        // violates the newtype rule is flagged CorruptRow on read.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('Bad Name', 'mock', 'running', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
        let id: i64 = store
            .conn
            .query_row(
                "SELECT id FROM agent_instances WHERE name = 'Bad Name'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        store
            .conn
            .execute(
                "INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, restart_count) \
                 VALUES (?1, 1, 1, 'on-failure', 0)",
                [id],
            )
            .unwrap();
        let err = store.list_spawn_records().unwrap_err();
        assert!(
            matches!(&err, StoreError::CorruptRow { name, .. } if name == "Bad Name"),
            "got {err:?}"
        );
    }

    #[test]
    fn spawn_record_cascades_on_instance_delete() {
        // Removing the instance drops its runtime row (FK ON DELETE CASCADE).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_spawn_record(&record("demo", 7, 70, 1))
            .unwrap();
        store.delete_instance(&name("demo")).unwrap();
        let remaining: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM agent_runtime", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0, "runtime row must cascade-delete");
    }

    #[test]
    fn corrupt_restart_policy_row_is_reported() {
        // A stored policy the domain cannot decode is flagged CorruptRow on read.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let id = store.instance_id(&name("demo")).unwrap().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, restart_count) \
                 VALUES (?1, 1, 1, 'teleport-on-failure', 0)",
                [id],
            )
            .unwrap();
        let err = store.get_spawn_record(&name("demo")).unwrap_err();
        assert!(
            matches!(&err, StoreError::CorruptRow { name, detail }
                if name == "demo" && detail.contains("teleport-on-failure")),
            "got {err:?}"
        );
    }

    #[test]
    fn migration_v1_db_upgrades_to_v2_preserving_rows() {
        // A DB written at schema v1 (no agent_runtime table) must upgrade to v2
        // on open — the step migration adds the table WITHOUT dropping the v1
        // rows. Simulate a v1 DB by creating the v1 schema + a row, then reopen.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch("PRAGMA user_version = 1").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
        }
        // Reopen: migrator steps 1 → 2, adds agent_runtime, keeps the row.
        let store = SqliteStore::open(&db).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert!(store.get_instance(&name("legacy")).unwrap().is_some());
        // The new table exists and is usable.
        store
            .upsert_spawn_record(&record("legacy", 3, 30, 0))
            .unwrap();
        assert!(store.get_spawn_record(&name("legacy")).unwrap().is_some());
    }

    #[test]
    fn migration_resumes_from_a_db_frozen_mid_migration() {
        // Story 11-3 (B3): the crash window the OLD batch-then-stamp migrator
        // had — a process death between applying the v1 batch and writing the
        // version stamp — left a DB whose v1 objects EXIST but whose
        // `user_version` is still the 0 default. Reopening must NOT die on
        // "table already exists": the IF NOT EXISTS CREATEs no-op, the
        // remaining steps apply inside their own transactions, the version
        // stamps to the target, and the rows written before the crash survive.
        // (Under the new per-step transaction this frozen state can no longer
        // be PRODUCED by a crash — that is exactly the point; the test
        // simulates the state the old engine could leave behind.)
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            // The crash simulation: the v1 DDL is on disk, the stamp is NOT —
            // user_version stays at its 0 default.
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('frozen', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
        }
        // Reopen: the migrator resumes from 0 OVER the existing objects —
        // no "table already exists", every step's transaction commits, and the
        // pre-crash row survives.
        let store = SqliteStore::open(&db).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION, "the target version is stamped");
        assert!(
            store.get_instance(&name("frozen")).unwrap().is_some(),
            "the row written before the crash must survive the resumed migration"
        );
        // The formerly-missing machinery is real and usable.
        store
            .upsert_spawn_record(&record("frozen", 4, 40, 0))
            .unwrap();
        assert!(store.get_spawn_record(&name("frozen")).unwrap().is_some());
    }

    #[test]
    fn migration_legacy_freeze_in_the_alter_window_fails_loud() {
        // Story 11-3 (B3, review loop 1): the ONE legacy frozen state the
        // resumed migration cannot heal — the OLD batch-then-stamp migrator
        // died after v3's `ALTER TABLE ... ADD COLUMN` but before its stamp, so
        // the column is already on disk with `user_version` still 0. SQLite has
        // no `IF NOT EXISTS` for ADD COLUMN, so the reopen FAILS LOUD on
        // "duplicate column name" — the documented, honest contract (see the
        // module doc): the state predates this migrator, is unreachable for
        // crashes under the transactional steps, and the error names the real
        // problem instead of silently mis-recovering. This test pins that
        // boundary so a future change cannot quietly turn it into a wrong
        // success or an obscure failure.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            // The v3 ALTER is ON DISK — the simulated legacy crash window.
            conn.execute_batch(SCHEMA_V3).unwrap();
            // ... and the stamp is NOT: user_version stays 0.
            let version: i64 = conn
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap();
            assert_eq!(
                version, 0,
                "the legacy crash window: DDL applied, stamp lost"
            );
        }
        let open_result = SqliteStore::open(&db);
        let err = open_result
            .err()
            .expect("the legacy ALTER-window freeze must fail loud, not silently recover");
        let text = err.to_string();
        assert!(
            text.to_lowercase().contains("duplicate column"),
            "the error must name the real problem (duplicate column), got: {text}"
        );
    }

    // ---- Story 3-1: the Usage Ledger write + reads + dedup (AD-6/AD-7) ----

    fn usage_event(instance: &str, run: &str, seq: u64, input: u64, output: u64) -> UsageEvent {
        UsageEvent {
            instance: Some(instance.to_string()),
            call_id: None,
            run_id: RunId::from_wire(run),
            input_tokens: input,
            output_tokens: output,
            // A freshly-assembled event's cached subset is KNOWN (known-zero here
            // — the helper's legacy shape); story-14-6 tests override it.
            cached_tokens: Some(0),
            metering_source: "self-reported".to_string(),
            sequence: seq,
            occurred_at: "2026-07-06T00:00:00Z".to_string(),
        }
    }

    // ---- Story 3-3: per-event Rate persistence + derived cost (no-retro-repricing) ----

    #[test]
    fn cost_totals_prices_each_row_at_its_persisted_rate() {
        // AC-A: the derived cost sums each row priced at ITS OWN stored Rate. One
        // event of 1M in + 1M out at $3/$15 per 1M = $3 + $15 = $18 = 18_000_000
        // micros.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let rate = Rate::new(3_000_000, 15_000_000);
        store
            .record_usage_event(
                &usage_event("demo", "run-1", 0, 1_000_000, 1_000_000),
                Some(rate),
            )
            .unwrap();
        assert_eq!(
            store.cost_totals(&name("demo")).unwrap(),
            Micros(18_000_000)
        );
        assert_eq!(
            store
                .run_cost_totals(&name("demo"), &RunId::from_wire("run-1"))
                .unwrap(),
            Micros(18_000_000)
        );
    }

    #[test]
    fn cost_totals_a_null_rate_row_contributes_zero() {
        // AC-B: an event committed with NO Rate (None → NULL columns) contributes $0
        // to the derived cost — an honestly-absent dollar figure, never fabricated.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .record_usage_event(&usage_event("demo", "run-1", 0, 1_000_000, 1_000_000), None)
            .unwrap();
        assert_eq!(store.cost_totals(&name("demo")).unwrap(), Micros::ZERO);
    }

    #[test]
    fn cost_totals_no_retro_repricing_each_event_keeps_its_own_rate() {
        // AC-A (the crux): a Rate change re-prices FUTURE events only. Event 1 at
        // $3/1M input; event 2 at a DOUBLED $6/1M input. The cumulative cost is the
        // SUM of each priced at its OWN rate (1M×$3 + 1M×$6 = $3 + $6 = $9), NOT the
        // whole history re-priced at the new rate (which would be $6 + $6 = $12).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .record_usage_event(
                &usage_event("demo", "run-1", 0, 1_000_000, 0),
                Some(Rate::new(3_000_000, 0)),
            )
            .unwrap();
        store
            .record_usage_event(
                &usage_event("demo", "run-1", 1, 1_000_000, 0),
                Some(Rate::new(6_000_000, 0)),
            )
            .unwrap();
        assert_eq!(
            store.cost_totals(&name("demo")).unwrap(),
            Micros(9_000_000),
            "each event keeps the rate in force when it was consumed (no retro-repricing)"
        );
    }

    #[test]
    fn cost_totals_of_absent_instance_is_zero() {
        let store = SqliteStore::open_in_memory().unwrap();
        assert_eq!(store.cost_totals(&name("ghost")).unwrap(), Micros::ZERO);
        assert_eq!(
            store
                .run_cost_totals(&name("ghost"), &RunId::from_wire("run-x"))
                .unwrap(),
            Micros::ZERO
        );
    }

    #[test]
    fn cost_totals_saturates_on_a_runaway_row() {
        // The billing overflow guard end-to-end: u64::MAX tokens × a large rate must
        // SATURATE (i64::MAX micros), never wrap to a small/negative cost that would
        // silently un-breach. cost_micros saturates per row; the sum saturates too.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .record_usage_event(
                &usage_event("demo", "run-1", 0, u64::MAX, u64::MAX),
                Some(Rate::new(u64::MAX, u64::MAX)),
            )
            .unwrap();
        assert_eq!(store.cost_totals(&name("demo")).unwrap(), Micros(i64::MAX));
    }

    #[test]
    fn cost_totals_per_row_rounding_is_an_upper_bound() {
        // The rounding DIRECTION (documented on sum_cost_saturating): the cost is
        // summed PER ROW, each round-half-up INDEPENDENTLY, so the per-run/cumulative
        // total is an UPPER BOUND vs pricing the same tokens aggregated once — it
        // ALWAYS rounds up, NEVER under-counts. That is why enforcement (which reads
        // this same sum) and display AGREE, and why a cap can only breach marginally
        // EARLY, never late.
        //
        // Construct a case where per-row rounding demonstrably rounds UP: a rate of
        // 1_500_000 micros/1M (= $1.50/1M) applied to ONE input token per row rounds
        // each row's 1.5-micro cost UP to 2 micros. Four such rows:
        //   * per-row total = 4 × round(1.5) = 4 × 2 = 8 micros.
        //   * the SAME 4 tokens priced ONCE = round(4 × 1.5) = round(6.0) = 6 micros.
        // So the per-row total (8) STRICTLY EXCEEDS the single-aggregate price (6) —
        // the systematic, always-up sub-cent over-estimate.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let rate = Rate::new(1_500_000, 0);
        for seq in 0..4 {
            store
                .record_usage_event(&usage_event("demo", "run-1", seq, 1, 0), Some(rate))
                .unwrap();
        }

        let per_row_total = store.cost_totals(&name("demo")).unwrap();
        // The single-aggregate price of the identical tokens (4 input tokens once).
        // `None` cached routes through the cached-aware entry's conservative
        // default, which IS the plain derivation (pinned in cost.rs unit tests).
        let aggregate_once = cost_micros_with_cached(4, 0, None, &rate);

        assert_eq!(
            per_row_total,
            Micros(8),
            "four rows each round 1.5 → 2 micros"
        );
        assert_eq!(
            aggregate_once,
            Micros(6),
            "4 tokens priced once = round(6.0)"
        );
        // The DIRECTION pin: the per-row total is an upper bound (never under-counts).
        assert!(
            per_row_total >= aggregate_once,
            "per-row rounding must be an upper bound (never under-count): {:?} >= {:?}",
            per_row_total,
            aggregate_once
        );
        // Here the bias is strictly positive (this is the over-estimate, not a tie).
        assert!(
            per_row_total > aggregate_once,
            "this construction demonstrates the strict always-up bias"
        );
    }

    #[test]
    fn record_usage_event_inserts_then_dedups_a_replay() {
        // AC-A: a new event inserts (Inserted); the SAME event replayed returns
        // DuplicateReplay and does NOT add a row — the no-double-count DB invariant.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();

        let first = store
            .record_usage_event(&usage_event("demo", "run-1", 0, 10, 20), None)
            .unwrap();
        assert_eq!(first, RecordOutcome::Inserted);
        assert_eq!(store.count_usage_events(&name("demo")).unwrap(), 1);

        // Replay the exact same (run_id, sequence): recognized, NOT re-inserted.
        let replay = store
            .record_usage_event(&usage_event("demo", "run-1", 0, 10, 20), None)
            .unwrap();
        assert_eq!(replay, RecordOutcome::DuplicateReplay);
        assert_eq!(
            store.count_usage_events(&name("demo")).unwrap(),
            1,
            "a replayed batch must not add a row (no double-count)"
        );
        // And the totals are unchanged (10/20, not 20/40).
        let totals = store.usage_totals(&name("demo")).unwrap();
        assert_eq!(totals.input_tokens, 10);
        assert_eq!(totals.output_tokens, 20);
    }

    #[test]
    fn per_run_and_cumulative_totals_sum_across_two_runs() {
        // AC-B: per-run totals scope to (instance, run_id); cumulative sums all runs.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        // Run 1: two events.
        store
            .record_usage_event(&usage_event("demo", "run-1", 0, 10, 1), None)
            .unwrap();
        store
            .record_usage_event(&usage_event("demo", "run-1", 1, 20, 2), None)
            .unwrap();
        // Run 2: one event (same sequence 0 is fine — different run_id).
        store
            .record_usage_event(&usage_event("demo", "run-2", 0, 100, 5), None)
            .unwrap();

        let run1 = store
            .run_usage_totals(&name("demo"), &RunId::from_wire("run-1"))
            .unwrap();
        assert_eq!(run1.input_tokens, 30);
        assert_eq!(run1.output_tokens, 3);
        let run2 = store
            .run_usage_totals(&name("demo"), &RunId::from_wire("run-2"))
            .unwrap();
        assert_eq!(run2.input_tokens, 100);
        assert_eq!(run2.output_tokens, 5);
        // Cumulative = sum over all rows (input 10+20+100=130, output 1+2+5=8).
        let cumulative = store.usage_totals(&name("demo")).unwrap();
        assert_eq!(cumulative.input_tokens, 130);
        assert_eq!(cumulative.output_tokens, 8);
    }

    #[test]
    fn same_sequence_different_run_is_not_a_duplicate() {
        // The dedup key is (instance_id, run_id, sequence): the SAME sequence under a
        // DIFFERENT run_id is a distinct event (a restart opens a new Run — AC-B).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert_eq!(
            store
                .record_usage_event(&usage_event("demo", "run-a", 0, 1, 1), None)
                .unwrap(),
            RecordOutcome::Inserted
        );
        assert_eq!(
            store
                .record_usage_event(&usage_event("demo", "run-b", 0, 1, 1), None)
                .unwrap(),
            RecordOutcome::Inserted,
            "same sequence, different run → a new event, not a replay"
        );
        assert_eq!(store.count_usage_events(&name("demo")).unwrap(), 2);
    }

    #[test]
    fn usage_totals_of_absent_or_unmetered_instance_is_zero() {
        // Mirrors count_usage_events: an absent instance and an instance with no
        // events both total zero (a truthful zero, not an error).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert_eq!(
            store.usage_totals(&name("demo")).unwrap(),
            UsageTotals::zero()
        );
        assert_eq!(
            store.usage_totals(&name("absent")).unwrap(),
            UsageTotals::zero()
        );
        assert_eq!(
            store
                .run_usage_totals(&name("absent"), &RunId::from_wire("run-x"))
                .unwrap(),
            UsageTotals::zero()
        );
    }

    #[test]
    fn record_usage_event_for_missing_instance_is_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store
            .record_usage_event(&usage_event("ghost", "run-1", 0, 1, 1), None)
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn recorded_usage_cascades_on_instance_delete() {
        // ON DELETE CASCADE removes the instance's ledger rows (the FR-22 discipline
        // + the existing cascade test, now via the real writer).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .record_usage_event(&usage_event("demo", "run-1", 0, 5, 5), None)
            .unwrap();
        store.delete_instance(&name("demo")).unwrap();
        let remaining: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM usage_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            remaining, 0,
            "usage rows must cascade-delete with the instance"
        );
    }

    #[test]
    fn classify_usage_insert_maps_unique_to_replay_and_others_to_none() {
        // Directly exercise the classifier: a CHECK-constraint failure (a
        // ConstraintViolation that is NOT unique/primary-key) maps to None (→ the
        // caller surfaces a backend error), while a genuine UNIQUE maps to a replay.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .conn
            .execute_batch("CREATE TABLE check_probe (n INTEGER CHECK (n > 0))")
            .unwrap();
        let check_err = store
            .conn
            .execute("INSERT INTO check_probe (n) VALUES (0)", [])
            .unwrap_err();
        assert_eq!(
            classify_usage_insert(&check_err),
            None,
            "a non-unique constraint must not masquerade as a replay"
        );
        // A real UNIQUE violation: insert the same ledger key twice at the SQL level.
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .record_usage_event(&usage_event("demo", "run-1", 0, 1, 1), None)
            .unwrap();
        let id = store.instance_id(&name("demo")).unwrap().unwrap();
        let dup_err = store
            .conn
            .execute(
                "INSERT INTO usage_events \
                 (instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at, sequence) \
                 VALUES (?1, 'run-1', 1, 1, 'self-reported', '2026-07-06T00:00:00Z', 0)",
                [id],
            )
            .unwrap_err();
        assert_eq!(
            classify_usage_insert(&dup_err),
            Some(RecordOutcome::DuplicateReplay)
        );
    }

    #[test]
    fn huge_u64_tokens_clamp_positive_and_do_not_poison_the_sum() {
        // C1/C2 (billing-corruption boundary): a u64 token count above i64::MAX
        // (here u64::MAX) must be SATURATE-CLAMPED to a positive i64 on write, never
        // a bare `as i64` that bit-wraps NEGATIVE and then hides under the read's
        // `.max(0)` (a silent under-count). Assert the stored row is positive and the
        // surfaced cumulative is the correct clamped POSITIVE value — not negative,
        // not 0.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        // u64::MAX is i64::MAX + 1 (as u64) + i64::MAX; clamp_tokens caps it at i64::MAX.
        store
            .record_usage_event(&usage_event("demo", "run-1", 0, u64::MAX, u64::MAX), None)
            .unwrap();

        // The persisted row is a POSITIVE i64 (the clamp made a negative row
        // impossible), equal to i64::MAX.
        let (raw_in, raw_out): (i64, i64) = store
            .conn
            .query_row(
                "SELECT input_tokens, output_tokens FROM usage_events \
                 WHERE run_id = 'run-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(raw_in, i64::MAX, "input must clamp to i64::MAX, not wrap");
        assert_eq!(raw_out, i64::MAX, "output must clamp to i64::MAX, not wrap");
        assert!(
            raw_in > 0 && raw_out > 0,
            "a token row can never be negative"
        );

        // The surfaced cumulative is the clamped POSITIVE value (i64::MAX as u64),
        // NOT a negative masked to 0.
        let totals = store.usage_totals(&name("demo")).unwrap();
        assert_eq!(totals.input_tokens, i64::MAX as u64);
        assert_eq!(totals.output_tokens, i64::MAX as u64);
        // Per-Run read agrees.
        let run = store
            .run_usage_totals(&name("demo"), &RunId::from_wire("run-1"))
            .unwrap();
        assert_eq!(run.input_tokens, i64::MAX as u64);
    }

    #[test]
    fn cumulative_read_saturates_rather_than_wrapping_across_clamped_rows() {
        // C1/C2 read half: THREE clamped-max rows sum past u64::MAX; the Rust-side
        // saturating fold caps the surfaced total at u64::MAX instead of wrapping or
        // turning into a lossy float (a SQL SUM would overflow its i64 accumulator).
        // Distinct run_ids keep all three rows (the dedup key differs). Three, not
        // two, because 2*i64::MAX still fits in u64 (= u64::MAX-1) — it takes a third
        // to genuinely cross the boundary and force saturation.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        for run in ["run-1", "run-2", "run-3"] {
            store
                .record_usage_event(&usage_event("demo", run, 0, u64::MAX, u64::MAX), None)
                .unwrap();
        }
        // 3 * i64::MAX overflows u64 → saturates at u64::MAX (never negative/lossy).
        let totals = store.usage_totals(&name("demo")).unwrap();
        assert_eq!(totals.input_tokens, u64::MAX, "saturating, never wraps");
        assert_eq!(totals.output_tokens, u64::MAX);
    }

    #[test]
    fn non_replay_usage_insert_error_surfaces_the_original_text() {
        // Low-4: a usage-insert failure that is NOT a recognized replay must surface
        // the ORIGINAL rusqlite error text (diagnosable), not a hardcoded string.
        // Dropping the table makes the INSERT fail with "no such table" — a
        // non-constraint SqliteFailure the classifier maps to None.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        // Resolve the id BEFORE dropping (record_usage_event looks it up first).
        // Drop only usage_events so the instance lookup still succeeds and the INSERT
        // is what fails.
        store.conn.execute_batch("DROP TABLE usage_events").unwrap();
        let err = store
            .record_usage_event(&usage_event("demo", "run-1", 0, 1, 1), None)
            .unwrap_err();
        match err {
            StoreError::Backend(msg) => {
                assert!(
                    msg.contains("usage-event insert failed:") && msg.contains("usage_events"),
                    "must include the original error text, got: {msg}"
                );
            }
            other => panic!("expected Backend with original text, got {other:?}"),
        }
    }

    #[test]
    fn migration_v2_db_upgrades_to_v3_preserving_rows_and_adding_dedup() {
        // A DB written at schema v2 (usage_events without `sequence`, no dedup index)
        // upgrades to v3 on open: the v3 step ADDS the column + index WITHOUT dropping
        // v2 rows, and dedup then works. Mirrors migration_v1_db_upgrades_to_v2.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.execute_batch("PRAGMA user_version = 2").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
            // A pre-v3 usage row (no `sequence` column yet — the v1 shape).
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM agent_instances WHERE name = 'legacy'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            conn.execute(
                "INSERT INTO usage_events \
                 (instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at) \
                 VALUES (?1, 'run-old', 7, 8, 'self-reported', '2026-07-03T00:00:00Z')",
                [id],
            )
            .unwrap();
        }
        // Reopen: migrator steps 2 → 3, adds `sequence` + the dedup index, keeps rows.
        let store = SqliteStore::open(&db).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        // The pre-existing usage row survived (migrated with sequence defaulted to 0).
        assert_eq!(store.count_usage_events(&name("legacy")).unwrap(), 1);
        let totals = store.usage_totals(&name("legacy")).unwrap();
        assert_eq!(totals.input_tokens, 7);
        assert_eq!(totals.output_tokens, 8);
        // Dedup now works on the upgraded DB: a replay of the migrated row's key is a
        // no-op (the legacy row defaulted to sequence 0 under run-old).
        assert_eq!(
            store
                .record_usage_event(&usage_event("legacy", "run-old", 0, 7, 8), None)
                .unwrap(),
            RecordOutcome::DuplicateReplay,
            "the dedup index applies to migrated rows too"
        );
        assert_eq!(store.count_usage_events(&name("legacy")).unwrap(), 1);
    }

    #[test]
    fn migration_v1_db_upgrades_straight_to_v3() {
        // A v1 DB (no agent_runtime, no sequence) steps 1 → 2 → 3 in one open, and the
        // Usage Ledger dedup works afterward.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch("PRAGMA user_version = 1").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
        }
        let store = SqliteStore::open(&db).unwrap();
        assert_eq!(
            store
                .conn
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        // The v3 Usage Ledger write works on the fully-migrated DB.
        assert_eq!(
            store
                .record_usage_event(&usage_event("legacy", "run-1", 0, 3, 4), None)
                .unwrap(),
            RecordOutcome::Inserted
        );
        assert_eq!(store.count_usage_events(&name("legacy")).unwrap(), 1);
    }

    #[test]
    fn migration_pre_v4_row_prices_at_zero_never_retroactively_repriced() {
        // No-retroactive-repricing across the v3 → v4 schema step (story 3-3, AC-A):
        // a usage row written BEFORE SCHEMA_V4 (the v3 shape — with `sequence` but
        // WITHOUT the per-event rate columns) migrates to v4 with its two new rate
        // columns defaulted to NULL. A NULL rate means "no Rate in force when this
        // event was consumed", so the derived cost prices that legacy row at
        // Micros::ZERO — it is NEVER retroactively repriced at whatever Rate is
        // configured now. Mirrors migration_v2_db_upgrades_to_v3 + the cost_totals
        // tests.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            // Materialize the PRE-V4 schema: v1 + v2 + v3 (the rate columns do not
            // exist yet), stamped at user_version 3.
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.execute_batch(SCHEMA_V3).unwrap();
            conn.execute_batch("PRAGMA user_version = 3").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-05T00:00:00Z', '2026-07-05T00:00:00Z')",
                [],
            )
            .unwrap();
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM agent_instances WHERE name = 'legacy'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            // A pre-v4 usage row: the v3 column set (no rate columns) — a real,
            // token-bearing event committed before dollar metering existed. Under
            // run-old, sequence 0, 1M input + 1M output tokens.
            conn.execute(
                "INSERT INTO usage_events \
                 (instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at, sequence) \
                 VALUES (?1, 'run-old', 1000000, 1000000, 'self-reported', '2026-07-05T00:00:00Z', 0)",
                [id],
            )
            .unwrap();
        }
        // Reopen: the migrator steps 3 → 4, ADDING the two NULLABLE rate columns; the
        // pre-existing row's rate columns default to NULL.
        let store = SqliteStore::open(&db).unwrap();
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        // The legacy token row survived the migration.
        assert_eq!(store.count_usage_events(&name("legacy")).unwrap(), 1);
        let totals = store.usage_totals(&name("legacy")).unwrap();
        assert_eq!(totals.input_tokens, 1_000_000);
        assert_eq!(totals.output_tokens, 1_000_000);
        // THE no-retro-repricing assertion: the pre-v4 (NULL-rate) row prices at $0 —
        // NEVER repriced at any current Rate. Both the cumulative and per-run reads
        // agree.
        assert_eq!(
            store.cost_totals(&name("legacy")).unwrap(),
            Micros::ZERO,
            "a pre-v4 (NULL-rate) row must contribute $0, never be retroactively repriced"
        );
        assert_eq!(
            store
                .run_cost_totals(&name("legacy"), &RunId::from_wire("run-old"))
                .unwrap(),
            Micros::ZERO
        );
    }

    // ---- Story 5-1: the Memory Backing attachment table (AD-11/AD-6) ----

    fn backing(n: &str, kind: MemoryBackingKind, at: &str) -> MemoryBacking {
        MemoryBacking {
            name: name(n),
            kind,
            attached_at: at.to_string(),
        }
    }

    #[test]
    fn migration_v4_db_upgrades_to_v5_preserving_rows() {
        // Task 3.4: a DB written at schema v4 (no agent_memory_backing table)
        // upgrades to v5 on open — the step migration ADDS the table WITHOUT
        // dropping pre-existing instances/usage rows. Mirrors the v3→v4 test.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.execute_batch(SCHEMA_V3).unwrap();
            conn.execute_batch(SCHEMA_V4).unwrap();
            conn.execute_batch("PRAGMA user_version = 4").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM agent_instances WHERE name = 'legacy'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            conn.execute(
                "INSERT INTO usage_events \
                 (instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at, sequence) \
                 VALUES (?1, 'run-old', 10, 20, 'self-reported', '2026-07-06T00:00:00Z', 0)",
                [id],
            )
            .unwrap();
        }
        // Reopen: migrator steps 4 → 5 → 6 → 7 → 8 → 9 (each additive); user_version ==
        // 9 and every prior row survives.
        let store = SqliteStore::open(&db).unwrap();
        // PINNED LITERAL (AI-66 #5): assert the actual version, never the
        // constant the migrator stamps from — comparing to SCHEMA_VERSION would
        // pass even if the stamp and the constant drifted together. (The v9
        // step, story 15-2, is the current last step; bump this literal when
        // the next additive step lands.)
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        assert!(store.get_instance(&name("legacy")).unwrap().is_some());
        assert_eq!(
            store.usage_totals(&name("legacy")).unwrap(),
            UsageTotals {
                input_tokens: 10,
                output_tokens: 20,
                // A pre-v7 row's cached subset is UNKNOWN — the honest absence,
                // never a fabricated zero.
                cached_tokens: None,
            }
        );
        // The new table exists and is usable on the migrated DB.
        store
            .upsert_memory_backing(&backing("legacy", MemoryBackingKind::Filesystem, "t"))
            .unwrap();
        assert_eq!(
            store
                .get_memory_backing(&name("legacy"))
                .unwrap()
                .map(|b| b.kind),
            Some(MemoryBackingKind::Filesystem)
        );
    }

    #[test]
    fn migration_v5_db_upgrades_to_v6_preserving_records() {
        // Story 12-1 AMENDMENT: a DB written at schema v5 (agent_runtime
        // without the `detached` column) upgrades to v6 on open — the additive
        // ALTER lands with DEFAULT 0, so every pre-existing spawn record
        // reads as the supervised (non-detached) shape it was, and a record
        // written AFTER the migration round-trips the flag. Mirrors the
        // v4→v5 test.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.execute_batch(SCHEMA_V3).unwrap();
            conn.execute_batch(SCHEMA_V4).unwrap();
            conn.execute_batch(SCHEMA_V5).unwrap();
            conn.execute_batch("PRAGMA user_version = 5").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM agent_instances WHERE name = 'legacy'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            conn.execute(
                "INSERT INTO agent_runtime \
                 (instance_id, pid, start_time, restart_policy, restart_count) \
                 VALUES (?1, 42, 77, 'on-failure', 0)",
                [id],
            )
            .unwrap();
        }
        // Reopen: migrator steps 5 → 6; the legacy record survives and its
        // (absent) detach flag reads as `false` — the pre-detach shape.
        let store = SqliteStore::open(&db).unwrap();
        let record = store
            .get_spawn_record(&name("legacy"))
            .unwrap()
            .expect("the legacy spawn record survives the v6 migration");
        assert!(
            !record.detach,
            "a pre-v6 record is NOT detached (DEFAULT 0)"
        );
        assert_eq!(record.fingerprint, ProcessFingerprint::new(42, 77));
        // And a post-migration record carries the flag both ways.
        let mut rec = record.clone();
        rec.detach = true;
        store.upsert_spawn_record(&rec).unwrap();
        assert!(
            store
                .get_spawn_record(&name("legacy"))
                .unwrap()
                .unwrap()
                .detach,
            "a post-v6 record round-trips the detached flag"
        );
    }

    // ---- Story 14-6 (D8): the cached-token ledger columns (schema v7) ----

    #[test]
    fn migration_v6_db_upgrades_to_v7_preserving_rows_and_reading_null_cached_honestly() {
        // The v6 → v7 additive step: a DB written at schema v6 (usage_events
        // WITHOUT the cached columns) upgrades on open; every pre-existing row
        // survives, and its cached subset reads as the UNKNOWN absence (NULL →
        // None on the event read AND on the totals rollup) — never a fabricated
        // zero (AI-18). Mirrors the v4→v5 / v5→v6 tests.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.execute_batch(SCHEMA_V3).unwrap();
            conn.execute_batch(SCHEMA_V4).unwrap();
            conn.execute_batch(SCHEMA_V5).unwrap();
            conn.execute_batch(SCHEMA_V6).unwrap();
            conn.execute_batch("PRAGMA user_version = 6").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'mock', 'registered', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM agent_instances WHERE name = 'legacy'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            conn.execute(
                "INSERT INTO usage_events \
                 (instance_id, run_id, input_tokens, output_tokens, metering_source, occurred_at, sequence, input_micros_per_1m, output_micros_per_1m) \
                 VALUES (?1, 'run-old', 100, 50, 'self-reported', '2026-07-06T00:00:00Z', 0, 3000000, 15000000)",
                [id],
            )
            .unwrap();
        }
        // Reopen: the migrator steps 6 → 7 → 8 → 9, ADDING the NULLABLE columns; the
        // legacy row's cached columns default to NULL.
        let store = SqliteStore::open(&db).unwrap();
        // PINNED LITERAL (AI-66 #5 discipline): the migrated version is 9 (the
        // v9 step, story 15-2, is the current last step).
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        // The row survived, tokens intact.
        assert_eq!(store.count_usage_events(&name("legacy")).unwrap(), 1);
        // THE HONEST READ: the pre-v7 row's cached subset is UNKNOWN — None on
        // both the event read and the totals rollup, never a fabricated zero.
        let totals = store.usage_totals(&name("legacy")).unwrap();
        assert_eq!(totals.input_tokens, 100);
        assert_eq!(totals.output_tokens, 50);
        assert_eq!(
            totals.cached_tokens, None,
            "a pre-v7 row's cached subset is UNKNOWN (NULL), never zero"
        );
        let events = store.usage_events(&name("legacy")).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].cached_tokens, None);
        // The legacy row keeps pricing at its persisted rate (the NULL cached
        // subset prices the whole input at the input rate — the conservative
        // default): 100 tokens x $3/1M = 300 micros + 50 tokens x $15/1M =
        // 750 micros = 1050 micros, exactly the pre-14-6 derivation.
        assert_eq!(
            store.cost_totals(&name("legacy")).unwrap(),
            Micros(1050),
            "a pre-v7 row's cost is unchanged by the v7 columns"
        );
    }

    #[test]
    fn migration_v7_db_upgrades_to_v8_and_pre_v8_records_read_null_session_honestly() {
        // Story 14-2 (D4): the v7 → v8 additive step — ONE NULLABLE
        // `agent_runtime` column (the v6 single-column-ALTER pattern on the
        // same table). A DB written at schema v7 upgrades on open; the legacy
        // spawn record survives and its session id reads as the honest
        // absence (NULL → None: never established, never a fabricated id),
        // and a post-migration record round-trips the id. Mirrors the v6→v7
        // test.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let conn = Connection::open(&db).unwrap();
            SqliteStore::configure(&conn).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.execute_batch(SCHEMA_V3).unwrap();
            conn.execute_batch(SCHEMA_V4).unwrap();
            conn.execute_batch(SCHEMA_V5).unwrap();
            conn.execute_batch(SCHEMA_V6).unwrap();
            conn.execute_batch(SCHEMA_V7).unwrap();
            conn.execute_batch("PRAGMA user_version = 7").unwrap();
            conn.execute(
                "INSERT INTO agent_instances \
                 (name, kind, state, agent_home, created_at, updated_at) \
                 VALUES ('legacy', 'acp', 'running', '/x', '2026-07-03T00:00:00Z', '2026-07-03T00:00:00Z')",
                [],
            )
            .unwrap();
            let id: i64 = conn
                .query_row(
                    "SELECT id FROM agent_instances WHERE name = 'legacy'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            conn.execute(
                "INSERT INTO agent_runtime \
                 (instance_id, pid, start_time, restart_policy, restart_count, detached) \
                 VALUES (?1, 42, 77, 'on-failure', 0, 0)",
                [id],
            )
            .unwrap();
        }
        // Reopen: the migrator steps 7 → 8, ADDING the nullable column; the
        // legacy record survives with an honestly-unknown session state.
        let store = SqliteStore::open(&db).unwrap();
        // PINNED LITERAL (AI-66 #5 discipline): the migrated version is 9.
        let version: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let record = store
            .get_spawn_record(&name("legacy"))
            .unwrap()
            .expect("the legacy spawn record survives the v8 migration");
        assert_eq!(record.fingerprint, ProcessFingerprint::new(42, 77));
        assert!(
            record.acp_session_id.is_none(),
            "a pre-v8 record has NO session id on record (NULL), never a fabricated one"
        );
        // And a post-migration record carries the id both ways (get + list).
        let mut rec = record.clone();
        rec.acp_session_id = Some("fake-session-1".to_string());
        store.upsert_spawn_record(&rec).unwrap();
        assert_eq!(
            store
                .get_spawn_record(&name("legacy"))
                .unwrap()
                .unwrap()
                .acp_session_id
                .as_deref(),
            Some("fake-session-1")
        );
        assert_eq!(
            store.list_spawn_records().unwrap()[0]
                .acp_session_id
                .as_deref(),
            Some("fake-session-1")
        );
    }

    #[test]
    fn cached_tokens_round_trip_and_the_dedup_key_stays_unchanged() {
        // 14-6: a cached-bearing event persists its subset (the INPUT-INCLUSIVE
        // invariant: cached <= input) and reads back faithfully; the replay dedup
        // key is UNCHANGED — a re-delivered event with a DIFFERENT cached count
        // is still a recognized DuplicateReplay (the UNIQUE key does NOT gain
        // the column).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let mut event = usage_event("demo", "run-1", 0, 1_000, 200);
        event.cached_tokens = Some(800);
        let rate = Rate::new(3_000_000, 15_000_000).with_cached(300_000);
        assert_eq!(
            store.record_usage_event(&event, Some(rate)).unwrap(),
            RecordOutcome::Inserted
        );
        // The totals rollup carries the KNOWN cached subset.
        let totals = store.usage_totals(&name("demo")).unwrap();
        assert_eq!(totals.input_tokens, 1_000);
        assert_eq!(totals.output_tokens, 200);
        assert_eq!(totals.cached_tokens, Some(800));
        // THE DEDUP-KEY PIN: the same (run, sequence) with a different cached
        // count is still a replay no-op — the column is not part of the key.
        let mut replay = usage_event("demo", "run-1", 0, 1_000, 200);
        replay.cached_tokens = Some(0);
        assert_eq!(
            store.record_usage_event(&replay, Some(rate)).unwrap(),
            RecordOutcome::DuplicateReplay,
            "the dedup UNIQUE key does NOT include cached_tokens"
        );
        assert_eq!(store.count_usage_events(&name("demo")).unwrap(), 1);
    }

    #[test]
    fn cached_subset_prices_at_its_persisted_cached_rate_per_row() {
        // No-retro-repricing, extended (14-6): the derived cost prices the
        // non-cached remainder at the row's INPUT rate and the cached subset at
        // the row's OWN stored CACHED rate. 1_000_000 input (800_000 cached) at
        // $3/$0.30 per 1M + 0 output = 200_000x3 + 800_000x0.3 = $0.84.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let mut event = usage_event("demo", "run-1", 0, 1_000_000, 0);
        event.cached_tokens = Some(800_000);
        let rate = Rate::new(3_000_000, 15_000_000).with_cached(300_000);
        store.record_usage_event(&event, Some(rate)).unwrap();
        assert_eq!(
            store.cost_totals(&name("demo")).unwrap(),
            Micros(840_000),
            "(input - cached) at the input rate + cached at the cached rate"
        );
        assert_eq!(
            store
                .run_cost_totals(&name("demo"), &RunId::from_wire("run-1"))
                .unwrap(),
            Micros(840_000)
        );
    }

    #[test]
    fn an_unset_cached_rate_prices_cached_at_the_input_rate_conservatively() {
        // THE CONSERVATIVE DEFAULT (AD-8) at the ledger read: a row with a KNOWN
        // cached subset but NO cached rate in force (unset at commit → NULL)
        // prices its WHOLE input at the input rate — identical to the pre-14-6
        // derivation, so the cost can only overstate, never understate.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let mut event = usage_event("demo", "run-1", 0, 1_000_000, 0);
        event.cached_tokens = Some(800_000);
        let rate = Rate::new(3_000_000, 15_000_000);
        store.record_usage_event(&event, Some(rate)).unwrap();
        assert_eq!(
            store.cost_totals(&name("demo")).unwrap(),
            Micros(3_000_000),
            "cached at the input rate = the plain whole-input cost"
        );
    }

    #[test]
    fn memory_backing_round_trips_and_clears_idempotently() {
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        assert!(store.get_memory_backing(&name("demo")).unwrap().is_none());

        let attached = backing(
            "demo",
            MemoryBackingKind::Filesystem,
            "2026-07-30T00:00:00Z",
        );
        store.upsert_memory_backing(&attached).unwrap();
        assert_eq!(
            store.get_memory_backing(&name("demo")).unwrap(),
            Some(attached)
        );

        store.clear_memory_backing(&name("demo")).unwrap();
        assert!(store.get_memory_backing(&name("demo")).unwrap().is_none());
        // Clearing an absent attachment is idempotent success.
        store.clear_memory_backing(&name("demo")).unwrap();
    }

    #[test]
    fn upsert_memory_backing_replaces_the_row_on_same_kind_re_attach() {
        // UNIQUE(instance_id): a SAME-KIND re-attach REPLACES the timestamp
        // (exactly one row; the registry passes the ORIGINAL timestamp so
        // idempotence holds end to end — Registry::attach_memory).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_memory_backing(&backing(
                "demo",
                MemoryBackingKind::Filesystem,
                "2026-07-30T00:00:00Z",
            ))
            .unwrap();
        store
            .upsert_memory_backing(&backing(
                "demo",
                MemoryBackingKind::Filesystem,
                "2026-08-01T00:00:00Z",
            ))
            .unwrap();
        let got = store.get_memory_backing(&name("demo")).unwrap().unwrap();
        assert_eq!(got.kind, MemoryBackingKind::Filesystem);
        assert_eq!(got.attached_at, "2026-08-01T00:00:00Z");
    }

    #[test]
    fn upsert_memory_backing_rejects_a_kind_change_and_keeps_the_row() {
        // Port-level A-6 (2026-09-22 hardening, below the registry): a
        // kind-CHANGE on an existing row is a typed error — a caller
        // bypassing the registry cannot silently replace the attachment's
        // kind — and the row survives the refusal untouched (kind AND
        // timestamp).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_memory_backing(&backing(
                "demo",
                MemoryBackingKind::Filesystem,
                "2026-07-30T00:00:00Z",
            ))
            .unwrap();
        let err = store
            .upsert_memory_backing(&backing(
                "demo",
                MemoryBackingKind::Native,
                "2026-08-01T00:00:00Z",
            ))
            .unwrap_err();
        // The row survives the refusal untouched (kind AND timestamp) —
        // checked before the destructure shadows the `name` helper.
        let got = store.get_memory_backing(&name("demo")).unwrap().unwrap();
        assert_eq!(got.kind, MemoryBackingKind::Filesystem);
        assert_eq!(got.attached_at, "2026-07-30T00:00:00Z");
        let StoreError::MemoryBackingKindConflict {
            name,
            attached,
            requested,
        } = err
        else {
            panic!("expected MemoryBackingKindConflict, got {err:?}");
        };
        assert_eq!(name, "demo");
        assert_eq!(attached, MemoryBackingKind::Filesystem.as_str());
        assert_eq!(requested, MemoryBackingKind::Native.as_str());
    }

    #[test]
    fn upsert_memory_backing_for_missing_instance_is_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store
            .upsert_memory_backing(&backing("ghost", MemoryBackingKind::Filesystem, "t"))
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn corrupt_memory_kind_row_is_reported() {
        // A stored kind the domain cannot decode is flagged CorruptRow on read.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let id = store.instance_id(&name("demo")).unwrap().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO agent_memory_backing (instance_id, kind, attached_at) \
                 VALUES (?1, 'teleporting', '2026-07-30T00:00:00Z')",
                [id],
            )
            .unwrap();
        let err = store.get_memory_backing(&name("demo")).unwrap_err();
        assert!(
            matches!(&err, StoreError::CorruptRow { name, detail }
                if name == "demo" && detail.contains("teleporting")),
            "got {err:?}"
        );
    }

    #[test]
    fn memory_backing_cascades_on_instance_delete() {
        // Removing the instance drops its attachment row (FK ON DELETE CASCADE +
        // foreign_keys=ON from configure — asserted here, never assumed).
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        store
            .upsert_memory_backing(&backing(
                "demo",
                MemoryBackingKind::Filesystem,
                "2026-07-30T00:00:00Z",
            ))
            .unwrap();
        store.delete_instance(&name("demo")).unwrap();
        let remaining: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM agent_memory_backing", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(remaining, 0, "attachment row must cascade-delete");
    }

    // ---- Story 15-6: the transactional memory/lifecycle seams ----

    /// Seed an instance in an arbitrary persisted state (the txn guard's
    /// input) and return the store.
    fn seeded_in_state(n: &str, state: LifecycleState) -> SqliteStore {
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample(n, "mock", "/x/agents/x"))
            .unwrap();
        if state != LifecycleState::Registered {
            store.set_state(&name(n), state).unwrap();
        }
        store
    }

    /// The lifecycle row's (state, updated_at) — the byte-unchanged contract
    /// every rolled-back txn must preserve.
    fn lifecycle_row(store: &SqliteStore, n: &str) -> (String, String) {
        store
            .conn
            .query_row(
                "SELECT state, updated_at FROM agent_instances WHERE name = ?1",
                [n],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap()
    }

    fn backing_row_count(store: &SqliteStore, n: &str) -> i64 {
        store
            .conn
            .query_row(
                "SELECT COUNT(*) FROM agent_memory_backing WHERE instance_id = \
                 (SELECT id FROM agent_instances WHERE name = ?1)",
                [n],
                |r| r.get(0),
            )
            .unwrap()
    }

    const TERMINAL: &[LifecycleState] = &[
        LifecycleState::Registered,
        LifecycleState::Stopped,
        LifecycleState::Failed,
    ];

    #[test]
    fn attach_txn_attaches_idempotent_and_conflicts_atomically() {
        let store = seeded_in_state("demo", LifecycleState::Registered);

        // Fresh attach: commits (the guard passed, the row landed).
        assert_eq!(
            store
                .attach_memory_backing_txn(&name("demo"), MemoryBackingKind::Filesystem, TERMINAL)
                .unwrap(),
            MemoryBackingTxn::Attached
        );
        assert_eq!(
            store.get_memory_backing(&name("demo")).unwrap(),
            Some(backing("demo", MemoryBackingKind::Filesystem, "x")).map(|b| MemoryBacking {
                attached_at: store
                    .get_memory_backing(&name("demo"))
                    .unwrap()
                    .unwrap()
                    .attached_at,
                ..b
            })
        );

        // Same kind again: IDEMPOTENT — no rewrite (the original attached_at
        // stands, A-6).
        let before = store.get_memory_backing(&name("demo")).unwrap().unwrap();
        assert_eq!(
            store
                .attach_memory_backing_txn(&name("demo"), MemoryBackingKind::Filesystem, TERMINAL)
                .unwrap(),
            MemoryBackingTxn::Idempotent
        );
        assert_eq!(
            store.get_memory_backing(&name("demo")).unwrap().unwrap(),
            before
        );

        // Different kind: the typed conflict, row byte-unchanged.
        let err = store
            .attach_memory_backing_txn(&name("demo"), MemoryBackingKind::Native, TERMINAL)
            .unwrap_err();
        match err {
            StoreError::MemoryBackingKindConflict {
                ref attached,
                ref requested,
                ..
            } => {
                assert_eq!(attached, "filesystem");
                assert_eq!(requested, "native");
            }
            other => panic!("expected MemoryBackingKindConflict, got {other:?}"),
        }
        assert_eq!(
            store.get_memory_backing(&name("demo")).unwrap().unwrap(),
            before
        );
    }

    #[test]
    fn attach_txn_guard_refuses_a_non_terminal_state_and_rolls_back() {
        // THE 15-6 window: another process transitioned the instance between
        // the registry's pre-check and the txn. The in-txn guard refuses with
        // the typed hot-swap error and the row stays absent; the lifecycle
        // row is byte-unchanged (nothing the txn touched committed).
        for state in [
            LifecycleState::Running,
            LifecycleState::Starting,
            LifecycleState::Stopping,
            LifecycleState::Paused,
        ] {
            let store = seeded_in_state("live", state);
            let before = lifecycle_row(&store, "live");
            let err = store
                .attach_memory_backing_txn(&name("live"), MemoryBackingKind::Filesystem, TERMINAL)
                .unwrap_err();
            match &err {
                StoreError::MemoryBackingHotSwap {
                    name,
                    state: reported,
                } => {
                    assert_eq!(name, "live");
                    assert_eq!(reported, state.as_str());
                }
                other => panic!("expected MemoryBackingHotSwap for {state:?}, got {other:?}"),
            }
            assert_eq!(backing_row_count(&store, "live"), 0, "{state:?}: no row");
            assert_eq!(
                lifecycle_row(&store, "live"),
                before,
                "{state:?}: unchanged"
            );
        }
    }

    #[test]
    fn attach_txn_refuses_an_absent_instance_with_not_found() {
        let store = SqliteStore::open_in_memory().unwrap();
        let err = store
            .attach_memory_backing_txn(&name("ghost"), MemoryBackingKind::Native, TERMINAL)
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound { ref name } if name == "ghost"));
    }

    #[test]
    fn detach_txn_guard_clears_and_stays_idempotent() {
        // Guard refusal on a non-terminal state: typed, row unchanged.
        let store = seeded_in_state("live", LifecycleState::Running);
        store
            .upsert_memory_backing(&backing(
                "live",
                MemoryBackingKind::Filesystem,
                "2026-10-16T00:00:00Z",
            ))
            .unwrap();
        let err = store
            .detach_memory_backing_txn(&name("live"), TERMINAL)
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::MemoryBackingHotSwap { name, state }
                if name == "live" && state == "running"),
            "detach must refuse running inside the txn, got {err:?}"
        );
        assert!(store.get_memory_backing(&name("live")).unwrap().is_some());

        // Terminal: clears. Idempotent: clearing again is success.
        store
            .set_state(&name("live"), LifecycleState::Stopped)
            .unwrap();
        store
            .detach_memory_backing_txn(&name("live"), TERMINAL)
            .unwrap();
        assert!(store.get_memory_backing(&name("live")).unwrap().is_none());
        store
            .detach_memory_backing_txn(&name("live"), TERMINAL)
            .unwrap();
    }

    #[test]
    fn transition_snapshot_commits_state_and_returns_the_authoritative_backing() {
        let store = seeded_in_state("demo", LifecycleState::Registered);

        // No backing: commits starting, snapshot None.
        let snapshot = store
            .set_state_snapshotting_memory_backing(
                &name("demo"),
                LifecycleState::Registered,
                LifecycleState::Starting,
                None,
            )
            .unwrap();
        assert_eq!(snapshot, None);
        assert_eq!(lifecycle_row(&store, "demo").0, "starting");

        // With a backing row: the snapshot returns it (the authoritative read
        // inside the same txn that persisted the transition).
        let store = seeded_in_state("svc", LifecycleState::Stopped);
        store
            .upsert_memory_backing(&backing(
                "svc",
                MemoryBackingKind::Native,
                "2026-10-16T00:00:00Z",
            ))
            .unwrap();
        let snapshot = store
            .set_state_snapshotting_memory_backing(
                &name("svc"),
                LifecycleState::Stopped,
                LifecycleState::Starting,
                Some(backing(
                    "svc",
                    MemoryBackingKind::Native,
                    "2026-10-16T00:00:00Z",
                )),
            )
            .unwrap();
        assert_eq!(
            snapshot,
            Some(backing(
                "svc",
                MemoryBackingKind::Native,
                "2026-10-16T00:00:00Z"
            ))
        );
        assert_eq!(lifecycle_row(&store, "svc").0, "starting");
    }

    #[test]
    fn transition_snapshot_mismatch_rolls_the_transition_back_byte_identically() {
        // THE start-window pin at the store seam: the pre-check read None,
        // but by txn time another process's attach row is visible. The
        // CONDITIONAL transition refuses typed (naming BOTH sides) and rolls
        // back — no `starting` row, lifecycle row byte-unchanged.
        let store = seeded_in_state("svc", LifecycleState::Registered);
        let before = lifecycle_row(&store, "svc");
        // The racing attach lands (any channel — here the sanctioned upsert)
        // BEFORE the transition txn runs.
        store
            .upsert_memory_backing(&backing(
                "svc",
                MemoryBackingKind::Filesystem,
                "2026-10-16T12:00:00Z",
            ))
            .unwrap();

        let err = store
            .set_state_snapshotting_memory_backing(
                &name("svc"),
                LifecycleState::Registered,
                LifecycleState::Starting,
                None, // the pre-check's stale view
            )
            .unwrap_err();
        match err {
            StoreError::MemoryBackingChangedUnderStart {
                ref precheck,
                ref snapshot,
                ..
            } => {
                assert_eq!(precheck, "none");
                assert_eq!(
                    snapshot,
                    "kind 'filesystem' attached at 2026-10-16T12:00:00Z"
                );
            }
            other => panic!("expected MemoryBackingChangedUnderStart, got {other:?}"),
        }
        assert_eq!(
            lifecycle_row(&store, "svc"),
            before,
            "the mismatch must roll the transition back — state + updated_at unchanged"
        );

        // And the symmetric detach race: pre-check saw a backing, the txn
        // finds none.
        store.clear_memory_backing(&name("svc")).unwrap();
        let err = store
            .set_state_snapshotting_memory_backing(
                &name("svc"),
                LifecycleState::Registered,
                LifecycleState::Starting,
                Some(backing(
                    "svc",
                    MemoryBackingKind::Filesystem,
                    "2026-10-16T12:00:00Z",
                )),
            )
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::MemoryBackingChangedUnderStart { precheck, snapshot, .. }
                if precheck.starts_with("kind 'filesystem'") && snapshot == "none"),
            "the detach race must refuse naming both sides, got {err:?}"
        );
        assert_eq!(lifecycle_row(&store, "svc"), before);
    }

    #[test]
    fn transition_snapshot_state_conflict_rolls_back() {
        // Another process transitioned the instance first: the conditional
        // transition refuses with the typed StateConflict, nothing persisted.
        let store = seeded_in_state("demo", LifecycleState::Registered);
        store
            .set_state(&name("demo"), LifecycleState::Running)
            .unwrap();
        let before = lifecycle_row(&store, "demo");
        let err = store
            .set_state_snapshotting_memory_backing(
                &name("demo"),
                LifecycleState::Registered,
                LifecycleState::Starting,
                None,
            )
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::StateConflict { expected, found, .. }
                if expected == "registered" && found == "running"),
            "expected StateConflict, got {err:?}"
        );
        assert_eq!(lifecycle_row(&store, "demo"), before);
    }

    #[test]
    fn set_state_if_prior_commits_when_the_state_still_matches() {
        // Story 18-2 review round 1 (P3), the commit arm: the guarded write
        // commits the liveness expiry exactly when the row still reads the
        // expected prior state, persisting the SAME shape as the
        // unconditional `set_state` (state + updated_at bump).
        let store = seeded_in_state("demo", LifecycleState::Running);
        store
            .set_state_if_prior(
                &name("demo"),
                LifecycleState::Running,
                LifecycleState::Failed,
            )
            .expect("the matching prior commits");
        assert_eq!(lifecycle_row(&store, "demo").0, "failed");
    }

    #[test]
    fn set_state_if_prior_refuses_the_moved_state_and_persists_nothing() {
        // Story 18-2 review round 1 (P3), the race arm: another command
        // moved the state between the reaper's lookup and the expiry commit
        // — the guarded write refuses TYPED (naming both sides) and the row
        // is byte-unchanged (nothing about the refusal leaks a write).
        let store = seeded_in_state("demo", LifecycleState::Running);
        store
            .set_state(&name("demo"), LifecycleState::Paused)
            .unwrap();
        let before = lifecycle_row(&store, "demo");
        let err = store
            .set_state_if_prior(
                &name("demo"),
                LifecycleState::Running,
                LifecycleState::Failed,
            )
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::StateConflict { expected, found, .. }
                if expected == "running" && found == "paused"),
            "expected StateConflict, got {err:?}"
        );
        assert_eq!(
            lifecycle_row(&store, "demo"),
            before,
            "the refusal must persist nothing — state + updated_at unchanged"
        );
    }

    #[test]
    fn set_state_if_prior_on_a_missing_instance_is_not_found() {
        // The guarded write is a write: a row that vanished (concurrent
        // remove) is the typed NotFound, same as the unconditional write.
        let tmp = TempDir::new().unwrap();
        let store = SqliteStore::open(&tmp.path().join("state.db")).unwrap();
        let err = store
            .set_state_if_prior(
                &name("ghost"),
                LifecycleState::Running,
                LifecycleState::Failed,
            )
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::NotFound { name } if name == "ghost"),
            "expected NotFound, got {err:?}"
        );
    }

    #[test]
    fn the_busy_timeout_pragma_is_set_on_every_open() {
        // Story 15-6: the AD-17 bounded-wait bound is a CONNECTION property —
        // pinned at the persisted value (5000ms, the stop-ladder precedent).
        let tmp = TempDir::new().unwrap();
        let store = SqliteStore::open(&tmp.path().join("state.db")).unwrap();
        let timeout: i64 = store
            .conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(timeout, BUSY_TIMEOUT_MS as i64);
    }

    #[test]
    fn a_held_write_txn_surfaces_the_typed_busy_error_after_the_bounded_wait() {
        // The concurrent-writers row of the 15-6 I/O matrix: a second writer
        // waits the FULL busy_timeout and then gets the TYPED Busy error —
        // never a raw SQLITE_BUSY string (AI-18). Costs one bounded wait
        // (~5s) by design: that IS the contract.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        let store = SqliteStore::open(&db).unwrap();
        store
            .create_instance(&sample("busy", "mock", "/x/agents/busy"))
            .unwrap();
        // A second raw connection (the "other process") holds the write txn.
        let holder = Connection::open(&db).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();

        let started = std::time::Instant::now();
        let err = store
            .attach_memory_backing_txn(&name("busy"), MemoryBackingKind::Native, TERMINAL)
            .unwrap_err();
        let waited = started.elapsed();

        match err {
            StoreError::Busy { waited_ms } => assert_eq!(waited_ms, BUSY_TIMEOUT_MS),
            other => panic!("expected the typed Busy error, got {other:?}"),
        }
        assert!(
            waited >= std::time::Duration::from_millis(BUSY_TIMEOUT_MS),
            "the bounded wait must actually elapse before the typed error: {waited:?}"
        );
        assert!(
            !err.to_string().contains("SQLITE_BUSY"),
            "the operator surface never shows a raw SQLITE_BUSY: {err}"
        );
        drop(holder);
    }

    /// Review round 1 (the bricking bug): a COMMIT failure must ROLL BACK
    /// before the error returns — the engine's store is ONE long-lived
    /// connection, and a transaction left open by a failed commit would
    /// brick every later store call ("cannot start a transaction within a
    /// transaction").
    ///
    /// Fault injection (portable, no mock store): a `DEFERRABLE INITIALLY
    /// DEFERRED` foreign key violated only by rows the txn body itself
    /// writes. The violating INSERT succeeds at statement time (the check is
    /// deferred) and SQLite surfaces `SQLITE_CONSTRAINT_FOREIGNKEY` at COMMIT
    /// — after which the transaction is STILL OPEN, exactly the poisoned
    /// shape. A trigger routes each seam's own write into the violation, so
    /// all three wrappers exercise the same commit-failure path.
    #[test]
    fn a_commit_failure_rolls_back_and_leaves_the_connection_usable() {
        // Poison kit: any insert into `poison_child` violates the deferred FK
        // (no parent 424242 exists) and only fails at COMMIT.
        const POISON: &str = "CREATE TABLE poison_parent (id INTEGER PRIMARY KEY); \
             CREATE TABLE poison_child (parent INTEGER NOT NULL \
             REFERENCES poison_parent(id) DEFERRABLE INITIALLY DEFERRED);";

        // --- The attach seam: the row INSERT trips the trigger -> poison. ---
        let store = seeded_in_state("demo", LifecycleState::Registered);
        store
            .conn
            .execute_batch(&format!(
                "{POISON} CREATE TRIGGER poison_attach AFTER INSERT ON agent_memory_backing \
                 BEGIN INSERT INTO poison_child (parent) VALUES (424242); END;"
            ))
            .unwrap();
        let err = store
            .attach_memory_backing_txn(&name("demo"), MemoryBackingKind::Filesystem, TERMINAL)
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::Backend(detail) if detail.contains("FOREIGN KEY")),
            "the injected deferred-FK violation must surface, got {err:?}"
        );
        // The connection is USABLE: a later read and a later WRITE TXN both
        // work (this is the assertion the bricking bug failed — an open
        // transaction would fail both with \"cannot start a transaction
        // within a transaction\").
        assert_eq!(
            store.get_memory_backing(&name("demo")).unwrap(),
            None,
            "the failed commit left no row"
        );
        store
            .conn
            .execute_batch("DROP TRIGGER poison_attach")
            .unwrap();
        assert_eq!(
            store
                .attach_memory_backing_txn(&name("demo"), MemoryBackingKind::Filesystem, TERMINAL)
                .unwrap(),
            MemoryBackingTxn::Attached,
            "the connection must still take (and commit) a later write txn"
        );

        // --- The detach seam: the row DELETE trips the poison trigger. ---
        let store = seeded_in_state("demo", LifecycleState::Registered);
        store
            .attach_memory_backing_txn(&name("demo"), MemoryBackingKind::Native, TERMINAL)
            .unwrap();
        store
            .conn
            .execute_batch(&format!(
                "{POISON} CREATE TRIGGER poison_detach AFTER DELETE ON agent_memory_backing \
                 BEGIN INSERT INTO poison_child (parent) VALUES (424242); END;"
            ))
            .unwrap();
        let err = store
            .detach_memory_backing_txn(&name("demo"), TERMINAL)
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::Backend(detail) if detail.contains("FOREIGN KEY")),
            "got {err:?}"
        );
        store
            .conn
            .execute_batch("DROP TRIGGER poison_detach")
            .unwrap();
        store
            .detach_memory_backing_txn(&name("demo"), TERMINAL)
            .expect("the connection must still take (and commit) a later write txn");

        // --- The transition seam: the state UPDATE trips the poison
        // trigger; the row must keep its prior state. ---
        let store = seeded_in_state("demo", LifecycleState::Registered);
        let before = lifecycle_row(&store, "demo");
        store
            .conn
            .execute_batch(&format!(
                "{POISON} CREATE TRIGGER poison_transition AFTER UPDATE ON agent_instances \
                 BEGIN INSERT INTO poison_child (parent) VALUES (424242); END;"
            ))
            .unwrap();
        let err = store
            .set_state_snapshotting_memory_backing(
                &name("demo"),
                LifecycleState::Registered,
                LifecycleState::Starting,
                None,
            )
            .unwrap_err();
        assert!(
            matches!(&err, StoreError::Backend(detail) if detail.contains("FOREIGN KEY")),
            "got {err:?}"
        );
        assert_eq!(
            lifecycle_row(&store, "demo"),
            before,
            "the failed commit rolled back — state + updated_at unchanged"
        );
        store
            .conn
            .execute_batch("DROP TRIGGER poison_transition")
            .unwrap();
        store
            .set_state_snapshotting_memory_backing(
                &name("demo"),
                LifecycleState::Registered,
                LifecycleState::Starting,
                None,
            )
            .expect("the connection must still take (and commit) a later write txn");
    }

    // ---- Story 21-1: the rollups and the launch generation ----

    #[test]
    fn rollups_equal_the_row_scan() {
        // The totals reads now serve from the rollups folded at commit; they
        // must equal the pre-21-1 per-row scans exactly — clamping, per-row
        // pricing (cached subset at its own rate), saturation and the
        // unknown-cached poison included.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let rate = Rate::new(3_000_000, 15_000_000).with_cached(300_000);
        let mut events = [
            usage_event("demo", "run-1", 0, 1_234_567, 89_012),
            usage_event("demo", "run-1", 1, u64::MAX, 7),
            usage_event("demo", "run-2", 0, 999, 1),
        ];
        events[0].cached_tokens = Some(1_000_000);
        events[2].cached_tokens = None;
        for (index, event) in events.iter().enumerate() {
            let rate = (index != 2).then_some(rate);
            assert_eq!(
                store.record_usage_event(event, rate).unwrap(),
                RecordOutcome::Inserted
            );
        }
        let id = store.instance_id(&name("demo")).unwrap().unwrap();
        let scan_tokens = |sql: &str, params: &[&dyn rusqlite::ToSql]| {
            let mut stmt = store.conn.prepare(sql).unwrap();
            sum_tokens_saturating(&mut stmt, params).unwrap()
        };
        let scan_cost = |sql: &str, params: &[&dyn rusqlite::ToSql]| {
            let mut stmt = store.conn.prepare(sql).unwrap();
            sum_cost_saturating(&mut stmt, params).unwrap()
        };
        let tokens = "SELECT input_tokens, output_tokens, cached_tokens FROM usage_events WHERE instance_id = ?1";
        let cost =
            "SELECT input_tokens, output_tokens, input_micros_per_1m, output_micros_per_1m, \
                    cached_tokens, cached_micros_per_1m FROM usage_events WHERE instance_id = ?1";
        assert_eq!(
            store.usage_totals(&name("demo")).unwrap(),
            scan_tokens(tokens, &[&id])
        );
        assert_eq!(
            store.cost_totals(&name("demo")).unwrap(),
            scan_cost(cost, &[&id])
        );
        for run in ["run-1", "run-2"] {
            let run_tokens = format!("{tokens} AND run_id = ?2");
            let run_cost = format!("{cost} AND run_id = ?2");
            assert_eq!(
                store
                    .run_usage_totals(&name("demo"), &RunId::from_wire(run))
                    .unwrap(),
                scan_tokens(&run_tokens, &[&id, &run])
            );
            assert_eq!(
                store
                    .run_cost_totals(&name("demo"), &RunId::from_wire(run))
                    .unwrap(),
                scan_cost(&run_cost, &[&id, &run])
            );
        }
        assert_eq!(
            store.usage_totals(&name("demo")).unwrap().cached_tokens,
            None,
            "one unknown-cached row poisons the cumulative cached total"
        );
        // A replay touches neither the ledger nor the rollups.
        let before = store.usage_totals(&name("demo")).unwrap();
        assert_eq!(
            store.record_usage_event(&events[0], Some(rate)).unwrap(),
            RecordOutcome::DuplicateReplay
        );
        assert_eq!(store.usage_totals(&name("demo")).unwrap(), before);
    }

    #[test]
    fn a_new_launch_generation_never_collides_with_the_previous_attach() {
        // The adoption sequence-reset undercount: an engine-minted sequence
        // restarts at 0 under the RESUMED run id. Under a bumped generation
        // the same (run, sequence) inserts; under the same generation it is a
        // replay.
        let store = SqliteStore::open_in_memory().unwrap();
        store
            .create_instance(&sample("demo", "mock", "/x/agents/demo"))
            .unwrap();
        let event = usage_event("demo", "run-1", 0, 10, 5);
        assert_eq!(store.launch_generation(&name("demo")).unwrap(), 0);
        assert_eq!(
            store.insert_usage(&event, None, 0).unwrap(),
            RecordOutcome::Inserted
        );
        assert_eq!(
            store.insert_usage(&event, None, 0).unwrap(),
            RecordOutcome::DuplicateReplay
        );
        assert_eq!(store.bump_launch_generation(&name("demo")).unwrap(), 1);
        assert_eq!(
            store.insert_usage(&event, None, 1).unwrap(),
            RecordOutcome::Inserted,
            "the next attach's sequence 0 is a new event"
        );
        assert_eq!(
            store.usage_totals(&name("demo")).unwrap().total_tokens(),
            30
        );
        assert!(matches!(
            store.bump_launch_generation(&name("ghost")),
            Err(StoreError::NotFound { .. })
        ));
    }

    #[test]
    fn rows_another_writer_inserted_are_folded_by_the_next_commit_and_open() {
        // An older engine still running against an upgraded database inserts
        // usage rows without touching the rollups; the next fold (any insert,
        // or the next writer open) takes every row above the watermark.
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        {
            let store = SqliteStore::open(&db).unwrap();
            store
                .create_instance(&sample("demo", "mock", "/x/agents/demo"))
                .unwrap();
            store
                .record_usage_event(&usage_event("demo", "run-1", 0, 10, 5), None)
                .unwrap();
            let id = store.instance_id(&name("demo")).unwrap().unwrap();
            // The old engine's insert: the v11 column list, no rollup fold.
            store
                .conn
                .execute(
                    "INSERT INTO usage_events (instance_id, run_id, input_tokens, output_tokens, \
                     metering_source, occurred_at, sequence) \
                     VALUES (?1, 'run-1', 100, 50, 'self-reported', '2026-10-31T00:00:00Z', 1)",
                    [id],
                )
                .unwrap();
            assert_eq!(
                store.usage_totals(&name("demo")).unwrap().total_tokens(),
                15
            );
            store
                .record_usage_event(&usage_event("demo", "run-1", 2, 1, 1), None)
                .unwrap();
            assert_eq!(
                store.usage_totals(&name("demo")).unwrap().total_tokens(),
                167,
                "the next commit folds the unfolded row too"
            );
            store
                .conn
                .execute(
                    "INSERT INTO usage_events (instance_id, run_id, input_tokens, output_tokens, \
                     metering_source, occurred_at, sequence) \
                     VALUES (?1, 'run-1', 1000, 0, 'self-reported', '2026-10-31T00:00:00Z', 3)",
                    [id],
                )
                .unwrap();
        }
        let reopened = SqliteStore::open(&db).unwrap();
        assert_eq!(
            reopened.usage_totals(&name("demo")).unwrap().total_tokens(),
            1167,
            "the writer open folds it"
        );
        assert_eq!(
            reopened
                .run_usage_totals(&name("demo"), &RunId::from_wire("run-1"))
                .unwrap()
                .total_tokens(),
            1167
        );
    }

    #[test]
    fn a_v12_step_another_process_finished_first_is_skipped_under_the_lock() {
        let tmp = TempDir::new().unwrap();
        let db = tmp.path().join("state.db");
        drop(SqliteStore::open(&db).unwrap());
        // A second opener read v11 before another process took the lock and
        // migrated: its step runs on an already-migrated database and must
        // step aside instead of re-running the DDL.
        let conn = Connection::open(&db).unwrap();
        let notes = super::super::run_store_sqlite::migrate_v12(
            &conn,
            &super::super::run_store_sqlite::NoLegacy,
        )
        .expect("an already-migrated database is not migrated twice");
        assert!(notes.is_empty());
    }

    #[test]
    fn per_instance_reads_and_idempotent_clears_on_an_unregistered_name_are_empty_successes() {
        // A name with no instance row: every read answers the honest empty
        // value and every idempotent clear succeeds (the desired end state
        // already holds) — none of them is an error, and none writes a row.
        let store = SqliteStore::open_in_memory().unwrap();
        let ghost = name("ghost");
        assert!(store.usage_events(&ghost).unwrap().is_empty());
        assert!(store.get_spawn_record(&ghost).unwrap().is_none());
        assert!(store.get_memory_backing(&ghost).unwrap().is_none());
        store.clear_spawn_record(&ghost).unwrap();
        store.clear_memory_backing(&ghost).unwrap();
        // A vanished record adopts nothing: the lease answers "skip".
        assert!(!store
            .try_acquire_adoption_lease(&ghost, None, ProcessFingerprint::new(1, 1))
            .unwrap());
        assert!(store.list_instances().unwrap().is_empty());
        assert!(store.list_spawn_records().unwrap().is_empty());
    }

    #[test]
    fn identity_writes_against_an_unregistered_name_are_not_found_naming_it() {
        // The resume id and the durable Run id must never vanish silently:
        // writing either for a name with no instance row is NotFound naming
        // that name (the caller surfaces it), never a quiet no-op.
        let store = SqliteStore::open_in_memory().unwrap();
        let ghost = name("ghost");
        // The assertion messages stay static: a resume id is never printed.
        let session = store.set_acp_session_id(&ghost, Some("sess-1"));
        assert!(
            matches!(&session, Err(StoreError::NotFound { name }) if name == "ghost"),
            "a resume id written for an unregistered name is NotFound naming it"
        );
        let run = store.set_spawn_run_id(
            &ghost,
            &RunId::from_wire("run-1"),
            &ProcessFingerprint::new(42, 7),
        );
        assert!(
            matches!(&run, Err(StoreError::NotFound { name }) if name == "ghost"),
            "a Run id written for an unregistered name is NotFound naming it"
        );
    }
}
