//! The registry service — `register` / `remove` (spine AD-1, AD-2).
//!
//! This is the engine's public surface for the registration capability
//! (FR-1/FR-2/FR-3). It is re-exported at the crate root and IS part of the
//! Embedding Interface (AD-2): `kt` drives register/remove/list through these
//! methods and the returned domain types only.
//!
//! ## Facade-friendliness (forward contract for story 1.4)
//!
//! The service takes its state-dir base explicitly ([`Registry::open`]) and
//! holds no global or thread-local state, so when the engine goes async (AD-13,
//! story 1.4) these sync methods can sit behind the `blocking()` facade
//! unchanged. Do NOT introduce hidden globals or assume a running runtime.

use std::path::Path;

use hekma_adapter_api::{
    Capability, CapabilityDeclaration, ConfigTarget, EffectiveCapabilities, OsId, SupportLevel,
};

use crate::adapter::{self, AdapterRef, ResolvedAdapter, StartLaunch};
use crate::paths::EnginePaths;
use crate::ports::RunStore;
use crate::ports::{
    CompositeSecretResolver, GuaranteeLevel, MemoryBacking, MemoryBackingKind, MemoryBackingStatus,
    PolicyRecords, SecretError, SecretResolver, SpawnRecord, StateStore, StoreError,
};
use crate::store::{LegacyLogs, LegacyOutbox, LegacySource, SqliteStore, StoreWriter};
use crate::time::now_rfc3339;

use super::budget::BreachAction;
use super::config::{self, ConfigError, ConfigLayer, EffectiveConfig, SourceLayer};
use super::error::{RegisterError, RegistryError};
use super::instance::AgentInstance;
use super::lifecycle::LifecycleState;
use super::name::InstanceName;
use super::restart::RestartPolicy;
use super::secret::SecretString;
use super::usage::RunId;

/// The engine-owned DEFAULTS layer (spine AD-9 layer 1), story 2-1.
///
/// `[ASSUMPTION]` recorded (Decision 1): the engine defaults are an EMBEDDED
/// `const` TOML string parsed once — there is no on-disk file to lose, corrupt,
/// or guard as a path-authority surface, and the layer is identical + fully
/// deterministic on every install.
///
/// HONESTY RULE (review decision #1, Islam): the engine-defaults layer ships
/// EMPTY in 2-1. It previously seeded `restart.policy = "on-failure"`, but the
/// reaper reads the Restart Policy from the SQLite spawn record (NOT config), so
/// config must not advertise/seed a key it does not control — that would be a
/// misleading no-op. The reaper's default keeps coming from
/// [`RestartPolicy::default`](super::restart::RestartPolicy) in the engine,
/// unchanged. Kept as a comment-only TOML (parses to an empty table) so the
/// four-layer plumbing stays real and the engine-defaults slot is honestly
/// present-but-empty; a later story that makes a unified key engine-controlled
/// will add it here. A parse failure is an ENGINE BUG (compile-time constant),
/// surfaced as a typed [`ConfigError::MalformedLayer`], never a panic.
const ENGINE_DEFAULTS_TOML: &str = "\
# Hekma engine config defaults (the weakest config layer).
# Embedded in the engine; the same for every Agent Instance. Intentionally empty:
# no unified config key is engine-controlled yet. Keys are added here as they
# become engine-controlled.
";

/// A human label for the embedded engine-defaults layer in diagnostics (it has
/// no filesystem path — it is a compiled-in constant).
const ENGINE_DEFAULTS_LABEL: &str = "<engine-defaults>";

/// The reserved IDENTITY key `materialize_home` seeds into an instance
/// `config.toml` (`name = "<instance>"`), filtered out of the resolved effective
/// config so it is not presented as a settable unified key (review patch #4). It
/// is instance identity — the row + Agent Home directory name — not user config.
const RESERVED_IDENTITY_KEY: &str = "name";

/// Filename of the adapter snapshot inside an Agent Home (story 1.3).
///
/// Holds the effective (current-OS) Capability Declaration, the Metering Source,
/// and (for a manifest adapter) the manifest path 1.4 needs to launch it. JSON
/// so the engine avoids a `toml` dependency (AD-3: only adapter-api owns TOML).
/// `[ASSUMPTION]` on the filename.
const ADAPTER_SNAPSHOT_FILE: &str = "adapter.json";

/// The persisted adapter snapshot written into an Agent Home at registration.
///
/// This is the on-disk form of the resolved adapter. `kt agent show` reads it
/// back to render the effective per-OS Capability Declaration (AC1 "visible for
/// the instance") without re-resolving the adapter. Structured artifacts live
/// as files in the home (AD-6), keeping the DB lean.
///
/// ## Full declaration persisted; projection happens at READ time (F3)
///
/// The snapshot stores the **full** per-OS [`CapabilityDeclaration`], NOT a
/// single-OS projection frozen to the registering host. The effective
/// (current-OS) view is computed in [`Registry::effective_capabilities`] by
/// projecting onto [`OsId::current`] when the snapshot is read. This keeps the
/// state directory portable: a home registered on one OS and later read on
/// another projects correctly for the OS actually running, instead of returning
/// a stale projection captured at registration.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct AdapterSnapshot {
    /// The adapter kind (mirrors the instance `kind` column).
    kind: String,
    /// The declared Metering Source, as its wire string.
    metering_source: String,
    /// The manifest path, present only for a manifest adapter (1.4 needs it).
    manifest_path: Option<String>,
    /// The full per-OS Capability Declaration (projected at read time).
    declaration: CapabilityDeclaration,
    /// The resolved `start` launch (exec + args + env) captured at REGISTRATION,
    /// present only for a manifest adapter that declares a `[lifecycle.start]`
    /// template. The supervisor USES this at start instead of re-reading the
    /// manifest — removing a fragile start-time re-read (a hosted-runner
    /// filesystem quirk dropped the re-read `args`, so the agent spawned with the
    /// right binary but ZERO args). Persisted via the dedicated [`LaunchSnapshot`]
    /// DTO — the live [`StartLaunch`] is intentionally non-`Serialize` (AD-10:
    /// a post-`apply_config_mapping` launch can hold resolved secret cleartext).
    /// `#[serde(default)]` for backward compat: a snapshot written before this
    /// field existed (or a native adapter) has no `launch` key, deserializes to
    /// `None`, and the start path falls back to the existing manifest re-read
    /// (`resolve_start_launch`).
    #[serde(default)]
    launch: Option<LaunchSnapshot>,
}

/// The persisted form of a resolved [`StartLaunch`] inside the adapter snapshot.
///
/// A DEDICATED serialize-only DTO — NOT the live [`StartLaunch`], which is
/// deliberately non-`Serialize` (spine AD-10): a post-[`apply_config_mapping`](crate::adapter::apply_config_mapping)
/// launch can hold resolved secret cleartext in its plain-`String` `args`/`env`,
/// so the live type must never be serializable. Only the REGISTRATION-time launch
/// (no resolved secrets — just the manifest's `[lifecycle.start]` exec/args/env)
/// is snapshotted, and it rides through this DTO. Mirrors the
/// [`EffectiveConfigSnapshot`] precedent one function away: serialize a dedicated
/// DTO, keep the live domain type decoupled from the on-disk schema.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct LaunchSnapshot {
    /// The executable to run (program name or path).
    exec: String,
    /// Positional arguments.
    args: Vec<String>,
    /// Environment overrides.
    env: std::collections::BTreeMap<String, String>,
}

impl From<&StartLaunch> for LaunchSnapshot {
    fn from(launch: &StartLaunch) -> Self {
        Self {
            exec: launch.exec.clone(),
            args: launch.args.clone(),
            env: launch.env.clone(),
        }
    }
}

impl From<LaunchSnapshot> for StartLaunch {
    fn from(snapshot: LaunchSnapshot) -> Self {
        Self {
            exec: snapshot.exec,
            args: snapshot.args,
            env: snapshot.env,
        }
    }
}

/// The schema version stamped on the persisted [`EffectiveConfigSnapshot`]
/// (story 2-3). A monotonically-increasing integer (the `adapter.json` snapshot
/// has no version because it is engine-internal; the effective-config snapshot
/// is a PROMISED AD-9 artifact for Hosts/debugging, so it carries a version — a
/// later shape change bumps this, mirroring the `list`/`show` `--json`
/// versioned-document convention `kt` already exposes). Starts at 1.
const EFFECTIVE_CONFIG_SNAPSHOT_SCHEMA_VERSION: u32 = 1;

/// One resolved leaf in the persisted effective-config snapshot (story 2-3): the
/// dotted key, the RENDERED value, and its winning source layer.
///
/// The `value` is the [`ResolvedValue::display`] string — the SAME single
/// display path the human `config get` table and `config get --json` render
/// (AC8): routing every surface through `display()` keeps the story-2-4 masking
/// seam to ONE choke point, so a `secret:NAME` value is MASKED (`secret:****`) in
/// this persisted snapshot exactly as in `config get` (never the cleartext — the
/// resolved secret reaches only the adapter, FR-14). `source` is the kebab-case
/// [`SourceLayer`] wire label (its serde form).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct EffectiveConfigEntry {
    /// The dotted leaf key (`model`, `agent.tools.web_search`, …).
    key: String,
    /// The rendered winning value (via the single `display()` path — AC8).
    value: String,
    /// The winning layer's stable label (`engine-default` / … / `invocation-override`).
    source: SourceLayer,
}

/// The persisted effective-config snapshot written into an Agent Home at START
/// (story 2-3, spine AD-9 "start resolves to an EffectiveConfig snapshot
/// persisted in the Agent Home, every value tagged with its source layer" +
/// AD-6 "effective-config snapshots are files inside the Agent Home").
///
/// This is the durable answer to FR-13's "what will actually apply on next
/// start, and where each value came from" — a Host/operator/debugging artifact.
/// It mirrors the [`AdapterSnapshot`] precedent EXACTLY (a dedicated
/// `#[derive(Serialize, Deserialize)]` DTO, written with
/// `serde_json::to_string_pretty` through path authority) — but written at start,
/// not registration, and OVERWRITTEN every start/restart (AC7), since "effective
/// config at start" does not exist until a start happens.
///
/// Built by ITERATING [`EffectiveConfig::iter`] into `entries` (the in-memory
/// [`EffectiveConfig`]/[`ResolvedValue`] are deliberately NOT `Serialize` — the
/// snapshot file schema stays decoupled from the internal type, matching the
/// `adapter.json` DTO decision).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct EffectiveConfigSnapshot {
    /// The snapshot schema version ([`EFFECTIVE_CONFIG_SNAPSHOT_SCHEMA_VERSION`]).
    schema_version: u32,
    /// Every resolved leaf, sorted by key (the [`EffectiveConfig`] iteration
    /// order is already deterministic via its `BTreeMap`).
    entries: Vec<EffectiveConfigEntry>,
}

impl EffectiveConfigSnapshot {
    /// Build the snapshot DTO from a resolved [`EffectiveConfig`] (story 2-3).
    ///
    /// Walks every leaf, rendering the value via the ONE [`ResolvedValue::display`]
    /// path (AC8) and tagging it with the winning [`SourceLayer`]. Pure (no I/O),
    /// so it is unit-testable in isolation; the writer serializes + persists it.
    fn from_effective(effective: &EffectiveConfig) -> Self {
        let entries = effective
            .iter()
            .map(|(key, resolved)| EffectiveConfigEntry {
                key: key.clone(),
                value: resolved.display(),
                source: resolved.source,
            })
            .collect();
        Self {
            schema_version: EFFECTIVE_CONFIG_SNAPSHOT_SCHEMA_VERSION,
            entries,
        }
    }
}

/// Retain or delete the Agent Home when removing an instance (AC4).
///
/// Named directly from the acceptance criterion's "retain or delete". The DB
/// row is always deleted; this only decides the fate of the on-disk Agent Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoveDisposition {
    /// Leave the Agent Home directory intact on disk.
    Retain,
    /// Remove the Agent Home directory tree.
    Delete,
}

type FileStamp = Option<(std::time::SystemTime, u64)>;
type ConfigCacheMap = std::collections::HashMap<InstanceName, (FileStamp, String, EffectiveConfig)>;
type MeteringSourceCacheMap = std::collections::HashMap<InstanceName, (FileStamp, String)>;

/// The registry service: the engine's registration capability.
///
/// Owns a resolved [`EnginePaths`] (path authority) and a [`StateStore`]. Open
/// one with [`Registry::open`]; each call is self-contained.
pub struct Registry {
    pub(crate) paths: EnginePaths,
    /// The READ-ONLY connection (story 21-1, AD-27): every read the registry
    /// and the supervisor do. SQLite refuses a write on it (`query_only`).
    pub(crate) store: SqliteStore,
    /// The store writer: the only state.db writer in this engine process.
    pub(crate) writer: StoreWriter,
    /// Import notes from a v12 upgrade on this open, drained once by the
    /// engine onto its diagnostic surface.
    pub(crate) open_notes: std::sync::Mutex<Vec<String>>,
    /// Story 24-3: the proxied calls this open closed for a dead owner, as
    /// (crash, recovered) — the `Recovery` event's call counts.
    pub(crate) closed_calls: (u64, u64),
    /// The published Run snapshot (story 21-2, AD-25). Only store-writer
    /// post-commit hooks publish into it.
    pub(crate) run_snapshot: std::sync::Arc<crate::domain::runs::snapshot::SnapshotPublisher>,
    /// The cached policy set (story 21-3, amendment 3): loaded at open,
    /// swapped only by a policy-change job's post-commit hook.
    pub(crate) policies: std::sync::Arc<crate::domain::runs::policy::PolicyCache>,
    /// Events an open produced (the policy sweep's Run events, the FR-21
    /// upgrade event) for `Engine::open` to publish on the bus; they are
    /// already durable in the outbox.
    pub(crate) open_events: std::sync::Mutex<Vec<(u64, crate::domain::bus::EngineEvent)>>,
    /// Story 23-1: the `PRAGMA data_version` the reader last saw. The reaper
    /// tick compares against it to notice a FOREIGN engine's commits (this
    /// engine's own commits publish through the writer's post-commit hooks;
    /// they may bump the counter too, and an extra reload publish is
    /// harmless).
    pub(crate) data_version: std::sync::Mutex<i64>,
    /// Story 24-4: the `PRAGMA data_version` the WRITER's connection last
    /// saw. It changes only when another connection commits, so it tells a
    /// foreign commit from this engine's own (the reader's counter moves
    /// for both); `None` until the first check anchors it.
    pub(crate) writer_data_version: std::sync::Arc<std::sync::Mutex<Option<i64>>>,
    /// Last SQLite `PRAGMA data_version` observed by `refresh_policy_cache` so
    /// idle 250 ms reaper ticks skip `policies_fingerprint` `group_concat` scans.
    pub(crate) policy_data_version: std::sync::Mutex<Option<i64>>,
    /// The engine's own Lease and window options, which the read surfaces
    /// fall back to where no Operator setting is stored (`silent_ends_at`
    /// agrees with the sweeper). The library default until the engine sets
    /// it at open.
    pub(crate) leases: crate::domain::runs::lease::LeaseOptions,
    /// Phase 3B (PR 3.3): per-instance resolved-config cache validated against
    /// `config.toml`'s `(modified, len)` + kind, eliminating redundant TOML
    /// reads/parses on every `fleet()` call. Zero globals (`embed_clean`).
    config_cache: std::sync::Mutex<ConfigCacheMap>,
    /// Phase 3B (PR 3.3): per-instance `metering_source` cache validated
    /// against `adapter.json`'s `(modified, len)`.
    metering_source_cache: std::sync::Mutex<MeteringSourceCacheMap>,
}

impl Registry {
    /// Open a registry rooted at an optional state-dir base.
    ///
    /// `base`:
    /// * `Some(path)` — use it (tests / explicit embedding).
    /// * `None` — resolve via `KTESIO_STATE_DIR` then the platform data dir
    ///   ([`EnginePaths::new`]).
    ///
    /// Ensures the state dir exists and opens (creating + migrating) the DB.
    pub fn open(base: Option<std::path::PathBuf>) -> Result<Self, RegistryError> {
        let paths = Self::resolve_paths(base)?;
        // Create the state base (and thus its parent chain) before opening the
        // DB — a fresh install has no directory yet (AC1 "fresh state").
        ensure_dir(paths.state_base(), "<state-dir>")?;
        // Story 21-1: the writer opens (and migrates) FIRST, importing the
        // pre-v12 event files once; then the read-only connection opens on
        // the migrated database.
        let legacy = LegacyFiles { paths: &paths };
        // Story 21-3: the v15 step reads the persisted config layers
        // through the REAL resolution (engine defaults, kind defaults,
        // instance config.toml) to build the FR-21 upgrade's pending list.
        let (write_store, notes) = SqliteStore::open_with_legacy(
            &paths.state_db(),
            &legacy,
            &super::registry_policy::RegistryBreachDefault,
        )
        .map_err(|err| match err {
            StoreError::Backend(detail) if detail.starts_with("outbox import refused") => {
                RegistryError::OutboxOpenRefused { detail }
            }
            other => RegistryError::Store(other),
        })?;
        legacy.retire_outbox_files();
        // Story 23-1: the per-call records store attaches to the writer's
        // connection (one batch commits both files), and the calls a dead
        // proxy owner left open close now — `recovered` when the ledger has
        // their usage, else `crash` — before anything else runs. A live
        // owner's rows (another engine on this state dir) are left alone.
        let mut notes = notes;
        let mut closed_calls = (0, 0);
        match crate::store::calls_sqlite::segment_path(&paths.calls_dir())
            .and_then(|segment| write_store.attach_calls(Some(&segment)))
        {
            Ok(()) => {
                let backend = crate::backends::current();
                let probe = |fingerprint: &crate::ports::ProcessFingerprint| {
                    crate::ports::ProcessBackend::probe_alive(&backend, fingerprint)
                };
                // Story 24-4: open calls a dead owner left in an older daily
                // file move to the head first, so the closure below closes
                // them too.
                if let Err(err) = write_store.absorb_open_calls(&paths.calls_dir(), &probe) {
                    notes.push(format!(
                        "the proxied calls left open in older per-call record files could not \
                         all be read ({err}); they are closed at a later start"
                    ));
                }
                match write_store.close_orphaned_calls(&probe) {
                    Ok((0, 0)) => {}
                    Ok((crashed, recovered)) => {
                        closed_calls = (crashed, recovered);
                        notes.push(format!(
                            "{crashed} proxied call(s) in flight when the previous host stopped \
                             were closed as crashed (their usage is unknown) and {recovered} as \
                             recovered"
                        ))
                    }
                    Err(err) => notes.push(format!(
                        "the proxied calls left open by a stopped host could not be closed \
                         ({err}); they stay open until the next start"
                    )),
                }
            }
            Err(err) => {
                // Fall back to an in-memory segment so proxied calls still
                // meter (their usage rows are in state.db); the records of
                // this run are lost, and the note says so.
                notes.push(format!(
                    "the per-call records store could not be opened ({err}); calls are metered \
                     but their records are not kept until it opens"
                ));
                let _ = write_store.attach_calls(None);
            }
        }
        let writer = StoreWriter::spawn(write_store)?;
        let store = SqliteStore::open_read_only(&paths.state_db())?;
        // Story 21-2: the writer publishes the initial Run snapshot (every
        // non-ended Run) before any other job runs.
        let run_snapshot =
            std::sync::Arc::new(crate::domain::runs::snapshot::SnapshotPublisher::default());
        // An unreadable Run row degrades the snapshot to empty with a note
        // rather than refusing the open (graceful degradation).
        let publisher = std::sync::Arc::clone(&run_snapshot);
        if let Err(err) = writer.call(move |ctx| {
            let entries = crate::domain::runs::ops::open_entries(ctx.store())?;
            // Story 22-1: the key index loads with the Runs.
            let keys = crate::domain::runs::keys::open_keys(ctx.store())?;
            // Story 23-1: the endpoint bindings load with them.
            let bindings = crate::domain::runs::bindings::published_table(ctx.store())?;
            ctx.after_commit(move || {
                publisher.publish_changes(entries, keys);
                publisher.publish_bindings(bindings);
            });
            Ok(())
        }) {
            notes.push(format!(
                "the open Runs could not be read into the published Run snapshot ({err}); it \
                 starts empty and fills as Runs change"
            ));
        }
        let mut registry = Self {
            paths,
            store,
            writer,
            open_notes: std::sync::Mutex::new(notes),
            closed_calls,
            run_snapshot,
            policies: std::sync::Arc::new(crate::domain::runs::policy::PolicyCache::default()),
            open_events: std::sync::Mutex::new(Vec::new()),
            data_version: std::sync::Mutex::new(0),
            writer_data_version: std::sync::Arc::default(),
            policy_data_version: std::sync::Mutex::new(None),
            leases: crate::domain::runs::lease::LeaseOptions::default(),
            config_cache: std::sync::Mutex::new(std::collections::HashMap::new()),
            metering_source_cache: std::sync::Mutex::new(std::collections::HashMap::new()),
        };
        // Story 23-1: anchor the reader's change counter so the engine's own
        // open-time jobs (the policy sweep below) never read as a foreign
        // commit on the first tick.
        if let Ok(version) = registry.store.data_version() {
            *registry.data_version.lock().expect("data version mutex") = version;
        }
        // Story 24-4: and the writer's, so the first tick tells a foreign
        // commit from this engine's own.
        let anchor = std::sync::Arc::clone(&registry.writer_data_version);
        let _ = registry.writer.call(move |ctx| {
            let version = ctx.store().data_version()?;
            *anchor.lock().unwrap_or_else(|p| p.into_inner()) = Some(version);
            Ok(())
        });
        // Story 21-3: the cached policy set loads, the FR-21 upgrade
        // finishes (pending list → config writes → markers + one event),
        // and every open Run resolves once so the stored resolutions and
        // the snapshot start true. All fail soft (open notes), and the
        // events ride `open_events` to the bus.
        // The open's own load is the BASELINE: stamp the fingerprint so
        // the first reaper tick does not read as a foreign change and
        // re-check every supervised Run for nothing (a reload means "the
        // policy table moved since we loaded" — the round-3 M1 lesson,
        // found by the adoption suite's mid-configuration window). The
        // fingerprint is read BEFORE the load: a change another engine
        // commits between the two then reads as stale at the first tick
        // and reloads, instead of being stamped as already seen.
        let baseline = registry.store.policies_fingerprint();
        if let Some(note) = registry.load_policy_cache() {
            registry.push_open_note(note);
        }
        if let Ok(fingerprint) = baseline {
            registry.policies.stamp(fingerprint);
        }
        registry.finish_breach_default_upgrade();
        registry.initial_policy_sweep();
        Ok(registry)
    }

    /// Clear an instance's FR-21 upgrade marker (story 21-3): an explicit
    /// `budget.breach_action` write ends the "kept on pause by upgrade"
    /// note. Best-effort — a failure returns a warning note (the marker
    /// stays, harmless: the action already resolves from the explicit key
    /// the write just set, and the note clears on the next write).
    pub(crate) fn clear_breach_default_marker(&self, name: &InstanceName) -> Option<String> {
        let instance = name.as_str().to_string();
        match self
            .writer
            .call(move |ctx| ctx.store().clear_breach_default(&instance))
        {
            Ok(()) => None,
            Err(err) => Some(format!(
                "the upgrade note could not be cleared ({err}); the action already resolves \
                 from the key you set, and the note clears on the next config write"
            )),
        }
    }

    /// The Run snapshot publisher (story 21-2): writer jobs that change a
    /// Run hand it to [`crate::domain::runs::ops::commit`].
    pub(crate) fn run_publisher(
        &self,
    ) -> &std::sync::Arc<crate::domain::runs::snapshot::SnapshotPublisher> {
        &self.run_snapshot
    }

    /// The current published Run snapshot (story 21-2): the data path's
    /// lock-free view of every non-ended Run.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn run_snapshot(
        &self,
    ) -> std::sync::Arc<crate::domain::runs::snapshot::RunSnapshot> {
        self.run_snapshot.current()
    }

    /// The subject Run of `event`, for the SSE Selector filter (story
    /// 21-5): Run, Usage and Breach events name their Run directly; a
    /// Transition belongs to its instance's open process-owning Run (the
    /// snapshot's owners map, then the store); Policy and
    /// breach-default-upgrade events name no Run (delivered only without a
    /// Selector).
    pub(crate) fn event_subject_run(&self, event: &crate::domain::EngineEvent) -> Option<RunId> {
        use crate::domain::EngineEvent;
        match event {
            EngineEvent::Run(event) => Some(event.run_id.clone()),
            EngineEvent::UsageUpdate(update) => Some(update.event.run_id.clone()),
            EngineEvent::BudgetBreach(breach) => Some(RunId::from_wire(breach.run_id.clone())),
            EngineEvent::Transition(transition) => {
                let snapshot = self.run_snapshot();
                snapshot
                    .owner_of(&transition.instance)
                    .map(|entry| entry.record.run_id.clone())
                    .or_else(|| {
                        // Not in the snapshot (a fresh engine, or the Run
                        // just ended — a `stopped`/`failed` transition
                        // publishes after its owner Run's end commits): the
                        // read-only store read of the instance's NEWEST
                        // owner Run, ended or not.
                        InstanceName::new(&transition.instance)
                            .ok()
                            .and_then(|name| {
                                self.store
                                    .snapshot(|store| {
                                        use crate::ports::RunRecords as _;
                                        store.latest_process_run(&name)
                                    })
                                    .ok()
                                    .flatten()
                                    .map(|record| record.run_id)
                            })
                    })
            }
            EngineEvent::Policy(_) | EngineEvent::BreachDefaultUpgraded(_) => None,
            // Story 22-1: a credential event's subject is its Run.
            EngineEvent::Credential(event) => Some(event.run_id.clone()),
            // Story 23-1: a binding event names no Run.
            EngineEvent::Binding(_) => None,
            // Story 22-2: a reveal names an instance and secrets, no Run.
            EngineEvent::SecretRevealed(_) => None,
            EngineEvent::ProxySetting(_) => None,
            // Story 24-3: a reconcile summary names no Run.
            EngineEvent::Recovery(_) => None,
        }
    }

    /// The labels `run_id` carries NOW (story 21-5, the SSE Selector
    /// filter's read): the published snapshot first (no SQL), one
    /// read-only store read when the Run is absent from it — ended Runs
    /// keep matching until compaction. `Ok(None)` when no row exists.
    pub(crate) fn run_current_labels(
        &self,
        run_id: &RunId,
    ) -> Result<Option<Vec<crate::domain::Label>>, StoreError> {
        let snapshot = self.run_snapshot();
        if let Some(entry) = snapshot.run(run_id) {
            return Ok(Some(entry.labels.clone()));
        }
        self.store.snapshot(
            |store| -> Result<Option<Vec<crate::domain::Label>>, StoreError> {
                use crate::ports::RunRecords as _;
                if store.run_record(run_id)?.is_none() {
                    return Ok(None);
                }
                Ok(Some(store.run_labels(run_id)?))
            },
        )
    }

    /// Run a Run-registry operation as one writer job and commit its changes
    /// (outbox rows + the snapshot publish). A refusal that is not a store
    /// error comes back as `Ok(Err(..))` from the job, so the writer commits
    /// nothing for it.
    pub(crate) fn run_job<R: Send + 'static>(
        &self,
        op: impl FnOnce(
                &SqliteStore,
            )
                -> Result<(R, crate::domain::runs::ops::RunChanges), crate::domain::RunError>
            + Send
            + 'static,
    ) -> Result<(R, Vec<crate::domain::runs::ops::CommittedRunEvent>), crate::domain::RunError>
    {
        let publisher = std::sync::Arc::clone(&self.run_snapshot);
        self.writer
            .call(move |ctx| match op(ctx.store()) {
                Ok((value, changes)) => {
                    let events = crate::domain::runs::ops::commit(ctx, &publisher, changes)?;
                    Ok(Ok((value, events)))
                }
                Err(crate::domain::RunError::Store(err)) => Err(err),
                Err(refusal) => Ok(Err(refusal)),
            })
            .map_err(crate::domain::RunError::Store)?
    }

    /// One Run's facade view, read on the read-only connection. Story
    /// 19-5: with its newest reconciled figure and the drift, when it has
    /// one.
    pub(crate) fn run_view(
        &self,
        run_id: &crate::domain::RunId,
    ) -> Result<crate::domain::RunView, crate::domain::RunError> {
        self.store.snapshot(|store| {
            Ok(
                crate::domain::runs::ops::view(store, run_id, &self.leases).and_then(|mut view| {
                    view.reconciled =
                        store
                            .current_reconciliation(run_id)?
                            .map(|(current, submissions)| {
                                crate::domain::runs::reconcile::ReconciledView::of(
                                    current,
                                    submissions,
                                    &view.usage,
                                )
                            });
                    Ok(view)
                }),
            )
        })?
    }

    /// Accept a Run's confirmed usage (story 19-5): one writer job. An
    /// unknown Run is `NotFound`; a stored `(run, reference)` with the same
    /// figures is a replay (nothing stored, no event), with different
    /// figures `ReconciliationConflict`; an accepted one is stored and
    /// commits one `reconciled` Run event.
    pub(crate) fn reconcile_run(
        &self,
        run_id: &crate::domain::RunId,
        request: crate::domain::runs::reconcile::ReconcileRequest,
        submitted_by: &'static str,
    ) -> Result<
        (
            crate::domain::runs::reconcile::ReconcileOutcome,
            Vec<crate::domain::runs::ops::CommittedRunEvent>,
        ),
        crate::domain::RunError,
    > {
        use crate::domain::runs::reconcile::{ReconcileOutcome, Reconciliation};
        use crate::ports::RunRecords as _;
        request.validate()?;
        let id = run_id.clone();
        self.run_job(move |store| {
            let mut changes = crate::domain::runs::ops::RunChanges::default();
            let record = store.run_record(&id)?;
            if let Some(stored) = store.reconciliation(&id, &request.reference)? {
                if stored.figures == request {
                    return Ok((
                        ReconcileOutcome {
                            reconciliation: stored,
                            replayed: true,
                        },
                        changes,
                    ));
                }
                return Err(crate::domain::RunError::ReconciliationConflict {
                    run_id: id.as_str().to_string(),
                    reference: request.reference.clone(),
                });
            }
            let Some(record) = record else {
                // A NEW reference on a Run retention deleted the detail of
                // (summary kept): say so, rather than "no such Run".
                return Err(if store.compacted_run(id.as_str())?.is_some() {
                    crate::domain::RunError::RunCompacted {
                        run_id: id.as_str().to_string(),
                    }
                } else {
                    crate::domain::RunError::NotFound {
                        run_id: id.as_str().to_string(),
                    }
                });
            };
            let row = Reconciliation {
                run_id: id.clone(),
                figures: request,
                submitted_by: submitted_by.to_string(),
                submitted_at: crate::time::now_rfc3339(),
                estimate: crate::domain::cost::EstimateLabel::Reconciled,
            };
            store.insert_reconciliation(&row)?;
            crate::domain::runs::ops::note_reconciled(
                store,
                &mut changes,
                &record,
                format!("{} {}", row.figures.source.as_str(), row.figures.reference),
            )?;
            Ok((
                ReconcileOutcome {
                    reconciliation: row,
                    replayed: false,
                },
                changes,
            ))
        })
    }

    /// Every submission for a Run, newest first (story 19-5). An unknown
    /// Run is `NotFound`; a compacted Run's submissions are kept, so they
    /// are still listed.
    pub(crate) fn run_reconciliations(
        &self,
        run_id: &crate::domain::RunId,
    ) -> Result<Vec<crate::domain::runs::reconcile::Reconciliation>, crate::domain::RunError> {
        use crate::ports::RunRecords as _;
        let found = self.store.snapshot(|store| {
            if store.run_record(run_id)?.is_none()
                && store.compacted_run(run_id.as_str())?.is_none()
            {
                return Ok(None);
            }
            store.reconciliations(run_id).map(Some)
        })?;
        found.ok_or_else(|| crate::domain::RunError::NotFound {
            run_id: run_id.as_str().to_string(),
        })
    }

    /// The retention windows and the compaction state (story 24-4), read
    /// on the read-only connection.
    pub(crate) fn retention_view(
        &self,
    ) -> Result<crate::domain::runs::retention::RetentionView, StoreError> {
        self.store.snapshot(|store| {
            Ok(crate::domain::runs::retention::RetentionView {
                settings: store.retention_settings()?,
                compaction: store.compaction_state()?,
            })
        })
    }

    /// Change the retention windows (story 24-4): one writer job.
    pub(crate) fn set_retention(
        &self,
        change: crate::domain::runs::retention::RetentionChange,
    ) -> Result<crate::domain::runs::retention::RetentionView, StoreError> {
        let at = crate::time::now_rfc3339();
        self.writer().call(move |ctx| {
            ctx.store().set_retention(&change, &at)?;
            Ok(())
        })?;
        self.retention_view()
    }

    /// The sweep settings in force (the stored row over `options`), read
    /// on the read-only connection.
    pub(crate) fn lease_settings_view(
        &self,
        options: &crate::domain::runs::lease::LeaseOptions,
    ) -> Result<crate::domain::runs::lease::LeaseSettings, StoreError> {
        let stored = self.store.snapshot(|store| store.stored_lease_settings())?;
        Ok(crate::domain::runs::lease::LeaseSettings::of(
            options,
            stored.as_ref(),
        ))
    }

    /// Change the sweep settings: one writer job reads the row in force,
    /// merges the change over it and writes it, so two changes never lose
    /// each other. The sweeper reads the row on its next tick.
    pub(crate) fn set_lease_settings(
        &self,
        change: crate::domain::runs::lease::LeaseSettingsChange,
        options: crate::domain::runs::lease::LeaseOptions,
    ) -> Result<crate::domain::runs::lease::LeaseSettings, StoreError> {
        let at = crate::time::now_rfc3339();
        self.writer().call(move |ctx| {
            let stored = ctx.store().stored_lease_settings()?;
            let next = change.applied(&options, stored.as_ref(), &at);
            ctx.store().put_lease_settings(&next)
        })?;
        self.lease_settings_view(&options)
    }

    /// A compacted Run's summary (story 24-4), read on the read-only
    /// connection; `None` when the id was never compacted.
    pub(crate) fn compacted_run(
        &self,
        run_id: &str,
    ) -> Result<Option<crate::domain::runs::retention::CompactedRun>, StoreError> {
        self.store.snapshot(|store| store.compacted_run(run_id))
    }

    /// A Run's wire disposition reasons (`hold`, `reject`, `reroute …`),
    /// read on the read-only connection.
    pub(crate) fn run_disposition_reasons(
        &self,
        run_id: &crate::domain::RunId,
    ) -> Result<Vec<String>, StoreError> {
        use crate::ports::RunRecords;
        self.store
            .snapshot(|store| store.run_disposition_reasons(run_id))
    }

    /// One Run's row, read on the read-only connection (story 21-9).
    pub(crate) fn run_record(
        &self,
        run_id: &crate::domain::RunId,
    ) -> Result<Option<crate::domain::RunRecord>, crate::domain::RunError> {
        use crate::ports::RunRecords;
        Ok(self.store.snapshot(|store| store.run_record(run_id))?)
    }

    /// The instance a lifecycle verb acts on for `record`, or the per-Run
    /// refusal, read on the read-only connection
    /// ([`crate::domain::runs::dispositions::lifecycle_target`]).
    pub(crate) fn lifecycle_target(
        &self,
        verb: crate::domain::RunLifecycleVerb,
        record: &crate::domain::RunRecord,
    ) -> Result<String, crate::domain::RunError> {
        self.store.snapshot(|store| {
            Ok(crate::domain::runs::dispositions::lifecycle_target(
                store, verb, record,
            ))
        })?
    }

    /// The nearest ancestor of `record` that is itself `held` (read-only
    /// connection): what a release of a `held` child must name, or `None`
    /// when nothing above holds it.
    pub(crate) fn held_ancestor(
        &self,
        record: &crate::domain::RunRecord,
    ) -> Result<Option<crate::domain::RunRecord>, crate::domain::RunError> {
        Ok(self
            .store
            .snapshot(|store| crate::domain::runs::verbs::held_ancestor(store, record))?)
    }

    /// Every Run above `record` that holds it
    /// ([`crate::domain::runs::verbs::holders_above`]), when `record` is held
    /// only from above: `held`, owning no process, with no `hold` of its own.
    /// Empty for any other Run, and for one nothing above holds. A set
    /// `resume` or `release` frees such a Run only when each of them is
    /// lifted.
    pub(crate) fn holders_of_held_child(
        &self,
        record: &crate::domain::RunRecord,
    ) -> Result<Vec<crate::domain::runs::verbs::Holder>, crate::domain::RunError> {
        use crate::ports::RunRecords;
        Ok(self.store.snapshot(|store| {
            if record.status != crate::domain::RunStatus::Held
                || record.process_owner
                || store
                    .run_disposition_reasons(&record.run_id)?
                    .iter()
                    .any(|reason| reason == "hold")
            {
                return Ok(Vec::new());
            }
            crate::domain::runs::verbs::holders_above(store, record)
        })?)
    }

    /// Plan a disposition verb on the read-only connection: the Run's row
    /// when `verb` would act on it, else the refusal its act would answer
    /// ([`crate::domain::runs::dispositions::plan`]).
    pub(crate) fn plan_disposition(
        &self,
        run_id: &crate::domain::RunId,
        verb: &crate::domain::DispositionVerb,
    ) -> Result<(crate::domain::RunRecord, Option<String>), crate::domain::RunError> {
        self.store
            .snapshot(|store| Ok(crate::domain::runs::dispositions::plan(store, run_id, verb)))?
    }

    /// [`Registry::plan_disposition`] for a reroute whose route is not chosen
    /// yet ([`crate::domain::runs::dispositions::plan_reroute_unrouted`]).
    pub(crate) fn plan_reroute_unrouted(
        &self,
        run_id: &crate::domain::RunId,
    ) -> Result<(crate::domain::RunRecord, Option<String>), crate::domain::RunError> {
        self.store.snapshot(|store| {
            Ok(crate::domain::runs::dispositions::plan_reroute_unrouted(
                store, run_id,
            ))
        })?
    }

    /// [`Registry::plan_disposition`] for a Run the Run holding it is about to
    /// lift: the refusal of a held ancestor is left out
    /// ([`crate::domain::runs::dispositions::plan_lifted`]).
    pub(crate) fn plan_disposition_lifted(
        &self,
        run_id: &crate::domain::RunId,
        verb: &crate::domain::DispositionVerb,
    ) -> Result<(crate::domain::RunRecord, Option<String>), crate::domain::RunError> {
        self.store.snapshot(|store| {
            Ok(crate::domain::runs::dispositions::plan_lifted(
                store, run_id, verb,
            ))
        })?
    }

    /// The qualifier `verb` carries on a Run as it stands now, on the
    /// read-only connection ([`crate::domain::runs::dispositions::planned_qualifier`]).
    pub(crate) fn disposition_qualifier(
        &self,
        run_id: &crate::domain::RunId,
        verb: &crate::domain::DispositionVerb,
    ) -> Result<Option<String>, crate::domain::RunError> {
        self.store.snapshot(|store| {
            Ok(crate::domain::runs::dispositions::planned_qualifier(
                store, run_id, verb,
            ))
        })?
    }

    /// The instance's open process-owning Run, read on the read-only
    /// connection (story 21-9): `InstanceNotFound` when no instance has the
    /// name, `NoOpenRun` when it has no open Run.
    pub(crate) fn instance_run(
        &self,
        instance: &str,
    ) -> Result<crate::domain::RunView, crate::domain::RunError> {
        use crate::ports::{RunRecords, StateStore};
        let name = InstanceName::new(instance).map_err(|e| crate::domain::RunError::Invalid {
            field: "instance".to_string(),
            reason: e.to_string(),
        })?;
        self.store.snapshot(|store| {
            Ok(match store.open_process_run(&name)? {
                Some(record) => crate::domain::runs::ops::view(store, &record.run_id, &self.leases),
                None if store.get_instance(&name)?.is_none() => {
                    Err(crate::domain::RunError::InstanceNotFound {
                        instance: instance.to_string(),
                    })
                }
                None => Err(crate::domain::RunError::NoOpenRun {
                    instance: instance.to_string(),
                }),
            })
        })?
    }

    /// Plan a label-verb change on the read-only connection (story 21-9):
    /// the dry run, which writes nothing and so needs no store writer (a
    /// read-only engine plans as well as the data-path owner).
    pub(crate) fn plan_run_labels(
        &self,
        run_id: &crate::domain::RunId,
        change: &crate::domain::LabelChange,
        config: &[crate::domain::Label],
    ) -> Result<crate::domain::LabelOutcome, crate::domain::RunError> {
        let at = crate::time::now_rfc3339();
        self.store.snapshot(|store| {
            Ok(
                crate::domain::runs::ops::label(store, run_id, change, config, true, &at)
                    .map(|(outcome, _)| outcome),
            )
        })?
    }

    /// The instance's open process-owning Run id, read on the read-only
    /// connection (the supervision surfaces' post-reload re-check).
    pub(crate) fn open_process_run(
        &self,
        name: &InstanceName,
    ) -> Result<Option<crate::domain::usage::RunId>, StoreError> {
        use crate::ports::RunRecords;
        Ok(self
            .store
            .snapshot(|store| store.open_process_run(name))?
            .map(|record| record.run_id))
    }

    /// One Run's latch rows, read on the read-only connection.
    pub(crate) fn latches(
        &self,
        run: &crate::domain::usage::RunId,
    ) -> Result<Vec<(crate::domain::LatchKey, crate::domain::BreachAction)>, StoreError> {
        use crate::ports::RunStore as _;
        self.store.snapshot(|store| store.latches(run))
    }

    /// Every non-ended Run (the change facade's context sweep: an
    /// unsupervised instance's stored resolution still gets fresh inputs).
    pub(crate) fn open_runs(&self) -> Result<Vec<crate::domain::runs::RunRecord>, StoreError> {
        use crate::ports::RunRecords;
        self.store.snapshot(|store| store.open_runs())
    }

    /// The Rate one Run's own resolution carries (story 21-3, review
    /// round 2): the per-Run pricing read for usage attributed to a child
    /// Run — its Policy's flat Rate, priced onto its own ledger rows.
    /// Only a POLICY-sourced Rate rides the row (round 3, L5): an
    /// instance- or table-sourced one goes stale after a `cost.rate.*` or
    /// `model` write (only the process-owning Run re-resolves on the
    /// config write), so those price at the evaluator's fresh Rate
    /// instead.
    pub(crate) fn run_rate(
        &self,
        run: &crate::domain::usage::RunId,
    ) -> Result<Option<crate::domain::cost::Rate>, StoreError> {
        use crate::ports::PolicyRecords as _;
        Ok(self
            .store
            .snapshot(|store| store.run_policy(run))?
            .and_then(|row| {
                let sourced = matches!(
                    row.resolution.sources.rate,
                    crate::domain::runs::LimitSource::Policy(_)
                        | crate::domain::runs::LimitSource::Default
                );
                sourced.then_some(row.resolution.rate).flatten()
            }))
    }

    /// Resolve a Selector over the non-ended Runs on the read-only
    /// connection (story 21-9): one indexed read, capped.
    pub(crate) fn select_runs(
        &self,
        selector: &crate::domain::Selector,
    ) -> Result<Vec<crate::domain::RunRecord>, crate::domain::RunError> {
        self.store
            .snapshot(|store| Ok(crate::domain::runs::ops::select(store, selector)))?
    }

    /// [`Self::select_runs`] with each Run assembled as its listing row
    /// (story 21-6's `POST /v0/runs/select` answer): the same capped act
    /// set, read in ONE snapshot so the rows and the set agree.
    pub(crate) fn select_run_summaries(
        &self,
        selector: &crate::domain::Selector,
    ) -> Result<Vec<crate::domain::runs::RunSummary>, crate::domain::RunError> {
        self.store.snapshot(|store| {
            let records = match crate::domain::runs::ops::select(store, selector) {
                Ok(records) => records,
                Err(err) => return Ok(Err(err)),
            };
            let legacy = store.legacy_run().ok().flatten();
            Ok(
                crate::domain::runs::listing::assemble(store, records, legacy, &self.leases)
                    .map_err(crate::domain::RunError::Store),
            )
        })?
    }

    /// The Run listing (story 21-5): one exception-first (or all-inside-the-
    /// window) keyset page plus its counts, with each row's labels, stored
    /// resolution, usage, latches and headroom assembled as bounded point
    /// reads. Read on the read-only connection; a bad cursor is the typed
    /// `invalid-cursor` refusal.
    pub(crate) fn list_runs(
        &self,
        query: &crate::domain::runs::ListRunsQuery,
    ) -> Result<crate::domain::runs::RunListing, crate::domain::RunError> {
        use crate::domain::runs::listing;
        let now = crate::time::now_unix_secs();
        let after = query.after_key()?;
        self.store
            .snapshot(|store| {
                use crate::ports::RunRecords as _;
                // Story 24-4: the stored Run window drives the listing's
                // cutoff (the compaction pass reads the same row); an
                // unreadable row keeps the 7-day default.
                let days = store
                    .retention_settings()
                    .map(|settings| settings.run_retention_days)
                    .unwrap_or(crate::domain::runs::retention::RETENTION_DEFAULT_DAYS);
                let cutoff = crate::domain::runs::retention::cutoff_for(now, days);
                let limit = query.clamped_limit();
                let (records, next_key) = store.list_runs(
                    query.view,
                    query.selector.as_ref(),
                    after.as_deref(),
                    limit,
                    &cutoff,
                )?;
                let legacy = store.legacy_run().ok().flatten();
                let items = listing::assemble(store, records, legacy, &self.leases)?;
                let counts = store.listing_counts(query.view, query.selector.as_ref(), &cutoff)?;
                Ok(crate::domain::runs::RunListing {
                    items,
                    next_cursor: next_key.as_deref().map(crate::domain::runs::encode_cursor),
                    counts,
                })
            })
            .map_err(crate::domain::RunError::Store)
    }

    /// Seed bench Run rows under one instance through the store writer
    /// (story 21-5's perf harness; `#[doc(hidden)]` engine surface is the
    /// only caller). No events, no snapshot publish.
    pub(crate) fn seed_perf_rows(
        &self,
        instance: &str,
        rows: &[crate::domain::runs::listing::PerfRunRow],
    ) -> Result<(), crate::domain::RunError> {
        let instance = instance.to_string();
        let rows = rows.to_vec();
        self.writer
            .call_weighted(rows.len().max(1), move |ctx| {
                crate::domain::runs::listing::seed_perf_rows(ctx.store(), &instance, &rows)
            })
            .map_err(crate::domain::RunError::Store)
    }

    /// Open a READ-ONLY registry (story 21-4): no directory is created, no
    /// migration runs, no legacy import happens, and the store writer is
    /// CLOSED (every write answers a typed refusal). A missing state.db reads
    /// as an empty fleet from an in-memory database — nothing is created on
    /// disk; a state.db below the current schema answers
    /// [`StoreError::NeedsMigration`].
    pub fn open_read_only(base: Option<std::path::PathBuf>) -> Result<Self, RegistryError> {
        let paths = Self::resolve_paths(base)?;
        let db = paths.state_db();
        let store = if db.exists() {
            SqliteStore::open_existing_read_only(&db)?
        } else {
            SqliteStore::open_empty_read_only()?
        };
        let registry = Self {
            paths,
            store,
            writer: StoreWriter::closed(),
            open_notes: std::sync::Mutex::new(Vec::new()),
            closed_calls: (0, 0),
            // A read-only registry serves no data path: its Run snapshot
            // stays empty (only a store writer publishes, AD-25).
            run_snapshot: std::sync::Arc::new(
                crate::domain::runs::snapshot::SnapshotPublisher::default(),
            ),
            // Reads still resolve Policies (the dry run, `hekma policy
            // list`): the cache loads from the read-only connection.
            policies: std::sync::Arc::new(crate::domain::runs::policy::PolicyCache::default()),
            open_events: std::sync::Mutex::new(Vec::new()),
            data_version: std::sync::Mutex::new(0),
            writer_data_version: std::sync::Arc::default(),
            policy_data_version: std::sync::Mutex::new(None),
            leases: crate::domain::runs::lease::LeaseOptions::default(),
            config_cache: std::sync::Mutex::new(std::collections::HashMap::new()),
            metering_source_cache: std::sync::Mutex::new(std::collections::HashMap::new()),
        };
        // Fingerprint first, then load (see the writer open above).
        let baseline = registry.store.policies_fingerprint();
        if let Some(note) = registry.load_policy_cache() {
            registry.push_open_note(note);
        }
        if let Ok(fingerprint) = baseline {
            registry.policies.stamp(fingerprint);
        }
        Ok(registry)
    }

    /// Resolve the state paths WITHOUT opening anything (story 21-4: the
    /// `hekma` CLI locates the state root its Service Host owns), mapping a
    /// resolution failure to the same typed `Io` error both opens raise.
    pub fn resolve_state_paths(
        base: Option<std::path::PathBuf>,
    ) -> Result<EnginePaths, RegistryError> {
        Self::resolve_paths(base)
    }

    /// Resolve the state paths, mapping a resolution failure to the typed
    /// `Io` error naming the offending path (shared by both opens).
    fn resolve_paths(base: Option<std::path::PathBuf>) -> Result<EnginePaths, RegistryError> {
        EnginePaths::new(base).map_err(|e| {
            // AI-4: name the ACTUAL path that failed. A rejected relative
            // `KTESIO_STATE_DIR` carries the offending value itself — not the
            // `<default via …>` placeholder, which describes a resolution mode,
            // not the path the operator typed. Only the genuinely path-less
            // failure (no env var and no platform data dir) keeps the
            // placeholder, because there is no concrete path to name.
            let path = match &e {
                crate::paths::PathError::RelativeStateDir { value } => value.clone(),
                crate::paths::PathError::ConflictingStateDir { alias, .. } => {
                    // Both env names set with different values: name the
                    // alias value (the message itself quotes both).
                    alias.to_string_lossy().into_owned()
                }
                crate::paths::PathError::NoStateDir => {
                    format!("<default via {}>", crate::paths::STATE_DIR_ENV)
                }
            };
            RegistryError::Io {
                name: "<state-dir>".to_string(),
                path,
                source: std::io::Error::other(e.to_string()),
            }
        })
    }

    /// Run `work` on the store writer and wait for its commit (story 21-1).
    fn write<R: Send + 'static>(
        &self,
        work: impl FnOnce(&SqliteStore) -> Result<R, StoreError> + Send + 'static,
    ) -> Result<R, StoreError> {
        self.writer.call(move |ctx| work(ctx.store()))
    }

    /// The store writer, for the supervisor's pipeline and transition jobs.
    /// Commit one event with its outbox row in its own writer job (story
    /// 22-2: an event no other change carries, such as a reveal). The
    /// caller publishes it with the returned append.
    pub(crate) fn commit_event(
        &self,
        event: crate::domain::bus::EngineEvent,
    ) -> Result<crate::ports::OutboxAppend, StoreError> {
        self.writer.call(move |ctx| {
            ctx.store()
                .append_outbox(&event, crate::domain::OUTBOX_MAX_BYTES)
        })
    }

    pub(crate) fn writer(&self) -> &StoreWriter {
        &self.writer
    }

    /// Run one endpoint-binding job in the store writer (story 23-1): the
    /// job commits with its outbox rows and its snapshot publishes; the
    /// returned outcome carries its committed events for the bus. The
    /// legacy root route (the migration rule) is read INSIDE the job so a
    /// `/` prefix refusal cannot race the decision.
    pub(crate) fn run_binding(
        &self,
        op: impl FnOnce(
                &mut crate::domain::runs::bindings::BindingJob<'_, '_>,
                Option<crate::domain::RunId>,
            ) -> Result<
                crate::domain::runs::bindings::BindingOutcome,
                crate::domain::runs::bindings::BindingError,
            > + Send
            + 'static,
    ) -> Result<
        crate::domain::runs::bindings::BindingOutcome,
        crate::domain::runs::bindings::BindingError,
    > {
        use crate::domain::runs::bindings::BindingError;
        let publisher = std::sync::Arc::clone(&self.run_snapshot);
        // A refusal must ROLL BACK (an `update` can refuse after its first
        // write), so the job always fails it as a store error; the typed
        // refusal travels out beside it and replaces it here, so a caller
        // sees `PrefixTaken`, never "backend error: …".
        let refusal: std::sync::Arc<std::sync::Mutex<Option<BindingError>>> =
            std::sync::Arc::default();
        let slot = std::sync::Arc::clone(&refusal);
        let result = self.writer.call(move |ctx| {
            let legacy_root = ctx.store().legacy_run()?;
            let mut job = crate::domain::runs::bindings::BindingJob {
                ctx,
                publisher: &publisher,
            };
            op(&mut job, legacy_root).map_err(|err| match err {
                BindingError::Store(store) => store,
                other => {
                    let message = other.to_string();
                    *slot.lock().expect("binding refusal slot") = Some(other);
                    crate::ports::StoreError::Backend(message)
                }
            })
        });
        result.map_err(|err| {
            refusal
                .lock()
                .expect("binding refusal slot")
                .take()
                .unwrap_or(BindingError::Store(err))
        })
    }

    /// Story 23-1 (cross-process freshness): the reaper tick's foreign-commit
    /// check. `PRAGMA data_version` advances whenever another connection
    /// commits — including this engine's own writer, whose post-commit hooks
    /// already published, so a reload publish is at worst a duplicate. When
    /// it advanced, one writer job re-reads the Runs, the key index and the
    /// bindings and REPLACES the published snapshot (never on the hot path;
    /// ≤ 1 s pickup for a foreign revocation, a foreign binding change or a
    /// foreign Run end). Story 24-4: the reader's counter moves for this
    /// engine's own commits too, so the writer job first reads ITS
    /// connection's counter, which moves only for another connection's
    /// commit: unchanged, nothing is reloaded (a write costs O(1) here, not
    /// a re-read of every open Run — the Run-scale ladder's finding). A
    /// failed reload keeps the last good snapshot serving; the caller
    /// surfaces it. A reload that only met a busy store (another connection
    /// holding the write transaction) is not a failure: the seen version
    /// stays behind so the next tick retries, and nothing is reported —
    /// otherwise a foreign change committed just before a busy tick would
    /// wait for some later, unrelated commit.
    pub(crate) fn poll_foreign_commits(&self) -> Result<(), StoreError> {
        let Ok(version) = self.store.data_version() else {
            return Ok(());
        };
        let mut seen = self.data_version.lock().expect("data version mutex");
        if *seen == version {
            return Ok(());
        }
        let previous = *seen;
        *seen = version;
        drop(seen);
        let publisher = std::sync::Arc::clone(&self.run_snapshot);
        let writer_seen = std::sync::Arc::clone(&self.writer_data_version);
        let reloaded = self.writer.call(move |ctx| {
            let version = ctx.store().data_version()?;
            {
                let mut seen = writer_seen.lock().unwrap_or_else(|p| p.into_inner());
                let foreign = seen.is_none_or(|last| last != version);
                *seen = Some(version);
                if !foreign {
                    return Ok(());
                }
            }
            let entries = crate::domain::runs::ops::open_entries(ctx.store())?;
            let keys = crate::domain::runs::keys::open_keys(ctx.store())?;
            let bindings = crate::domain::runs::bindings::published_table(ctx.store())?;
            ctx.after_commit(move || {
                publisher.publish_reload(entries, keys);
                publisher.publish_bindings(bindings);
            });
            Ok(())
        });
        if let Err(StoreError::Busy { .. }) = reloaded {
            *self.data_version.lock().expect("data version mutex") = previous;
            return Ok(());
        }
        reloaded
    }

    /// The read-only store, for the Run-scale reads ([`RunStore`]).
    pub(crate) fn reader(&self) -> &SqliteStore {
        &self.store
    }

    /// Every transition event recorded for an instance, in commit order
    /// (story 21-1: read from `transition_events`, keyset-paged).
    pub(crate) fn transition_events(
        &self,
        name: &InstanceName,
    ) -> Result<Vec<super::event::TransitionEvent>, RegistryError> {
        let mut events = Vec::new();
        let mut after = 0;
        loop {
            let page = self
                .store
                .transitions_page(name, after, crate::ports::PAGE_MAX)?;
            events.extend(page.items);
            match page.next {
                Some(next) => after = next,
                None => return Ok(events),
            }
        }
    }

    /// Every breach event recorded for an instance, in commit order (story
    /// 21-1: read from `breach_events`, keyset-paged).
    pub(crate) fn breach_events(
        &self,
        name: &InstanceName,
    ) -> Result<Vec<super::event::BudgetBreachEvent>, RegistryError> {
        let mut events = Vec::new();
        let mut after = 0;
        loop {
            let page = self
                .store
                .breaches_page(name, after, crate::ports::PAGE_MAX)?;
            events.extend(page.items);
            match page.next {
                Some(next) => after = next,
                None => return Ok(events),
            }
        }
    }

    /// Take the v12 import notes (empty after the first call).
    pub(crate) fn take_open_notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.open_notes.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// The engine-computed Agent Home path for `name` (path authority helper
    /// for callers that want to display it without a full lookup).
    pub fn agent_home(&self, name: &InstanceName) -> std::path::PathBuf {
        self.paths.agent_home(name)
    }

    /// Register a new Agent Instance under `name` of a native `kind`.
    ///
    /// Convenience wrapper over [`Registry::register_with_adapter`] for the
    /// `--kind <kind>` path: the kind now RESOLVES to a real native adapter
    /// (story 1.3) and its Capability Declaration + Metering Source are validated
    /// before any side effect. An unknown kind is rejected with
    /// [`RegistryError::UnknownAdapterKind`] and nothing is written.
    pub fn register(&self, name: &str, kind: &str) -> Result<AgentInstance, RegistryError> {
        self.register_with_adapter(name, &AdapterRef::Native(kind.to_string()))
    }

    /// Register a new Agent Instance, resolving `reference` to an adapter first.
    ///
    /// On success the instance is in [`LifecycleState::Registered`], its Agent
    /// Home exists with an instance `config.toml` and an `adapter.json` snapshot
    /// of the effective (current-OS) Capability Declaration + Metering Source
    /// (+ manifest path for a manifest adapter, which 1.4 needs to launch), and
    /// its Usage Ledger is empty. Returns the created [`AgentInstance`].
    ///
    /// ## Atomicity ordering (F2 lesson — adapter validation is a pure pre-step)
    ///
    /// 1. Validate the name (rejected here, nothing touched).
    /// 2. **Resolve + validate the adapter** — a pure, side-effect-free step. A
    ///    rejected adapter (unknown kind, missing/invalid manifest, no viable
    ///    Metering Source, no capabilities) returns HERE, before any row or
    ///    directory exists, so a rejection leaves ZERO partial state (AC2/AC4 +
    ///    the F2 orphan-row lesson).
    /// 3. Insert the DB row. The `UNIQUE` constraint detects a duplicate
    ///    atomically, still before any file is created.
    /// 4. Create the Agent Home, write `config.toml`, and write the effective
    ///    declaration snapshot.
    /// 5. If step 4 fails, delete the row and remove any partial directory, then
    ///    surface the error — leaving no orphan row and no half-created home.
    pub fn register_with_adapter(
        &self,
        name: &str,
        reference: &AdapterRef,
    ) -> Result<AgentInstance, RegistryError> {
        match self.register_with_config(name, reference, &[]) {
            Ok((instance, _warnings)) => Ok(instance),
            Err(RegisterError::Registry(err)) => Err(err),
            // Only a config entry can fail this way, and none was passed.
            Err(RegisterError::Config(err)) => Err(RegistryError::Io {
                name: name.to_string(),
                path: String::new(),
                source: std::io::Error::other(err.to_string()),
            }),
        }
    }

    /// [`Registry::register_with_adapter`] plus the instance's first config
    /// entries, as ONE step: either the instance exists with every entry
    /// written, or nothing was registered.
    ///
    /// Each entry is `(key, value)` under the rules of
    /// [`Registry::set_config`]: the same write-time validation, the same
    /// instance-aware `block` refusal (read against the config as it will be,
    /// so the order of the entries does not matter) and the same warn-only
    /// steering, returned beside the instance. Entries are validated before
    /// the row is inserted, and they are part of the `config.toml` the Agent
    /// Home is created with, so no later write can be lost half-way.
    pub fn register_with_config(
        &self,
        name: &str,
        reference: &AdapterRef,
        entries: &[(String, String)],
    ) -> Result<(AgentInstance, Vec<String>), RegisterError> {
        // (1) Validate the name.
        let name = InstanceName::new(name).map_err(|reason| RegistryError::InvalidName {
            name: name.to_string(),
            reason,
        })?;

        // (2) Resolve + validate the adapter FIRST (side-effect-free). Any
        // failure returns before a row or home is created — atomicity is
        // preserved by never starting the write. `?` maps AdapterResolveError
        // into RegistryError via the From impl (naming the section / kind).
        let resolved = adapter::resolve(reference).map_err(RegistryError::from)?;

        // (2b) Validate every config entry and build the instance layer, still
        // before anything is written.
        let mut layer = toml::value::Table::new();
        for (index, (key, value)) in entries.iter().enumerate() {
            config::validate_write(key, value)?;
            // Two entries for one key, or one key inside another: whichever
            // came last would silently replace the other.
            for (earlier, _) in &entries[..index] {
                if let Some(ancestor) = clashing_ancestor(earlier, key) {
                    return Err(ConfigError::WriteShapeConflict {
                        key: if ancestor == key { earlier } else { key }.clone(),
                        conflicting_ancestor: ancestor.to_string(),
                    }
                    .into());
                }
            }
            set_dotted(&mut layer, key, toml::Value::String(value.clone()))?;
        }
        // Read against the config as it will be, and before the write: the
        // rollback below clears the home directory, which may be one an
        // earlier removal kept, so a refusal must never get that far.
        if entries
            .iter()
            .any(|(key, value)| asks_for_block(key, value))
        {
            refuse_block_unless_observed(planned_metering_source(&resolved, &layer))?;
        }

        let home = self.paths.agent_home(&name);
        let now = now_rfc3339();
        let instance = AgentInstance {
            name: name.clone(),
            kind: resolved.kind().to_string(),
            state: LifecycleState::Registered,
            agent_home: home.to_string_lossy().into_owned(),
            created_at: now.clone(),
            updated_at: now,
        };

        // (3) Insert the row. Duplicate -> DuplicateName, nothing on disk yet.
        let row = instance.clone();
        self.write(move |store| store.create_instance(&row))
            .map_err(|e| match e {
                StoreError::DuplicateName { name } => RegistryError::DuplicateName { name },
                other => RegistryError::Store(other),
            })?;

        // (4) Create the Agent Home + config + adapter snapshot; (5) roll back
        // on failure.
        if let Err(io_err) = self.materialize_home(&name, &resolved, layer) {
            // Rollback: remove the row first (restoring atomicity), then any
            // partial directory. The row delete is the load-bearing step — if
            // it fails we would leak an orphan `registered` row with no home,
            // breaking the atomicity contract, so we surface that distinctly
            // (naming the orphaned row + remediation, NFR-1). The partial
            // directory cleanup is best-effort.
            let rollback_name = name.clone();
            if let Err(rollback_err) =
                self.write(move |store| store.delete_instance(&rollback_name))
            {
                let _ = std::fs::remove_dir_all(&home);
                return Err(RegistryError::RegisterOrphanRow {
                    name: name.as_str().to_string(),
                    home_error: io_err.to_string(),
                    rollback_error: rollback_err.to_string(),
                }
                .into());
            }
            let _ = std::fs::remove_dir_all(&home);
            return Err(io_err.into());
        }

        let mut warnings: Vec<String> = entries
            .iter()
            .flat_map(|(key, value)| self.secret_flag_steering(&name, key, value))
            .collect();
        // Once, however many limits were given.
        warnings.extend(
            entries
                .iter()
                .find_map(|(key, _)| self.unmetered_limit_steering(&name, key)),
        );
        Ok((instance, warnings))
    }

    /// The effective (current-OS) Capability Declaration for a registered
    /// instance, read back from its Agent Home snapshot (AC1 "visible for the
    /// instance"). `kt agent show` renders this.
    ///
    /// Returns [`RegistryError::NotFound`] if the instance is not registered, or
    /// [`RegistryError::Io`] if the snapshot is missing/unreadable (a corrupt
    /// home). The snapshot stores the FULL per-OS declaration; the effective view
    /// is projected onto [`OsId::current`] HERE, at read time (F3), so a home
    /// registered on one OS still projects correctly when read on another.
    pub fn effective_capabilities(
        &self,
        name: &str,
    ) -> Result<EffectiveCapabilities, RegistryError> {
        let name = InstanceName::new(name).map_err(|reason| RegistryError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        // Confirm the instance exists (distinguish NotFound from a read error).
        let _instance = self
            .store
            .get_instance(&name)?
            .ok_or_else(|| RegistryError::NotFound {
                name: name.as_str().to_string(),
            })?;

        let snapshot = self.read_adapter_snapshot(&name)?;
        // Project onto the OS actually running now (not the registering OS).
        Ok(snapshot.declaration.effective(OsId::current()))
    }

    /// Read + parse an instance's adapter snapshot from its Agent Home.
    ///
    /// Maps a missing/unreadable file or corrupt JSON to [`RegistryError::Io`]
    /// naming the snapshot path (never panics on a corrupt home).
    fn read_adapter_snapshot(&self, name: &InstanceName) -> Result<AdapterSnapshot, RegistryError> {
        let snapshot_path = self.adapter_snapshot_path(name);
        let text = std::fs::read_to_string(&snapshot_path).map_err(|source| RegistryError::Io {
            name: name.as_str().to_string(),
            path: snapshot_path.to_string_lossy().into_owned(),
            source,
        })?;
        serde_json::from_str(&text).map_err(|e| RegistryError::Io {
            name: name.as_str().to_string(),
            path: snapshot_path.to_string_lossy().into_owned(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
        })
    }

    /// Absolute path to an instance's adapter snapshot file inside its home.
    fn adapter_snapshot_path(&self, name: &InstanceName) -> std::path::PathBuf {
        self.paths.agent_home(name).join(ADAPTER_SNAPSHOT_FILE)
    }

    /// Create the Agent Home directory, write the instance `config.toml`, and
    /// write the adapter snapshot (`adapter.json`).
    ///
    /// `[ASSUMPTION]` the filenames `config.toml` / `adapter.json` and a minimal
    /// instance-level config body. Full layered config resolution is Epic 2;
    /// here we persist the instance layer plus the effective declaration so
    /// "the effective Capability Declaration is visible for the instance" (AC1)
    /// holds. Writing the snapshot inside `materialize_home` keeps it covered by
    /// the same registration rollback (AD-6 atomicity).
    fn materialize_home(
        &self,
        name: &InstanceName,
        resolved: &ResolvedAdapter,
        layer: toml::value::Table,
    ) -> Result<(), RegistryError> {
        let home = self.paths.agent_home(name);
        ensure_dir(&home, name.as_str())?;
        let config_path = self.paths.instance_config(name);
        // Minimal instance-level TOML (AD-9: TOML at every layer). Kept tiny;
        // Epic 2 owns the real config schema and layering.
        let mut body = format!(
            "# Hekma Agent Instance config (instance layer).\n\
             # Managed by the engine; edit with care.\n\
             name = \"{name}\"\n",
            name = name.as_str(),
        );
        // The entries given at registration. `name` is the engine's own key
        // and no valid entry can spell it, so the two never collide.
        if !layer.is_empty() {
            let entries = toml::to_string_pretty(&layer).map_err(|e| RegistryError::Io {
                name: name.as_str().to_string(),
                path: config_path.to_string_lossy().into_owned(),
                source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
            })?;
            body.push_str(&entries);
        }
        // ATOMIC (story 11-2 review-1, AI-24 family): this is the SAME instance
        // `config.toml` the `set_config` write persists, so it gets the same
        // temp-file + rename treatment — a crash mid-registration cannot leave
        // a truncated config.toml behind. The error mapping is unchanged
        // (RegistryError::Io naming the path); a failure here is covered by the
        // registration rollback below (row delete + home removal), which also
        // sweeps any residue the helper's own best-effort cleanup could miss.
        crate::paths::write_atomically(&config_path, body.as_bytes()).map_err(|source| {
            RegistryError::Io {
                name: name.as_str().to_string(),
                path: config_path.to_string_lossy().into_owned(),
                source,
            }
        })?;

        // Persist the FULL per-OS declaration + metering source (+ manifest path
        // for a manifest adapter). The effective (current-OS) view is projected
        // at read time (F3), so the snapshot stays OS-portable. JSON keeps the
        // engine free of a `toml` dependency (AD-3: only adapter-api owns TOML).
        let snapshot = AdapterSnapshot {
            kind: resolved.kind().to_string(),
            metering_source: resolved.metering_source().as_str().to_string(),
            manifest_path: resolved
                .manifest_path()
                .map(|p| p.to_string_lossy().into_owned()),
            declaration: resolved.declaration().clone(),
            // Snapshot the resolved launch (captured from the same manifest parse
            // as the declaration) so the start path uses it instead of re-reading
            // the manifest. Persisted through the `LaunchSnapshot` DTO (the live
            // `StartLaunch` is non-`Serialize`, AD-10). `None` for a native adapter.
            launch: resolved.launch().map(LaunchSnapshot::from),
        };
        let snapshot_path = self.adapter_snapshot_path(name);
        let json = serde_json::to_string_pretty(&snapshot).map_err(|e| RegistryError::Io {
            name: name.as_str().to_string(),
            path: snapshot_path.to_string_lossy().into_owned(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()),
        })?;
        std::fs::write(&snapshot_path, json).map_err(|source| RegistryError::Io {
            name: name.as_str().to_string(),
            path: snapshot_path.to_string_lossy().into_owned(),
            source,
        })?;
        Ok(())
    }

    /// Remove an Agent Instance, honoring the retain/delete disposition (AC4)
    /// and the running-guard (AC5).
    ///
    /// ## Running-guard (AC5) + process teardown (AI-11)
    ///
    /// This method is the RECORD + Agent-Home half of remove: it validates the
    /// state-machine guard — if the stored Lifecycle State is `running` and
    /// `force` is false, it returns [`RegistryError::RunningRequiresForce`] — then
    /// deletes the row (FK-cascading the write-ahead spawn record) and, for
    /// `Delete`, the Agent Home. It does NOT touch live processes: stopping a
    /// live/adopted instance's process BEFORE the row is deleted (so `remove` never
    /// leaves an unsupervised orphan — the AI-11 invariant, for both plain and
    /// `--force` remove) is the caller's job and lives in [`Engine::remove`], which
    /// holds the supervisor's in-memory handle map. Tests that exercise the guard
    /// here still seed a `running`/`paused` row directly via the store (no live
    /// process needed) — the guard is pure state-machine validation.
    ///
    /// ## Removal ordering
    ///
    /// Delete the DB row first; then, for [`RemoveDisposition::Delete`], remove
    /// the Agent Home tree. If the tree removal fails after the row is gone,
    /// return [`RegistryError::RemoveLeftoverHome`] naming the leftover path
    /// (NFR-1) rather than reporting silent success.
    pub fn remove(
        &self,
        name: &str,
        disposition: RemoveDisposition,
        force: bool,
    ) -> Result<(), RegistryError> {
        let name = self.remove_row(name, force)?;
        if disposition == RemoveDisposition::Delete {
            delete_home(&self.paths, &name)?;
        }
        Ok(())
    }

    /// AD-18 Step 3: the store half of [`Registry::remove`] — validate the
    /// name, apply the running-guard, and delete the row (its credentials
    /// cascade). Returns the validated name for [`delete_home`], which the
    /// engine runs after the registry lock drops.
    pub(crate) fn remove_row(
        &self,
        name: &str,
        force: bool,
    ) -> Result<InstanceName, RegistryError> {
        // Validate the name shape so a malformed name yields InvalidName rather
        // than a confusing NotFound.
        let name = InstanceName::new(name).map_err(|reason| RegistryError::InvalidName {
            name: name.to_string(),
            reason,
        })?;

        // Look up the instance (also gives us its Lifecycle State for the guard).
        let instance = self
            .store
            .get_instance(&name)?
            .ok_or_else(|| RegistryError::NotFound {
                name: name.as_str().to_string(),
            })?;

        // Running-guard (AC5): refuse a running instance unless --force.
        if !force && !instance.state.is_removable_without_force() {
            return Err(RegistryError::RunningRequiresForce {
                name: name.as_str().to_string(),
            });
        }

        // Always delete the row first. Story 22-1: its Runs' credential rows
        // go with it (the foreign keys cascade), so their keys leave the
        // published key index in the same commit — a removed instance's key
        // is never honoured by a snapshot-only reader.
        let row = name.clone();
        let publisher = std::sync::Arc::clone(&self.run_snapshot);
        self.writer.call(move |ctx| {
            use crate::ports::RunRecords as _;
            let store = ctx.store();
            let mut gone = Vec::new();
            for key in store.active_key_rows()? {
                let owner = store.run_record(&key.run_id)?.and_then(|run| run.instance);
                if owner.as_deref() == Some(row.as_str()) {
                    gone.push(crate::domain::runs::snapshot::KeyChange::Remove(key.hash));
                }
            }
            store.delete_instance(&row)?;
            ctx.after_commit(move || publisher.publish_changes(Vec::new(), gone));
            Ok(())
        })?;
        self.invalidate_instance_caches(&name);
        Ok(name)
    }

    fn invalidate_instance_caches(&self, name: &InstanceName) {
        self.config_cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(name);
        self.metering_source_cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(name);
    }

    fn file_stamp(path: &std::path::Path) -> Option<(std::time::SystemTime, u64)> {
        let meta = std::fs::metadata(path).ok()?;
        let modified = meta.modified().ok()?;
        Some((modified, meta.len()))
    }

    /// Bulk-read cumulative rollups for every instance in 1 query (Phase 3B).
    pub(crate) fn all_instance_rollups(
        &self,
    ) -> Result<Option<std::collections::HashMap<InstanceName, crate::ports::Rollup>>, RegistryError>
    {
        use crate::ports::RunStore as _;
        Ok(self.store.all_instance_rollups()?)
    }

    /// Bulk-read per-Run rollups for a batch of Run ids in 1 query (Phase 3B).
    pub(crate) fn run_rollups_batch(
        &self,
        run_ids: &[RunId],
    ) -> Result<Option<std::collections::HashMap<RunId, crate::ports::Rollup>>, RegistryError> {
        use crate::ports::RunStore as _;
        Ok(self.store.run_rollups_batch(run_ids)?)
    }

    /// List the whole Fleet, ordered by name (delegates to the store).
    pub fn list(&self) -> Result<Vec<AgentInstance>, RegistryError> {
        Ok(self.store.list_instances()?)
    }

    // ---- Memory Backing attachments (story 5-1, spine AD-11) ----
    //
    // The registry owns BOTH halves of a memory attach — path authority (the
    // managed directory inside the Agent Home) and the SQLite state — so the
    // operation lives here, not on the supervisor. Ordering copies `remove`'s
    // discipline: validate the name → look up (→ NotFound) → STATE GUARD → only
    // then any side effect. Attach/detach are NOT lifecycle verbs and are never
    // added to the transition table (AD-15) — the guard is pure persisted-state
    // validation with no live process required (DC-3), and there is deliberately
    // NO force escape: AD-11 forbids hot-swap outright.

    /// Attach a Memory Backing of `kind` to the named instance (story 5-1,
    /// AC1/AC3). Permitted ONLY from a TERMINAL persisted state
    /// (`registered`/`stopped`/`failed`); every non-terminal state is refused
    /// ([`RegistryError::MemoryBackingHotSwap`] — no `--force`, AD-11).
    ///
    /// Side effects, in order, AFTER every fallible pre-check passes:
    /// 1. (story 15-6) the ATTACHMENT ROW, committed by the transactional
    ///    store call below (guard + conflict/idempotence check + write in
    ///    ONE transaction);
    /// 2. for [`MemoryBackingKind::Filesystem`] — create the managed
    ///    directory (`<Agent Home>/memory`, one idempotent `create_dir_all`,
    ///    no recursion).
    ///
    /// Story 15-6 (cross-process atomicity): the AUTHORITATIVE terminal-state
    /// guard, the kind-conflict/idempotence check, and the row write run
    /// inside ONE `BEGIN IMMEDIATE` transaction on the shared SQLite store
    /// (`StateStore::attach_memory_backing_txn`) — a second CLI Engine on the
    /// same state root can no longer land a lifecycle transition inside the
    /// guard→write gap (the forbidden hot-swap window). The in-process mutex
    /// discipline is unchanged (registry-lock-only, AD-17).
    ///
    /// Ordering note (review round 1): the row commits BEFORE the directory
    /// is created (the guard must precede ANY side effect, and the
    /// authoritative guard lives in the txn). Both failure residues are
    /// inert and self-healing, and neither is ever silently erased: a
    /// committed row whose directory creation failed surfaces
    /// [`RegistryError::MemoryBackingRowCommittedDirFailed`] — naming the
    /// committed state, the directory problem, and the start-path self-heal —
    /// and the start path re-ensures the directory on every start (no
    /// rollback ever deletes operator-shaped data). The symlink REFUSAL
    /// (pure read, no side effect) still fires BEFORE the txn, so a
    /// symlinked managed path refuses with NO row written.
    ///
    /// Idempotence (A-6): re-attaching the SAME kind is an idempotent success
    /// (the row's original timestamp stands; the directory is self-healed if a
    /// hand-delete removed it). Attaching a DIFFERENT kind over an existing one
    /// is rejected ([`RegistryError::MemoryBackingKindConflict`]) — detach first.
    ///
    /// Returns the engine-computed managed directory path (path authority): `kt`
    /// displays it but never constructs it (DC-1). For a non-`filesystem` kind
    /// the path is returned uncreated (only `filesystem` materializes it).
    pub fn attach_memory(
        &self,
        name: &str,
        kind: MemoryBackingKind,
    ) -> Result<std::path::PathBuf, RegistryError> {
        // (1) Validate the name shape so a malformed name yields InvalidName
        // rather than a confusing NotFound.
        let name = InstanceName::new(name).map_err(|reason| RegistryError::InvalidName {
            name: name.to_string(),
            reason,
        })?;

        // (2) Look up the instance (→ NotFound when unregistered).
        let instance = self.lookup(&name)?;

        // (3) State guard PRE-CHECK (pure persisted-state read): refuses the
        // common non-terminal case with NO side effect at all. The
        // AUTHORITATIVE guard re-runs INSIDE the transaction below, so this
        // read cannot be raced past (story 15-6).
        ensure_terminal_for_memory_backing(&name, &instance.state)?;

        let dir = self.paths.agent_memory_dir(&name);

        // (3b) Symlink refusal — a pure read, still BEFORE any write, so a
        // planted symlink refuses with NO row committed (mirrors the
        // start-path refusal; a symlink appearing between here and the txn is
        // re-refused by the post-commit ensure below).
        if kind == MemoryBackingKind::Filesystem {
            refuse_symlinked_memory_dir(&dir, name.as_str())?;
        }

        // (4) THE TRANSACTION: guard + conflict/idempotence + row write in
        // one BEGIN IMMEDIATE (story 15-6). Every refusal inside rolls back
        // with the row byte-unchanged.
        let row = name.clone();
        self.write(move |store| {
            store.attach_memory_backing_txn(&row, kind, TERMINAL_MEMORY_BACKING_STATES)
        })
        .map_err(memory_store_error)?;

        // (5) The managed directory, created only after the row commits
        // (idempotent + self-healing; the symlink refusal re-fires here for
        // anything planted mid-flight). A failure HERE is a post-commit
        // partial failure, surfaced honestly (review round 1): the row IS
        // committed, so the error names that state, the directory problem,
        // and the start-path self-heal instead of letting a bare I/O error
        // read as "the attach failed".
        if kind == MemoryBackingKind::Filesystem {
            ensure_managed_memory_dir(&dir, name.as_str()).map_err(|err| {
                RegistryError::MemoryBackingRowCommittedDirFailed {
                    name: name.as_str().to_string(),
                    path: dir.to_string_lossy().into_owned(),
                    detail: err.to_string(),
                }
            })?;
        }
        Ok(dir)
    }

    /// Detach the named instance's Memory Backing (story 5-1, AC3/DC-7). Same
    /// validate → look up → terminal-guard order as [`Registry::attach_memory`].
    ///
    /// METADATA ONLY (A-4): this clears the attachment row and NOTHING else —
    /// the managed directory and its contents REMAIN on disk. Rationale: (a) it
    /// is operator data — silent deletion is a surprise a supervisor must never
    /// spring; (b) it avoids adding a second unbounded tree removal under the
    /// engine locks (AD-17); (c) it matches `kt agent remove`'s shipped default
    /// where retention is the default and deletion is opt-in. A future
    /// `detach --delete` is a deliberate deferral, not an oversight. Re-attaching
    /// later re-adopts the existing contents. Detaching when nothing is
    /// attached is a successful no-op.
    ///
    /// Story 15-6: the terminal-state guard and the row clear run inside ONE
    /// `BEGIN IMMEDIATE` transaction
    /// ([`StateStore::detach_memory_backing_txn`]) — same cross-process
    /// closure as [`Registry::attach_memory`]; the registry-side guard above
    /// it stays as the no-side-effect pre-check.
    pub fn detach_memory(&self, name: &str) -> Result<(), RegistryError> {
        let name = InstanceName::new(name).map_err(|reason| RegistryError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        let instance = self.lookup(&name)?;
        ensure_terminal_for_memory_backing(&name, &instance.state)?;
        let row = name.clone();
        self.write(move |store| {
            store.detach_memory_backing_txn(&row, TERMINAL_MEMORY_BACKING_STATES)
        })
        .map_err(memory_store_error)?;
        Ok(())
    }

    /// Read the instance's Memory Backing through the public API (story 5-1,
    /// Task 4.5): `None` when nothing is attached; otherwise the kind, the
    /// engine-computed managed directory, the DC-10 delivery fact — whether
    /// the adapter's declared `[config]` mapping targets the reserved key, i.e.
    /// whether the injected path will actually reach the agent (Q-1 honesty
    /// rule) — and story 5-2's typed guarantee level. Shaped for reuse by
    /// future status surfaces.
    ///
    /// Computing the delivery fact resolves the adapter's declared mapping (from
    /// the persisted snapshot facts — no manifest re-parse beyond what the start
    /// path itself does). A corrupt/unreadable home surfaces as
    /// [`RegistryError::Io`], exactly like every other snapshot read.
    ///
    /// For a NON-`filesystem` kind nothing is ever delivered at start, so the
    /// resolution is SKIPPED and `declared` reads `false` honestly: not "the
    /// adapter declined", but "no delivery is offered to decline" (story 5-2,
    /// DC-2 — `declared` must never read as a promise for a native backing).
    pub fn memory_status(&self, name: &str) -> Result<Option<MemoryBackingStatus>, RegistryError> {
        let name = InstanceName::new(name).map_err(|reason| RegistryError::InvalidName {
            name: name.to_string(),
            reason,
        })?;
        // Confirm existence FIRST so an unknown instance is NotFound, not None
        // (None honestly means "exists, nothing attached").
        self.lookup(&name)?;
        let Some(backing) = self.store.get_memory_backing(&name)? else {
            return Ok(None);
        };

        let dir = self.paths.agent_memory_dir(&name);
        let declared = if backing.kind == MemoryBackingKind::Filesystem {
            self.memory_key_declared(&name)?
        } else {
            false
        };
        Ok(Some(MemoryBackingStatus {
            kind: backing.kind,
            dir,
            declared,
            guarantee: GuaranteeLevel::for_kind(backing.kind),
        }))
    }

    /// Whether the instance's adapter declares a `[config]` target for the
    /// reserved memory key (the DC-10 fact, shared by [`Registry::memory_status`]
    /// here and by the supervisor's start-time notice).
    fn memory_key_declared(&self, name: &InstanceName) -> Result<bool, RegistryError> {
        let (kind, manifest_path, _) = self.adapter_launch_facts(name)?;
        let mapping =
            adapter::resolve_config_mapping(&kind, manifest_path.as_deref()).map_err(|e| {
                RegistryError::Io {
                    name: name.as_str().to_string(),
                    path: manifest_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_else(|| format!("<native adapter '{kind}'>")),
                    source: std::io::Error::other(e.to_string()),
                }
            })?;
        Ok(mapping.target(super::config::MEMORY_DIR_KEY).is_some())
    }

    // ---- Supervisor collaboration surface (story 1.4; crate-internal) ----
    //
    // The lifecycle supervisor drives transitions through these; they stay
    // `pub(crate)` so the public Embedding Interface is only the Engine facade,
    // not the raw store. All speak domain types (AD-1).

    /// Look up an instance, mapping absence to [`RegistryError::NotFound`].
    pub(crate) fn lookup(&self, name: &InstanceName) -> Result<AgentInstance, RegistryError> {
        self.store
            .get_instance(name)?
            .ok_or_else(|| RegistryError::NotFound {
                name: name.as_str().to_string(),
            })
    }

    /// Persist a Lifecycle State change (supervisor transition). Bumps
    /// `updated_at` in the store.
    #[cfg(test)]
    pub(crate) fn set_state(
        &self,
        name: &InstanceName,
        state: LifecycleState,
    ) -> Result<(), RegistryError> {
        let row = name.clone();
        self.write(move |store| store.set_state(&row, state))?;
        Ok(())
    }

    /// The persisted adapter facts the supervisor needs to launch an instance:
    /// its kind, (for a manifest adapter) the manifest path 1-3 recorded, and the
    /// `start` launch (exec + args + env) SNAPSHOTTED at registration.
    ///
    /// The snapshotted launch is the supervisor's PRIMARY start-spec source —
    /// using it removes the fragile start-time manifest re-read (a hosted-runner
    /// filesystem quirk returned empty `args` on re-read, so the agent spawned
    /// with no args). It is `None` for an inert native adapter (`mock` — no
    /// launch command) OR a snapshot written before the launch was persisted;
    /// in that case the supervisor falls back to
    /// [`crate::adapter::resolve_start_launch`] using the kind + manifest path
    /// (which resolves a launchable native builtin's code-declared launch since
    /// story 6-2, keeps erroring `NativeHasNoLaunch` for inert natives like
    /// `mock`, re-reads the manifest for a legacy snapshot, and RE-NEGOTIATES
    /// the contract version on that re-read — retro #161 — so a manifest
    /// drifted to a foreign major after registration fails the start).
    pub(crate) fn adapter_launch_facts(
        &self,
        name: &InstanceName,
    ) -> Result<(String, Option<std::path::PathBuf>, Option<StartLaunch>), RegistryError> {
        let snapshot = self.read_adapter_snapshot(name)?;
        let manifest_path = snapshot.manifest_path.map(std::path::PathBuf::from);
        // Convert the persisted DTO back into the live `StartLaunch` the start path
        // consumes (so `apply_config_mapping` still runs on a `StartLaunch`).
        Ok((
            snapshot.kind,
            manifest_path,
            snapshot.launch.map(StartLaunch::from),
        ))
    }

    /// The instance's declared Metering Source as its wire string (story 3-1, AD-7):
    /// read from the persisted adapter snapshot (`self-reported` / `engine-observed`).
    /// The supervisor stamps this on every ingested `UsageEvent` during the Run, and
    /// the Fleet read surfaces it (AC-C). A corrupt/missing snapshot surfaces the same
    /// [`RegistryError::Io`] as the other snapshot reads.
    pub(crate) fn metering_source(&self, name: &InstanceName) -> Result<String, RegistryError> {
        let path = self.adapter_snapshot_path(name);
        let stamp = Self::file_stamp(&path);
        if let Some(cached) = self
            .metering_source_cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(name)
            .filter(|(s, _)| *s == stamp && stamp.is_some())
            .map(|(_, src)| src.clone())
        {
            return Ok(cached);
        }
        let source = self.read_adapter_snapshot(name)?.metering_source;
        if stamp.is_some() {
            self.metering_source_cache
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(name.clone(), (stamp, source.clone()));
        }
        Ok(source)
    }

    /// Resolve ONE secret name fail-closed (story 22-2, the custody start
    /// path): the same env-then-file resolver [`Self::resolve_secrets`]
    /// composes, for the provider key alone — the value validates the start
    /// and seeds the custody cache; it never reaches the adapter mapping.
    pub(crate) fn require_secret(
        &self,
        name: &str,
    ) -> Result<SecretString, crate::ports::SecretError> {
        CompositeSecretResolver::env_then_file(self.paths.secrets_file()).require(name)
    }

    /// The pinning declared beside a secret in the secrets file
    /// (`[custody.NAME]`, story 22-2): `None` when nothing is declared (the
    /// built-in provider table supplies defaults).
    pub(crate) fn custody_pin(
        &self,
        name: &str,
    ) -> Result<Option<crate::domain::custody::CustodyPin>, crate::ports::SecretError> {
        CompositeSecretResolver::env_then_file(self.paths.secrets_file()).custody_pin(name)
    }

    /// A Run's stored custody row (story 22-2): the relaunch freeze check.
    pub(crate) fn run_custody(
        &self,
        run_id: &RunId,
    ) -> Result<Option<crate::ports::RunCustodyRow>, RegistryError> {
        use crate::ports::RunRecords;
        Ok(self.store.run_custody(run_id)?)
    }

    /// The engine's secrets-file path (the custody cache's resolver).
    pub(crate) fn secrets_file(&self) -> std::path::PathBuf {
        self.paths.secrets_file()
    }

    /// The effective (current-OS) [`SupportLevel`] for `capability` on an
    /// instance (story 1-5, AC5). Reads the persisted [`AdapterSnapshot`]'s FULL
    /// per-OS declaration and projects it onto [`OsId::current`] at READ time (the
    /// F3 mechanism `effective_capabilities` uses) — it does NOT re-parse the
    /// manifest or re-resolve the adapter, and it does NOT freeze a level at
    /// register time. This is THE read the supervisor uses to pick the pause
    /// dispatch level. An absent declaration for the current OS projects to
    /// [`SupportLevel::Unsupported`] — the honest default (a manifest that omits
    /// pause for this OS correctly fails fast).
    pub(crate) fn effective_support(
        &self,
        name: &InstanceName,
        capability: Capability,
    ) -> Result<SupportLevel, RegistryError> {
        let snapshot = self.read_adapter_snapshot(name)?;
        Ok(snapshot.declaration.support(capability, OsId::current()))
    }

    // ---- Write-ahead spawn records + restart policy (story 1-6, AD-5/AD-6) ----
    //
    // Thin `pub(crate)` pass-throughs to the store's spawn-record methods (same
    // pattern as `set_state` → `store.set_state`). Each store call is one
    // transaction (AD-6). The supervisor commits the record BEFORE declaring an
    // instance supervised, clears it on a clean stop, and reads every record on
    // engine start to reconcile orphans.

    /// Commit a write-ahead spawn record (AD-5) — one transaction. Called by the
    /// supervisor between `spawn` and declaring the instance `running`.
    #[cfg(test)]
    pub(crate) fn write_spawn_record(&self, record: &SpawnRecord) -> Result<(), RegistryError> {
        let record = record.clone();
        self.write(move |store| store.upsert_spawn_record(&record))?;
        Ok(())
    }

    /// Clear an instance's write-ahead spawn record (a clean stop, so it is not
    /// later adopted/failed as an orphan). Idempotent.
    /// Commit a fresh spawn's write-ahead record AND bump the instance's
    /// launch generation in one writer job (story 21-1): the generation names
    /// this launch in every usage row's dedup key. Returns the new generation.
    pub(crate) fn write_spawn_record_new_launch(
        &self,
        record: &SpawnRecord,
        run: crate::domain::runs::ops::SupervisedRun,
        credentials: Option<crate::domain::runs::ops::LaunchCredentials>,
    ) -> Result<(u64, Vec<crate::domain::runs::ops::CommittedRunEvent>), RegistryError> {
        // Story 21-2: the Run is created (fresh start) or kept (relaunch) in
        // the same job as the record, so the durable Run identity and the
        // process record commit together.
        let record = record.clone();
        let publisher = std::sync::Arc::clone(&self.run_snapshot);
        Ok(self.writer.call(move |ctx| {
            ctx.store().upsert_spawn_record(&record)?;
            let generation = ctx.store().bump_launch_generation(&record.name)?;
            let at = crate::time::now_rfc3339();
            let mut changes = crate::domain::runs::ops::ensure_supervised(ctx.store(), &run, &at)?;
            // Story 22-1: the launch's Run Key commits with its record and
            // its new generation, published with the Run entry.
            if let Some(credentials) = credentials {
                changes.extend(crate::domain::runs::ops::issue_launch(
                    ctx.store(),
                    &run.run_id,
                    generation,
                    credentials,
                    &at,
                )?);
            }
            let events = crate::domain::runs::ops::commit(ctx, &publisher, changes)?;
            Ok((generation, events))
        })?)
    }

    /// Create or keep an instance's supervised Run outside a spawn (story
    /// 21-2): adoption keeps the Run and re-syncs its depth and labels.
    pub(crate) fn ensure_supervised_run(
        &self,
        run: crate::domain::runs::ops::SupervisedRun,
    ) -> Result<Vec<crate::domain::runs::ops::CommittedRunEvent>, RegistryError> {
        let publisher = std::sync::Arc::clone(&self.run_snapshot);
        Ok(self.writer.call(move |ctx| {
            let changes = crate::domain::runs::ops::ensure_supervised(
                ctx.store(),
                &run,
                &crate::time::now_rfc3339(),
            )?;
            crate::domain::runs::ops::commit(ctx, &publisher, changes)
        })?)
    }

    /// The instance's current launch generation (0 before its first launch).
    /// Since story 23-1 only spawn and a Restart Policy relaunch bump it
    /// (inside the spawn-record job); adoption does not.
    pub(crate) fn launch_generation(&self, name: &InstanceName) -> Result<u64, RegistryError> {
        Ok(self.store.launch_generation(name)?)
    }

    pub(crate) fn clear_spawn_record(&self, name: &InstanceName) -> Result<(), RegistryError> {
        let row = name.clone();
        self.write(move |store| store.clear_spawn_record(&row))?;
        Ok(())
    }

    /// Persist the established ACP session id onto the instance's spawn record
    /// (story 14-2, D4) — the start path's post-handshake write. Fails when no
    /// record row exists (the caller surfaces it).
    pub(crate) fn set_acp_session_id(
        &self,
        name: &InstanceName,
        session_id: Option<&str>,
    ) -> Result<(), RegistryError> {
        let row = name.clone();
        let session_id = session_id.map(str::to_string);
        self.write(move |store| store.set_acp_session_id(&row, session_id.as_deref()))?;
        Ok(())
    }

    /// Persist the current [`RunId`] onto the instance's spawn record (story
    /// 15-2) — the adoption path's back-compat write for a pre-v9 record.
    /// The write is a compare-and-set on the `fingerprint` the caller read
    /// the record under (a concurrent stop→start's fresh Run id is never
    /// stomped). Fails when no record row exists (the caller surfaces it).
    pub(crate) fn set_spawn_run_id(
        &self,
        name: &InstanceName,
        run_id: &crate::domain::RunId,
        fingerprint: &crate::ports::ProcessFingerprint,
    ) -> Result<(), RegistryError> {
        let (row, run_id, fingerprint) = (name.clone(), run_id.clone(), *fingerprint);
        self.write(move |store| store.set_spawn_run_id(&row, &run_id, &fingerprint))?;
        Ok(())
    }

    /// Take the ADOPTION LEASE on an instance's spawn record (schema v11,
    /// issue #328) — a compare-and-set guarded by the lease value the caller
    /// read, arbitrating the concurrent-open race over a dead-owner record.
    /// `Ok(false)` = another engine adopted it (or the record is gone): the
    /// caller must SKIP the record, holding no handle. See
    /// [`crate::ports::StateStore::try_acquire_adoption_lease`].
    pub(crate) fn try_acquire_adoption_lease(
        &self,
        name: &InstanceName,
        expected: Option<crate::ports::ProcessFingerprint>,
        leaseholder: crate::ports::ProcessFingerprint,
    ) -> Result<bool, RegistryError> {
        let row = name.clone();
        Ok(self.write(move |store| store.try_acquire_adoption_lease(&row, expected, leaseholder))?)
    }

    /// Settle the write-ahead spawn record (story 14-2): clear it while
    /// RETAINING an established acp session id on a pid-0 seed row, so the
    /// next start can offer it back via `session/load`. Returns whether an id
    /// was retained. Idempotent.
    pub(crate) fn settle_spawn_record(&self, name: &InstanceName) -> Result<bool, RegistryError> {
        let row = name.clone();
        Ok(self.write(move |store| store.settle_spawn_record(&row))?)
    }

    /// Story 24-3: the recorded data-path owner and its Handoff Mode.
    pub(crate) fn host_posture(
        &self,
    ) -> Result<Option<crate::store::host_sqlite::HostPostureRow>, RegistryError> {
        Ok(self.store.host_posture()?)
    }

    /// Story 24-3: record this engine as the data-path owner, with its mode.
    pub(crate) fn record_host_posture(
        &self,
        row: crate::store::host_sqlite::HostPostureRow,
    ) -> Result<(), RegistryError> {
        self.write(move |store| store.put_host_posture(&row))?;
        Ok(())
    }

    /// Story 24-2: clear the supervising owner on an instance's spawn record
    /// (its process was released to its Shim), and the adoption lease when
    /// it names `releaser` (this engine), so the next engine adopts it at
    /// once — even while this engine is still alive (an in-place upgrade's
    /// successor opens before it exits). An engine that ADOPTED the process
    /// holds it through the lease, not the owner: clearing only the owner
    /// left the lease naming this live engine, and the successor skipped the
    /// record. A lease naming another engine is kept. One writer job.
    pub(crate) fn release_spawn_owner(
        &self,
        name: &InstanceName,
        releaser: Option<crate::ports::ProcessFingerprint>,
    ) -> Result<(), RegistryError> {
        let name = name.clone();
        self.write(move |store| store.release_spawn_hold(&name, releaser, true))?;
        Ok(())
    }

    /// Give back an adoption lease this engine stamped but could not use
    /// (its Shim stayed busy): the owner is untouched, and a lease that no
    /// longer names `holder` is kept.
    pub(crate) fn give_back_adoption_lease(
        &self,
        name: &InstanceName,
        holder: crate::ports::ProcessFingerprint,
    ) -> Result<(), RegistryError> {
        let name = name.clone();
        self.write(move |store| store.release_spawn_hold(&name, Some(holder), false))?;
        Ok(())
    }

    /// Read an instance's write-ahead spawn record, or `None` if absent.
    pub(crate) fn spawn_record(
        &self,
        name: &InstanceName,
    ) -> Result<Option<SpawnRecord>, RegistryError> {
        Ok(self.store.get_spawn_record(name)?)
    }

    /// List every write-ahead spawn record (the orphan-reconcile input on engine
    /// start).
    pub(crate) fn list_spawn_records(&self) -> Result<Vec<SpawnRecord>, RegistryError> {
        Ok(self.store.list_spawn_records()?)
    }

    /// Persist a new restart count + last-known cause for an instance (a restart
    /// bump or a reset) — one transaction. No-op if the instance has no record.
    pub(crate) fn set_restart_count(
        &self,
        name: &InstanceName,
        restart_count: u32,
        last_known_cause: Option<&str>,
    ) -> Result<(), RegistryError> {
        let row = name.clone();
        let cause = last_known_cause.map(str::to_string);
        self.write(move |store| store.set_restart_count(&row, restart_count, cause.as_deref()))?;
        Ok(())
    }

    /// Set the per-instance [`RestartPolicy`] (story 1-6, AC4 "per-instance
    /// configurable") — the config SEED. Persists via the store (creating a
    /// minimal policy-only record if the instance was never started). One
    /// transaction (AD-6).
    pub(crate) fn set_restart_policy(
        &self,
        name: &InstanceName,
        policy: RestartPolicy,
    ) -> Result<(), RegistryError> {
        let row = name.clone();
        self.write(move |store| store.set_restart_policy(&row, policy))?;
        Ok(())
    }

    /// The effective per-instance [`RestartPolicy`] (story 1-6, AC4/AC9).
    ///
    /// RECOMMENDED seed (AD-9 layered TOML config is Epic 2): read the policy from
    /// the persisted spawn record; when there is no record yet (or its policy is
    /// absent), fall back to the AD-15 default ([`RestartPolicy::default`] =
    /// `on-failure`). This is a per-instance SOURCE (the DB), not a value
    /// hard-wired at the call site.
    pub(crate) fn effective_restart_policy(
        &self,
        name: &InstanceName,
    ) -> Result<RestartPolicy, RegistryError> {
        Ok(self
            .store
            .get_spawn_record(name)?
            .map(|r| r.restart_policy)
            .unwrap_or_default())
    }

    // ---- Unified layered config (story 2-1, spine AD-9, FR-11) ----
    //
    // Path authority for config: the engine is the SOLE reader/writer of every
    // config layer. These `pub(crate)` methods sit behind the `Engine` facade
    // (mirroring `set_restart_policy` / `effective_restart_policy`) and speak
    // domain types only (AD-1/AD-2). Config stays as TOML FILES under path
    // authority (AD-9's "TOML at every layer"); it does NOT move into SQLite
    // (AD-6 governs registry/lifecycle/ledger state, not config).

    /// The effective (resolved) config for an instance (spine AD-9, AC-A).
    ///
    /// Loads the four layers THROUGH PATH AUTHORITY — embedded engine defaults +
    /// the instance's kind defaults + its Agent Home `config.toml` +
    /// `overrides` — and folds them with the pure [`config::resolve`]. This is the
    /// read `kt agent config get` uses. `overrides` is the ephemeral invocation
    /// layer (empty for a plain `get`); it is threaded here so a future
    /// `start --set k=v` (a later story) can supply it WITHOUT an API change
    /// (Decision 8, recorded). A malformed on-disk layer surfaces a typed
    /// [`ConfigError`] naming the layer + path (never a panic — AC8).
    pub(crate) fn effective_config(
        &self,
        name: &InstanceName,
        overrides: ConfigLayer,
    ) -> Result<EffectiveConfig, ConfigError> {
        // Confirm the instance exists (so `get` on a ghost is NotFound, not an
        // empty resolve) AND capture its kind in ONE lookup — the kind selects the
        // kind-defaults layer, so there is no second store round-trip.
        let instance = self.require_instance(name)?;
        self.effective_config_with_kind(name, &instance.kind, overrides)
    }

    /// Resolve effective config when the caller already verified the instance
    /// and holds its `kind` (used by `Engine::fleet` to skip per-row DB lookup
    /// and cache parsed `config.toml` keyed by `(mtime, len, kind)`).
    pub(crate) fn effective_config_with_kind(
        &self,
        name: &InstanceName,
        instance_kind: &str,
        overrides: ConfigLayer,
    ) -> Result<EffectiveConfig, ConfigError> {
        let can_cache = overrides.is_empty();
        let stamp = if can_cache {
            Self::file_stamp(&self.paths.instance_config(name))
        } else {
            None
        };
        if can_cache {
            if let Some(cached) = self
                .config_cache
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(name)
                .filter(|(s, k, _)| *s == stamp && k == instance_kind)
                .map(|(_, _, cfg)| cfg.clone())
            {
                return Ok(cached);
            }
        }
        let engine = engine_defaults_layer()?;
        let kind = kind_defaults_layer(instance_kind);
        let instance_layer = self.instance_config_layer(name)?;
        let mut effective = config::resolve([engine, kind, instance_layer, overrides]);
        // Drop the reserved IDENTITY key (review patch #4): `materialize_home`
        // seeds `name = "<instance>"` into the instance config.toml, but that is
        // instance identity (already the row + the Agent Home dir name), NOT user
        // config. Presenting it via `config get` while `config set … name …` is
        // rejected as unknown would be incoherent — so it is not surfaced as a
        // settable key. (It stays in the on-disk file as a human-readable marker;
        // we only filter the RESOLVED view.)
        effective.remove(RESERVED_IDENTITY_KEY);
        if can_cache {
            self.config_cache
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .insert(
                    name.clone(),
                    (stamp, instance_kind.to_string(), effective.clone()),
                );
        }
        Ok(effective)
    }

    /// Set one config key on the INSTANCE layer (spine AD-9, AC-B/AC10).
    ///
    /// Validates at WRITE time FIRST ([`config::validate_write`]): an unknown key
    /// outside the `agent.*` pass-through namespace is rejected BEFORE any
    /// persistence, so the instance `config.toml` is left byte-unchanged (the
    /// registry's "reject before side effect" atomicity). On acceptance the key is
    /// set into the parsed instance table (a DEEP dotted-path set, so a nested key
    /// like `restart.policy` writes the right nested table and existing siblings
    /// survive) and the whole instance layer is re-serialized to disk through path
    /// authority. Pass-through (`agent.*`) keys round-trip verbatim (AC7); the
    /// value is stored as an ordinary TOML STRING — a `secret:NAME` REFERENCE is
    /// what is persisted here (story 2-4 resolves + masks it at start/read, FR-14;
    /// this write neither resolves nor echoes a secret).
    ///
    /// The persisted write is ATOMIC (story 11-2, AI-24): the serialized layer is
    /// written to a same-directory temp file and renamed over the
    /// instance `config.toml` ([`crate::paths::write_atomically`]), so a crash
    /// mid-write leaves the OLD bytes — never a truncated file — and a failed
    /// write leaves no temp residue. The error mapping is unchanged: a
    /// write/rename failure surfaces as the same [`ConfigError::MalformedLayer`]
    /// naming the layer + path as before.
    ///
    /// On SUCCESS the returned vec carries ZERO OR MORE WARN-ONLY steering
    /// warnings (story 11-2, AI-33). The one warning today: a `secret:NAME` value
    /// set on a key the adapter maps to a FLAG target — the resolved cleartext
    /// would ride the process argv (world-readable cross-user), so the operator
    /// is steered toward an env/file target. The write itself is NEVER rejected
    /// (warning semantics were never ratified as errors); the caller (the CLI)
    /// prints each warning to stderr. Resolution of the adapter mapping is
    /// BEST-EFFORT: a snapshot/manifest that cannot be read simply yields no
    /// warning — steering must never fail (or complicate) a valid write.
    pub(crate) fn set_config(
        &self,
        name: &InstanceName,
        key: &str,
        value: &str,
    ) -> Result<Vec<String>, ConfigError> {
        self.require_instance(name)?;

        // (1) Validate BEFORE touching disk (AC-B). A rejection returns here with
        // nothing written.
        config::validate_write(key, value)?;
        // (1b) Story 19-2 — the instance-aware half: `block` fences model calls
        // at the engine-observed metering listener, so it is refused on an
        // instance that has none (PRD FR-49: never a silent no-op).
        self.refuse_block_without_listener(name, key, value)?;

        // (2) Compute the AI-33 steering warnings (warn-only, before the write so
        // an Err return below can never carry a half-computed warning state).
        let mut warnings = self.secret_flag_steering(name, key, value);
        warnings.extend(self.unmetered_limit_steering(name, key));

        // (3) Load the current instance layer, set the dotted key (deep), and
        // re-serialize. All through path authority — the engine owns the path.
        // set_dotted FAILS CLOSED on a scalar-intermediate collision (patch #3),
        // BEFORE the write below, so a conflicting write leaves config unchanged.
        //
        // The whole load→set→write sequence is a READ-MODIFY-WRITE, and it is
        // serialized across PROCESSES by the per-instance advisory lock below:
        // the atomic rename alone guarantees no TORN file, but two concurrent
        // `config set`s (two CLI processes, an operator + a script) used to
        // interleave as A-reads / B-reads / A-writes / B-writes — B's document
        // silently dropping A's key while BOTH commands exited 0 (proven by
        // the battle pass: 12 parallel sets on distinct keys landed only 10,
        // different keys lost per run). The lock is the `host.lock` pattern:
        // the OS releases it when the holder dies, so a crashed writer never
        // wedges the instance; the bounded wait mirrors the store's
        // BUSY_TIMEOUT_MS discipline and surfaces a typed Store error instead
        // of hanging forever on a stuck holder.
        let lock_path = self.paths.instance_config_lock(name);
        let _config_write_lock =
            Self::acquire_config_write_lock(&lock_path).map_err(|detail| ConfigError::Store {
                name: name.as_str().to_string(),
                detail,
            })?;
        let path = self.paths.instance_config(name);
        let mut table = self.instance_config_layer(name)?.as_table().clone();
        set_dotted(&mut table, key, toml::Value::String(value.to_string()))?;

        let serialized =
            toml::to_string_pretty(&table).map_err(|e| ConfigError::MalformedLayer {
                layer: SourceLayer::Instance,
                path: path.to_string_lossy().into_owned(),
                detail: format!("could not serialize the updated instance config: {e}"),
            })?;
        // ATOMIC write (AI-24): temp in the target's directory + one rename, so
        // a crash mid-write cannot truncate the instance config. The error shape
        // is unchanged (MalformedLayer naming the layer + path).
        crate::paths::write_atomically(&path, serialized.as_bytes()).map_err(|source| {
            ConfigError::MalformedLayer {
                layer: SourceLayer::Instance,
                path: path.to_string_lossy().into_owned(),
                detail: format!("could not write the instance config: {source}"),
            }
        })?;
        self.config_cache
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(name);
        // Phase 4A (AI-55 C3 & C4): mirror instance-level FinOps settings
        // (`budget.*.hourly/daily/monthly`, `cost.rate.cache_write/reasoning`,
        // `budget.strict_reservation`) into SQLite so proxied usage commits and
        // live RunSnapshot entries observe them immediately.
        self.sync_instance_finops(name);
        Ok(warnings)
    }

    /// Best-effort mirror of instance-level FinOps configuration into SQLite
    /// and live `RunSnapshot` (so proxied calls & `budget.strict_reservation`
    /// see config updates live — AI-55 C3 & C4).
    pub(crate) fn sync_instance_finops(&self, name: &InstanceName) {
        let Ok(effective) = self.effective_config(name, ConfigLayer::empty()) else {
            return;
        };
        let window_budget = config::resolve_window_budget(&effective);
        let rate_tiers = config::resolve_rate_tiers(&effective);
        let strict = config::resolve_strict_reservation(&effective);
        let cw = rate_tiers.and_then(|t| t.cache_write_micros_per_1m);
        let reasoning = rate_tiers.and_then(|t| t.reasoning_micros_per_1m);
        let inst_str = name.as_str().to_string();
        let runs_pub = std::sync::Arc::clone(self.run_publisher());
        let open_run_id = runs_pub
            .current()
            .owner_of(&inst_str)
            .map(|e| e.record.run_id.clone());
        let _ = self.writer.call(move |ctx| {
            ctx.store().set_instance_finops_config(
                &inst_str,
                &window_budget,
                cw,
                reasoning,
                strict,
            )?;
            // Refresh the instance's open process-owning Run entry in RunSnapshot
            // so `strict_reservation` takes effect live without restart.
            if let Some(run_id) = open_run_id {
                if let Some(entry) =
                    crate::domain::runs::ops::refreshed_entry(ctx.store(), &run_id)?
                {
                    let pub_clone = std::sync::Arc::clone(&runs_pub);
                    ctx.after_commit(move || {
                        pub_clone.publish_reload(vec![entry], Vec::new());
                    });
                }
            }
            Ok(())
        });
    }

    /// The instance's RESOLVED Metering Source — the one its next start uses:
    /// an `acp` kind resolves from its effective config (story 14-3), every
    /// other kind from the persisted adapter snapshot. Shared by the story-19-2
    /// `block` refusal.
    pub(crate) fn resolved_metering_source(
        &self,
        name: &InstanceName,
    ) -> Result<String, ConfigError> {
        let instance = self.require_instance(name)?;
        if crate::acp::is_acp_kind(&instance.kind)
            || crate::adapter::claude::is_claude_kind(&instance.kind)
        {
            let effective = self.effective_config(name, ConfigLayer::empty())?;
            return Ok(crate::acp::resolve_acp_metering_source(&effective).to_string());
        }
        self.metering_source(name)
            .map_err(|err| ConfigError::Store {
                name: name.as_str().to_string(),
                detail: err.to_string(),
            })
    }

    /// Refuse `budget.breach_action = block` on an instance whose resolved
    /// Metering Source is not `engine-observed` (story 19-2, PRD FR-49): the
    /// fence lives on the metering listener, which only an engine-observed
    /// instance runs, so `block` anywhere else would record breaches and fence
    /// nothing. An UNREADABLE source refuses too (fail closed — money config is
    /// never accepted on a guess). Any other key or action passes.
    fn refuse_block_without_listener(
        &self,
        name: &InstanceName,
        key: &str,
        value: &str,
    ) -> Result<(), ConfigError> {
        if !asks_for_block(key, value) {
            return Ok(());
        }
        refuse_block_unless_observed(self.resolved_metering_source(name))
    }

    /// Acquire the per-instance config WRITE lock (see [`Self::set_config`]'s
    /// step-3 docs): open-or-create the lock residue file and take its
    /// advisory lock, retrying within a bounded window (the store's
    /// `BUSY_TIMEOUT_MS` discipline — a legitimate concurrent writer holds it
    /// for the milliseconds of its own read-modify-write, so waiting briefly
    /// is correct; a stuck holder times out with a named error instead of an
    /// unbounded hang, and the OS releases the lock if the holder dies).
    /// Holding the returned [`std::fs::File`] IS holding the lock — drop ends
    /// it. The residue file itself is intentionally left behind (the
    /// `host.lock` precedent: the LOCK decides, never the content).
    pub(crate) fn acquire_config_write_lock(
        path: &std::path::Path,
    ) -> Result<std::fs::File, String> {
        use std::io::Write;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| {
                format!(
                    "could not open the config write lock at {}: {e}",
                    path.display()
                )
            })?;
        // Best-effort holder record (the host.lock sugar), written only once
        // the lock is HELD so contenders never clobber each other's record:
        // a diagnosability hint — the LOCK is the safety property.
        let deadline = std::time::Instant::now()
            + std::time::Duration::from_millis(crate::store::BUSY_TIMEOUT_MS);
        loop {
            match file.try_lock() {
                Ok(()) => {
                    let mut guard = &file;
                    let _ = guard.set_len(0);
                    let _ = writeln!(guard, "pid={}", std::process::id());
                    let _ = guard.flush();
                    return Ok(file);
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    if std::time::Instant::now() >= deadline {
                        return Err(format!(
                            "timed out waiting for the config write lock at {} — another \
                             config write appears stuck; the OS releases the lock when its \
                             holder exits, so retrying later is safe",
                            path.display()
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(std::fs::TryLockError::Error(e)) => {
                    return Err(format!(
                        "could not lock the config write lock at {}: {e}",
                        path.display()
                    ));
                }
            }
        }
    }

    /// The AI-33 set-time steering fact (story 11-2): does THIS write put a
    /// `secret:NAME` value onto a key whose adapter mapping target is a FLAG?
    /// Returns zero or one rendered warning (the CLI prints it to stderr).
    ///
    /// Only a genuine secret REFERENCE steers ([`config::secret_name`] — the same
    /// predicate masking and resolution use, so the three can never disagree),
    /// and only on a DOCUMENTED known key: an `agent.*` pass-through key is
    /// delivered verbatim to an env var named by its tail regardless of any
    /// declared rule, so a flag rule on it is never consulted and a warning
    /// would be wrong. The key's target is learned from the adapter's declared
    /// mapping via [`Self::adapter_launch_facts`] +
    /// [`adapter::resolve_config_mapping`] — the same `memory_key_declared`
    /// pattern the memory-status read uses. Both reads are BEST-EFFORT here: an
    /// unreadable snapshot/manifest suppresses the warning (an advisory must
    /// never fail a valid write).
    ///
    /// HONESTY BOUNDARY (review-1 patch 9): this warning reflects the CURRENT
    /// manifest declaration at SET time — a manifest EDITED after registration
    /// can change a key's target and make this warning stale in either
    /// direction (a now-env target keeps an unneeded silence; a now-flag target
    /// warns only at the next set). The START-time half of the steering reads
    /// the persisted REGISTRATION snapshot — the launch/mapping the start seam
    /// actually uses — so the runtime diagnostic always matches delivery.
    fn secret_flag_steering(&self, name: &InstanceName, key: &str, value: &str) -> Vec<String> {
        if config::secret_name(value).is_none() || config::pass_through_tail(key).is_some() {
            return Vec::new();
        }
        let Ok((kind, manifest_path, _)) = self.adapter_launch_facts(name) else {
            return Vec::new();
        };
        let Ok(mapping) = adapter::resolve_config_mapping(&kind, manifest_path.as_deref()) else {
            return Vec::new();
        };
        match mapping.target(key) {
            Some(ConfigTarget::Flag { .. }) => vec![format!(
                "config key '{key}' holds a secret:NAME reference, but this adapter delivers \
                 it to a FLAG target: the resolved cleartext will be passed on the agent's \
                 command line, where argv is readable by other local users (ps, \
                 /proc/<pid>/cmdline). Prefer an env or file target for secret-carrying keys.",
            )],
            _ => Vec::new(),
        }
    }

    /// The warning for a token or dollar limit on an `acp` instance whose model
    /// calls do not pass the metering proxy: unless the agent prints usage lines
    /// itself, Hekma counts nothing for it and the limit never triggers. Warn
    /// only, and best-effort like [`Self::secret_flag_steering`]: the limit is
    /// still written, because the metering may be configured next.
    fn unmetered_limit_steering(&self, name: &InstanceName, key: &str) -> Option<String> {
        let is_limit = matches!(
            key,
            config::BUDGET_TOKENS_PER_RUN_KEY
                | config::BUDGET_TOKENS_CUMULATIVE_KEY
                | config::BUDGET_DOLLARS_PER_RUN_KEY
                | config::BUDGET_DOLLARS_CUMULATIVE_KEY
        );
        if !is_limit {
            return None;
        }
        let instance = self.require_instance(name).ok()?;
        if !crate::acp::is_acp_kind(&instance.kind)
            || self.resolved_metering_source(name).ok()? != "self-reported"
        {
            return None;
        }
        Some(format!(
            "'{name}' is not metered by Hekma yet: its model calls do not pass the metering \
             proxy, so unless the agent reports its own usage this limit never triggers. To \
             meter it, set metering.upstream_base_url and provider.api_key, and point the agent \
             at the address it gets in OPENAI_BASE_URL.",
            name = name.as_str()
        ))
    }

    /// Persist the effective-config snapshot for an instance at START (story 2-3,
    /// spine AD-9 + AD-6). Builds the [`EffectiveConfigSnapshot`] DTO from the
    /// already-resolved `effective`, serializes it with
    /// `serde_json::to_string_pretty`, and writes it to the Agent Home through
    /// path authority ([`EnginePaths::effective_config_snapshot`]) — the engine is
    /// the SOLE writer (AD-6). OVERWRITTEN in place every call (AC7): the supervisor
    /// calls it on every successful start/restart so it always reflects the config
    /// resolved for the CURRENT run. Mirrors `materialize_home`'s `adapter.json`
    /// write mechanics; a write failure surfaces a typed
    /// [`RegistryError::SnapshotWrite`] naming the instance + snapshot path (never a
    /// panic — the caller rejects the start cleanly).
    ///
    /// The Agent Home already exists (created at registration), so no directory
    /// creation is needed; the filename is engine-owned (not manifest-supplied), so
    /// no `..`-escape check is required (unlike a rendered native config file).
    pub(crate) fn write_effective_config_snapshot(
        &self,
        name: &InstanceName,
        effective: &EffectiveConfig,
    ) -> Result<(), RegistryError> {
        let snapshot = EffectiveConfigSnapshot::from_effective(effective);
        let path = self.paths.effective_config_snapshot(name);
        let json =
            serde_json::to_string_pretty(&snapshot).map_err(|e| RegistryError::SnapshotWrite {
                name: name.as_str().to_string(),
                path: path.to_string_lossy().into_owned(),
                detail: format!("could not serialize the effective-config snapshot: {e}"),
            })?;
        std::fs::write(&path, json).map_err(|source| RegistryError::SnapshotWrite {
            name: name.as_str().to_string(),
            path: path.to_string_lossy().into_owned(),
            detail: source.to_string(),
        })?;
        Ok(())
    }

    /// Resolve every `secret:NAME` leaf in an already-resolved effective config
    /// into a cleartext [`SecretString`], keyed by dotted leaf key (story 2-4, spine
    /// AD-10, AC-A/AC5/AC9). The engine is the path authority, so it builds the
    /// composite resolver (env → the 0600 secrets file at
    /// [`EnginePaths::secrets_file`]) HERE and resolves each secret-classified leaf
    /// (identified by [`config::is_secret_ref`] on the leaf's underlying string
    /// value, using [`config::secret_name`] for the lookup key).
    ///
    /// A leaf that is NOT a `secret:` reference contributes nothing to the map (it
    /// is delivered via its plain `display()`). A `secret:NAME` that resolves in
    /// NEITHER resolver is a hard [`SecretError`] the caller maps to a
    /// start-rejecting [`EngineError::Secret`] (no half-launch). The returned map is
    /// consumed by [`crate::adapter::apply_config_mapping`], which places
    /// `expose_secret()` (the REAL cleartext) into the adapter's native mechanism —
    /// so the SAME leaf renders MASKED via `display()` (the snapshot/`config get`)
    /// while delivering cleartext to the agent (display and delivery diverge, AC9).
    ///
    /// `kt` never calls this — it reads rendered (masked or `--reveal`ed) strings
    /// (AD-2). The resolved secrets are transient (resolved at start, handed to the
    /// adapter, dropped) and NEVER persisted by the engine except into the agent's
    /// own native config file it needs to run (the accepted FR-2 boundary, AC9).
    pub(crate) fn resolve_secrets(
        &self,
        effective: &EffectiveConfig,
    ) -> Result<std::collections::BTreeMap<String, SecretString>, SecretError> {
        let resolver = CompositeSecretResolver::env_then_file(self.paths.secrets_file());
        let mut resolved = std::collections::BTreeMap::new();
        for (key, value) in effective.iter() {
            // Only a STRING leaf can be a secret reference; classify on its raw
            // string (the same predicate masking uses, so the two never disagree).
            let toml::Value::String(s) = &value.value else {
                continue;
            };
            let Some(name) = config::secret_name(s) else {
                continue;
            };
            let secret = resolver.require(name)?;
            resolved.insert(key.clone(), secret);
        }
        Ok(resolved)
    }

    /// Resolve secret leaves for a `--reveal` READ (story 2-4, AC-C/AC11): the
    /// dotted key → REVEALED cleartext string for each `secret:NAME` leaf of the
    /// instance's effective config, so the on-demand `config get --reveal` surface
    /// can emit the real value. Resolves the effective config THEN reveals each
    /// secret leaf's cleartext (LIVE re-resolution — Assumption 11). Mirrors
    /// [`resolve_secrets`] but returns the exposed cleartext string directly (the
    /// read path renders it; it is not handed to an adapter). `kt` never resolves
    /// secrets itself — it asks the engine (AD-2).
    ///
    /// A resolution failure surfaces as [`ConfigError::SecretReveal`] the CLI turns
    /// into a stderr diagnostic (never a crash). `--reveal` NEVER touches the
    /// snapshot/logs/events (this is a read-only path — resolution here writes
    /// nothing). Only the secret leaves are returned; a caller overlays them onto
    /// the (masked) effective config, un-masking exactly the secret leaves.
    pub(crate) fn reveal_secrets(
        &self,
        name: &InstanceName,
        overrides: ConfigLayer,
    ) -> Result<std::collections::BTreeMap<String, String>, ConfigError> {
        let effective = self.effective_config(name, overrides)?;
        let resolved = self
            .resolve_secrets(&effective)
            .map_err(|e| ConfigError::SecretReveal {
                detail: e.to_string(),
            })?;
        Ok(resolved
            .into_iter()
            .map(|(key, secret)| (key, secret.expose_secret().to_string()))
            .collect())
    }

    /// Resolve `secret:NAME` values for `agent.*` pass-through leaves only,
    /// skipping `provider.api_key` and other non-pass-through keys. Used by
    /// `hekma agent start --open` under key custody so the CLI never reads a
    /// custodied provider key (which may live only in the Service Host's
    /// environment).
    pub(crate) fn reveal_pass_through_secrets(
        &self,
        name: &InstanceName,
    ) -> Result<std::collections::BTreeMap<String, String>, ConfigError> {
        let mut effective = self.effective_config(name, ConfigLayer::empty())?;
        let non_passthrough: Vec<String> = effective
            .iter()
            .filter(|(key, _)| crate::domain::config::pass_through_tail(key).is_none())
            .map(|(key, _)| key.to_string())
            .collect();
        for key in non_passthrough {
            let _ = effective.remove(&key);
        }
        let resolved = self
            .resolve_secrets(&effective)
            .map_err(|e| ConfigError::SecretReveal {
                detail: e.to_string(),
            })?;
        Ok(resolved
            .into_iter()
            .map(|(key, secret)| (key, secret.expose_secret().to_string()))
            .collect())
    }

    /// Confirm an instance is registered, returning it (for its kind) — mapping
    /// absence/read failure into a [`ConfigError`] so the config surface never
    /// leaks a `RegistryError` across the AD-1 boundary.
    fn require_instance(&self, name: &InstanceName) -> Result<AgentInstance, ConfigError> {
        match self.store.get_instance(name) {
            Ok(Some(instance)) => Ok(instance),
            Ok(None) => Err(ConfigError::NotFound {
                name: name.as_str().to_string(),
            }),
            Err(e) => Err(ConfigError::Store {
                name: name.as_str().to_string(),
                detail: e.to_string(),
            }),
        }
    }

    /// Load + parse an instance's `config.toml` (the AD-9 INSTANCE layer) through
    /// path authority. A missing file resolves to an EMPTY layer (an instance
    /// whose config was removed still resolves to defaults, not an error); a
    /// present-but-malformed file surfaces [`ConfigError::MalformedLayer`] naming
    /// the path (never a panic — AC8).
    fn instance_config_layer(&self, name: &InstanceName) -> Result<ConfigLayer, ConfigError> {
        let path = self.paths.instance_config(name);
        match std::fs::read_to_string(&path) {
            Ok(text) => ConfigLayer::parse(SourceLayer::Instance, &path.to_string_lossy(), &text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ConfigLayer::empty()),
            Err(e) => Err(ConfigError::MalformedLayer {
                layer: SourceLayer::Instance,
                path: path.to_string_lossy().into_owned(),
                detail: format!("could not read the instance config: {e}"),
            }),
        }
    }

    /// The per-instance log directory inside the Agent Home (AD-12 seed).
    pub(crate) fn instance_log_dir(&self, name: &InstanceName) -> std::path::PathBuf {
        self.paths.agent_home(name).join("logs")
    }

    /// The per-instance ENGINE log FILE — the JSON-Lines transition-event log
    /// (AD-12/AD-14 seed). Engine-owned; distinct from the agent's own
    /// stdout/stderr capture so the two never interleave.
    pub(crate) fn instance_log_path(&self, name: &InstanceName) -> std::path::PathBuf {
        self.instance_log_dir(name).join("instance.log")
    }

    /// The per-instance AGENT output log FILE — the spawned process's STDOUT
    /// capture (AD-12 seed). Kept separate from the engine event log.
    ///
    /// Fix pass (review of #80): this is now a DIRECT, crash-immune
    /// redirect target for the child's stdout ALONE (`Stdio::from(file)`) —
    /// the write path Epic 3's `drain_usage_for` depends on for its
    /// billing-critical `KTESIO_USAGE` sentinel read, which is a
    /// stdout-only convention (`docs/manifest.md`/`docs/architecture.md`).
    /// Stderr is captured SEPARATELY (see
    /// [`Self::agent_stderr_log_path`]) rather than merged back into this
    /// file, so this file's write path never depends on any engine-side
    /// hop (thread, tailer, or otherwise) — only the OS and the agent
    /// process itself.
    pub(crate) fn agent_output_log_path(&self, name: &InstanceName) -> std::path::PathBuf {
        self.instance_log_dir(name).join("agent.log")
    }

    /// The per-instance RAW STDERR capture FILE (fix pass, review of #80) —
    /// the crash-immune counterpart of [`Self::agent_output_log_path`] for
    /// the child's stderr: a DIRECT redirect target (`Stdio::from(file)`),
    /// never a live pipe, so the agent's stderr writes never depend on the
    /// engine's liveness either. Feeds the attributed capture's background
    /// tailer (`agent-err` lines); NOT merged into the legacy `agent.log`
    /// (which stays stdout-only — see that path's docs for why).
    pub(crate) fn agent_stderr_log_path(&self, name: &InstanceName) -> std::path::PathBuf {
        self.instance_log_dir(name).join("agent-stderr.log")
    }

    /// The per-instance BUDGET-BREACH log FILE — the JSON-Lines
    /// [`crate::domain::BudgetBreachEvent`] log (story 3-2, AD-14). Engine-owned,
    /// SEPARATE from the transition log so the ALWAYS-recorded breach event is a
    /// durable fact independent of any lifecycle transition (FR-21 "breaches are
    /// always recorded as events regardless of action") — a `warn` breach (no
    /// transition) still lands here, and a breach whose pause/stop fails is still
    /// recorded here. Full subscription delivery is 7-2's; this is the durable
    /// record + the seed the future bus reads.
    pub(crate) fn instance_breach_log_path(&self, name: &InstanceName) -> std::path::PathBuf {
        self.instance_log_dir(name).join("breaches.log")
    }

    /// The per-instance ATTRIBUTED, ROTATED output-capture FILE — the
    /// CURRENT generation (story 4-2, AD-12). A timestamped, per-stream-
    /// attributed (`agent-out`/`agent-err`/`engine`) JSON-Lines view of the
    /// spawned process's output, distinct from [`Self::agent_output_log_path`]
    /// (`agent.log`): that legacy file stays raw, unattributed, and
    /// BYTE-IDENTICAL to before this story (CRITICAL SCOPING #3 — Epic 3's
    /// `drain_usage_for` keeps reading it exactly as today). Bounded to
    /// [`crate::ports::LOG_ROTATE_MAX_BYTES`] per generation before rotating
    /// (see [`Self::attributed_output_log_generation_path`]).
    pub(crate) fn attributed_output_log_path(&self, name: &InstanceName) -> std::path::PathBuf {
        self.instance_log_dir(name).join("output.log")
    }

    /// A ROTATED generation of the attributed output log (story 4-2, AD-12) —
    /// `generation` `1` is the most-recently-rotated predecessor, `2` the
    /// oldest still retained (AD-12's fixed "10MB × 3": current +
    /// [`Self::attributed_output_log_path`] + generations `1` and `2`).
    /// Mirrors `ports::process_backend`'s internal rotation naming exactly
    /// (`output.log.<n>`) so the read side and the write side agree on
    /// every generation's path without either depending on the other.
    pub(crate) fn attributed_output_log_generation_path(
        &self,
        name: &InstanceName,
        generation: u8,
    ) -> std::path::PathBuf {
        self.instance_log_dir(name)
            .join(format!("output.log.{generation}"))
    }

    /// Count Usage Ledger events for an instance (Epic 1's empty-ledger proof;
    /// story 3-1 populates the table so this returns a real count).
    pub fn usage_event_count(&self, name: &InstanceName) -> Result<u64, RegistryError> {
        Ok(self.store.count_usage_events(name)?)
    }

    // ---- Usage Ledger writes + reads (story 3-1, spine AD-6/AD-7) ----
    //
    // Thin `pub(crate)` pass-throughs to the store's Usage-Ledger methods (same
    // pattern as `set_state` → `store.set_state`). The commit choke point in the
    // supervisor is the SOLE caller of `record_usage_event` (the AD-7 single-writer
    // invariant); the Fleet read is the sole caller of the total reads.

    /// The CUMULATIVE token totals for an instance (sum over all its Runs) — the
    /// Fleet-detail `usage` read (AC-C/AC11). An absent instance totals zero.
    pub(crate) fn usage_totals(
        &self,
        name: &InstanceName,
    ) -> Result<crate::domain::UsageTotals, RegistryError> {
        Ok(self.store.usage_totals(name)?)
    }

    /// The PER-RUN token totals for an instance scoped to one Run (AC-B). An absent
    /// instance / unknown Run totals zero.
    pub(crate) fn run_usage_totals(
        &self,
        name: &InstanceName,
        run_id: &crate::domain::RunId,
    ) -> Result<crate::domain::UsageTotals, RegistryError> {
        Ok(self.store.run_usage_totals(name, run_id)?)
    }

    /// The CUMULATIVE derived DOLLAR cost for an instance (story 3-3, AC-A) — each
    /// row priced at its own persisted Rate (no retro-repricing). An absent instance
    /// totals `$0`.
    pub(crate) fn cost_totals(
        &self,
        name: &InstanceName,
    ) -> Result<crate::domain::Micros, RegistryError> {
        Ok(self.store.cost_totals(name)?)
    }

    /// The PER-RUN derived DOLLAR cost for an instance scoped to one Run (story
    /// 3-3). An absent instance / unknown Run totals `$0`.
    pub(crate) fn run_cost_totals(
        &self,
        name: &InstanceName,
        run_id: &crate::domain::RunId,
    ) -> Result<crate::domain::Micros, RegistryError> {
        Ok(self.store.run_cost_totals(name, run_id)?)
    }

    /// Test-only escape hatch to seed an instance in an arbitrary Lifecycle
    /// State (e.g. `running`) so the AC5 guard can be exercised without a real
    /// supervision core (which does not exist until story 1.4).
    #[cfg(test)]
    pub(crate) fn seed_instance(&self, instance: &AgentInstance) -> Result<(), RegistryError> {
        let row = instance.clone();
        self.write(move |store| store.create_instance(&row))?;
        Ok(())
    }

    /// Test-only accessor to the resolved paths for assertions.
    #[cfg(test)]
    pub(crate) fn paths(&self) -> &EnginePaths {
        &self.paths
    }

    /// The calls store's directory (the per-call records' segment files).
    /// Held out of every lock: the calls reader opens its own read-only
    /// connections per segment and never touches the registry.
    pub(crate) fn calls_dir(&self) -> std::path::PathBuf {
        self.paths.calls_dir()
    }

    /// The engine STATE DB path — the `usage_events` ledger's home. Names the
    /// ledger family's record location in errors that need it (the story-10-3
    /// resync helper's truncation guard).
    pub(crate) fn state_db_path(&self) -> std::path::PathBuf {
        self.paths.state_db()
    }

    // ---- Memory Backing collaboration surface (story 5-1; crate-internal) ----

    /// The attached [`MemoryBacking`] for an instance, or `None` — read by the
    /// supervisor's start path (in its pre-transition block) to build the
    /// descriptor override + run the DC-10 honesty check.
    pub(crate) fn memory_backing(
        &self,
        name: &InstanceName,
    ) -> Result<Option<MemoryBacking>, RegistryError> {
        Ok(self.store.get_memory_backing(name)?)
    }

    /// The managed memory directory through path authority (the supervisor's
    /// defensive start-time self-heal target).
    pub(crate) fn agent_memory_dir(&self, name: &InstanceName) -> std::path::PathBuf {
        self.paths.agent_memory_dir(name)
    }
}

/// Create `dir` (and parents) if absent, mapping failures to [`RegistryError::Io`].
/// The pre-v12 event files the v12 upgrade imports once (story 21-1, D1):
/// each instance's `instance.log` and `breaches.log`, and the global outbox
/// journal plus its ack file. Read tolerantly: a line that does not parse is
/// skipped and named in a note (the file itself stays in place as the
/// mirror), never a refused open — except the outbox, whose seqs must not be
/// minted from an unverified journal (17-4).
struct LegacyFiles<'a> {
    paths: &'a EnginePaths,
}

impl LegacyFiles<'_> {
    fn log_path(&self, instance: &str, file: &str) -> Option<std::path::PathBuf> {
        let name = InstanceName::new(instance).ok()?;
        Some(self.paths.agent_home(&name).join("logs").join(file))
    }

    fn read_lines<T: serde::de::DeserializeOwned>(
        &self,
        instance: &str,
        file: &str,
    ) -> LegacyLogs<T> {
        let mut logs = LegacyLogs {
            records: Vec::new(),
            notes: Vec::new(),
        };
        let Some(path) = self.log_path(instance, file) else {
            return logs;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return logs,
            Err(e) => {
                logs.notes.push(format!(
                    "{instance}: the upgrade could not read {} ({e}); its records were not \
                     imported into state.db, and the file is left in place",
                    path.display()
                ));
                return logs;
            }
        };
        let mut skipped = Vec::new();
        for (index, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<T>(line) {
                Ok(record) => logs.records.push(record),
                Err(_) => skipped.push(index + 1),
            }
        }
        if !skipped.is_empty() {
            logs.notes.push(format!(
                "{instance}: the upgrade skipped {} unreadable line(s) of {} (line {}) while \
                 importing it into state.db — a torn crash tail or corruption; the file is \
                 left in place",
                skipped.len(),
                path.display(),
                skipped
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", "),
            ));
        }
        logs
    }

    /// After the v12 step committed, rename the imported outbox files to
    /// `*.migrated` so nothing reads or appends them again. Best-effort: a
    /// file left behind is never read by this engine.
    fn retire_outbox_files(&self) {
        for path in [self.paths.outbox_journal(), self.paths.outbox_ack()] {
            if path.exists() {
                let mut migrated = path.clone().into_os_string();
                migrated.push(".migrated");
                // Never overwrite the first backup (an older engine still
                // running may recreate the file after the upgrade).
                if !std::path::Path::new(&migrated).exists() {
                    let _ = std::fs::rename(&path, migrated);
                }
            }
        }
    }
}

impl LegacySource for LegacyFiles<'_> {
    fn transitions(&self, instance: &str) -> LegacyLogs<super::event::TransitionEvent> {
        self.read_lines(instance, "instance.log")
    }

    fn breaches(&self, instance: &str) -> LegacyLogs<super::event::BudgetBreachEvent> {
        self.read_lines(instance, "breaches.log")
    }

    fn outbox(&self) -> Result<LegacyOutbox, String> {
        let view = super::outbox::read_journal_tolerant(&self.paths.outbox_journal())?;
        let ack = super::outbox::read_ack(&self.paths.outbox_ack())?;
        Ok(LegacyOutbox {
            entries: view.entries,
            ack,
        })
    }
}

fn ensure_dir(dir: &Path, name: &str) -> Result<(), RegistryError> {
    std::fs::create_dir_all(dir).map_err(|source| RegistryError::Io {
        name: name.to_string(),
        path: dir.to_string_lossy().into_owned(),
        source,
    })
}

/// Create the MANAGED memory directory, refusing to follow a pre-existing
/// symlink at that path (story 5-1 review).
///
/// The managed directory is an engine-authority artifact INSIDE the Agent Home;
/// if `<home>/memory` already exists as a symlink, creating "through" it would
/// aim every managed write — and the path delivered to the agent — wherever the
/// link points, escaping the home's containment. Unlike [`ensure_dir`] (shared
/// with the state dir and Agent Home roots, which an operator may legitimately
/// place on another volume via a symlink), this path is engine-owned, so the
/// refusal costs nothing legitimate.
/// Refuse a SYMLINK planted at the managed memory directory path (story 5-1
/// review) — a PURE READ (no side effect), so callers can run it before any
/// write and still leave nothing behind (story 15-6: attach runs it before
/// the transactional row write). Rejected with the documented message.
fn refuse_symlinked_memory_dir(dir: &Path, name: &str) -> Result<(), RegistryError> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.is_symlink() {
            return Err(RegistryError::Io {
                name: name.to_string(),
                path: dir.to_string_lossy().into_owned(),
                source: std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "the managed memory directory path is a symlink; refusing to follow it \
                     (remove the symlink so the engine can own this path)",
                ),
            });
        }
    }
    Ok(())
}

/// Ensure the managed memory directory exists for a `filesystem` backing:
/// the symlink refusal (above) plus ONE idempotent `create_dir_all`.
fn ensure_managed_memory_dir(dir: &Path, name: &str) -> Result<(), RegistryError> {
    refuse_symlinked_memory_dir(dir, name)?;
    ensure_dir(dir, name)
}

/// The Memory Backing terminal-state guard (story 5-1, A-5): attach/detach are
/// permitted ONLY from a TERMINAL persisted state (`registered`/`stopped`/
/// `failed`) and refused in every non-terminal one (`running`, `starting`,
/// `stopping`, `paused`). Pure state-machine validation from the persisted row —
/// no live process is consulted (DC-3), so it is deterministically testable via
/// seeded rows exactly like `remove`'s running-guard.
///
/// The permitted set lives in [`TERMINAL_MEMORY_BACKING_STATES`], shared with
/// the transactional store guard (story 15-6) so the pre-check and the
/// authoritative in-txn guard can never drift.
fn ensure_terminal_for_memory_backing(
    name: &InstanceName,
    state: &LifecycleState,
) -> Result<(), RegistryError> {
    if TERMINAL_MEMORY_BACKING_STATES.contains(state) {
        return Ok(());
    }
    Err(RegistryError::MemoryBackingHotSwap {
        name: name.as_str().to_string(),
        state: state.as_str().to_string(),
    })
}

/// The terminal Lifecycle States a memory attach/detach is permitted from
/// (story 5-1, A-5). Consumed by BOTH the registry's pre-check guard (above)
/// and the transactional store guard (story 15-6 — the store re-evaluates it
/// under the write lock), so the two layers enforce the SAME set.
const TERMINAL_MEMORY_BACKING_STATES: &[LifecycleState] = &[
    LifecycleState::Registered,
    LifecycleState::Stopped,
    LifecycleState::Failed,
];

/// Map the transactional memory-seam store errors onto their registry-shaped
/// variants (story 15-6). The refusal surfaces stay byte-identical to the
/// pre-txn refusals; only the store's catch-all `Backend` falls through as
/// [`RegistryError::Store`].
fn memory_store_error(err: StoreError) -> RegistryError {
    match err {
        StoreError::MemoryBackingHotSwap { name, state } => {
            RegistryError::MemoryBackingHotSwap { name, state }
        }
        StoreError::MemoryBackingKindConflict {
            name,
            attached,
            requested,
        } => RegistryError::MemoryBackingKindConflict {
            name,
            attached,
            requested,
        },
        other => RegistryError::Store(other),
    }
}

/// Parse the embedded engine-defaults TOML into the AD-9 ENGINE-DEFAULTS layer
/// (story 2-1, Decision 1). A parse failure is an ENGINE BUG (the source is a
/// compile-time [`ENGINE_DEFAULTS_TOML`] constant), surfaced as a typed
/// [`ConfigError::MalformedLayer`] rather than a panic.
pub(crate) fn engine_defaults_layer() -> Result<ConfigLayer, ConfigError> {
    ConfigLayer::parse(
        SourceLayer::EngineDefault,
        ENGINE_DEFAULTS_LABEL,
        ENGINE_DEFAULTS_TOML,
    )
}

/// The AD-9 KIND-DEFAULTS layer for a `kind` (story 2-1, Decision 2, recorded).
///
/// `[ASSUMPTION]`: in story 2-1 NO kind ships config defaults — the adapter
/// contract does not yet carry a config-defaults document (that is 2-2+
/// territory, FR-12). So EVERY kind (including `mock`) resolves to an EMPTY layer,
/// a valid "no defaults" layer and NOT an error (AC8). The `kind` is passed in
/// (already looked up by the caller) so the seam is real — a later story maps
/// `kind` → real per-kind defaults here WITHOUT changing `effective_config`. Pure
/// (no I/O), so it adds no error branch.
pub(crate) fn kind_defaults_layer(_kind: &str) -> ConfigLayer {
    ConfigLayer::empty()
}

/// Set a DOTTED key (`a.b.c`) into a TOML table, creating intermediate tables as
/// needed and preserving existing siblings (the per-leaf write that mirrors the
/// resolver's per-leaf merge — AC-B/AC4). The leaf segment is overwritten with
/// `value`.
///
/// FAILS CLOSED (review patch #3): if an intermediate segment currently holds a
/// NON-table SCALAR value (e.g. `set X agent.a.b` after `agent.a` is a scalar),
/// this returns [`ConfigError::WriteShapeConflict`] naming the conflicting
/// ancestor and mutates NOTHING — accepting it would silently destroy the
/// existing scalar. The caller runs this on an in-memory clone BEFORE writing, so
/// the error leaves the on-disk config byte-unchanged (AC-B atomicity). This is a
/// WRITE-time rule; the READ-time resolver still masks such collisions across
/// layers (a strong scalar prunes a weak subtree) — but a single instance-layer
/// write must never clobber its own existing value.
pub(crate) fn set_dotted(
    table: &mut toml::value::Table,
    dotted_key: &str,
    value: toml::Value,
) -> Result<(), ConfigError> {
    let mut segments = dotted_key.split('.').peekable();
    let mut current = table;
    // Track the dotted path walked so far, to name the conflicting ancestor.
    let mut walked = String::new();
    while let Some(segment) = segments.next() {
        if segments.peek().is_none() {
            // Leaf: overwrite (or insert) the value at this exact key.
            current.insert(segment.to_string(), value);
            return Ok(());
        }
        if walked.is_empty() {
            walked.push_str(segment);
        } else {
            walked.push('.');
            walked.push_str(segment);
        }
        // Intermediate: descend, creating a table node if absent.
        let entry = current
            .entry(segment.to_string())
            .or_insert_with(|| toml::Value::Table(toml::value::Table::new()));
        // FAIL CLOSED on a scalar intermediate — do NOT clobber it.
        if !entry.is_table() {
            return Err(ConfigError::WriteShapeConflict {
                key: dotted_key.to_string(),
                conflicting_ancestor: walked,
            });
        }
        current = entry.as_table_mut().expect("just ensured a table");
    }
    // Unreachable: an empty key is caught by validate_write's empty-segment guard
    // before set_dotted is called, so the leaf branch above always returns.
    Ok(())
}

/// AD-18 Step 3: the filesystem half of [`Registry::remove`] — delete an
/// Agent Home tree. Runs off the registry lock: a slow or wedged delete
/// never holds the store. An already-absent home is success.
pub(crate) fn delete_home(paths: &EnginePaths, name: &InstanceName) -> Result<(), RegistryError> {
    let home = paths.agent_home(name);
    // Delete the tree directly (no exists() pre-check — that would be a
    // TOCTOU race). An already-absent home is success: the desired end
    // state (no home) already holds. Only surface real removal failures.
    if let Err(err) = std::fs::remove_dir_all(&home) {
        if err.kind() != std::io::ErrorKind::NotFound {
            return Err(RegistryError::RemoveLeftoverHome {
                name: name.as_str().to_string(),
                path: home.to_string_lossy().into_owned(),
                detail: err.to_string(),
            });
        }
    }
    Ok(())
}

/// The shorter of two config keys when both cannot hold a value: they are the
/// same key, or one is inside the other (`agent.a` and `agent.a.b`).
fn clashing_ancestor<'a>(one: &'a str, other: &'a str) -> Option<&'a str> {
    let (short, long) = if one.len() <= other.len() {
        (one, other)
    } else {
        (other, one)
    };
    long.strip_prefix(short)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        .then_some(short)
}

/// Whether a config write sets the Breach Action to `block`.
fn asks_for_block(key: &str, value: &str) -> bool {
    key == config::BUDGET_BREACH_ACTION_KEY
        && value.trim().parse::<BreachAction>() == Ok(BreachAction::Block)
}

/// The `block` refusal itself (see
/// [`Registry::refuse_block_without_listener`]), on a Metering Source already
/// read, or on the reason it could not be.
fn refuse_block_unless_observed(source: Result<String, ConfigError>) -> Result<(), ConfigError> {
    let reason = match source {
        Ok(source) if source == "engine-observed" => return Ok(()),
        Ok(source) => format!(
            "`block` fences model calls through the metering proxy, and this instance \
             meters via `{source}` (its calls do not pass through it) — choose pause, stop \
             or warn, or move the instance to engine-observed metering (set \
             `metering.upstream_base_url` where the adapter supports it)"
        ),
        Err(err) => format!(
            "`block` needs the metering proxy, and this instance's metering source could \
             not be read ({err}) — fix the instance's registration snapshot, or choose \
             pause, stop or warn"
        ),
    };
    Err(ConfigError::InvalidValue {
        key: config::BUDGET_BREACH_ACTION_KEY.to_string(),
        value: BreachAction::Block.as_str().to_string(),
        reason,
    })
}

/// [`Registry::resolved_metering_source`] for an instance that is not written
/// yet: the resolved adapter and the config layer it would be created with.
fn planned_metering_source(
    resolved: &ResolvedAdapter,
    layer: &toml::value::Table,
) -> Result<String, ConfigError> {
    if !crate::acp::is_acp_kind(resolved.kind())
        && !crate::adapter::claude::is_claude_kind(resolved.kind())
    {
        return Ok(resolved.metering_source().as_str().to_string());
    }
    let effective = config::resolve([
        engine_defaults_layer()?,
        kind_defaults_layer(resolved.kind()),
        ConfigLayer::from_table(layer.clone()),
        ConfigLayer::empty(),
    ]);
    Ok(crate::acp::resolve_acp_metering_source(&effective).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn open_temp() -> (TempDir, Registry) {
        let tmp = TempDir::new().unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        (tmp, reg)
    }

    #[test]
    fn register_happy_path_creates_home_config_row_and_empty_ledger() {
        let (_tmp, reg) = open_temp();
        let instance = reg.register("demo", "mock").unwrap();
        assert_eq!(instance.state, LifecycleState::Registered);
        assert_eq!(instance.kind, "mock");

        // Agent Home + config file exist.
        let name = InstanceName::new("demo").unwrap();
        let home = reg.paths().agent_home(&name);
        assert!(home.is_dir(), "home dir should exist");
        let config = reg.paths().instance_config(&name);
        assert!(config.is_file(), "config.toml should exist");
        let body = std::fs::read_to_string(&config).unwrap();
        assert!(body.contains("name = \"demo\""));

        // agent_home reported is the engine-computed path, and the public
        // agent_home() helper agrees with it (path-authority display helper).
        assert_eq!(instance.agent_home, home.to_string_lossy());
        assert_eq!(reg.agent_home(&name), home);

        // Row present, ledger empty.
        assert!(reg
            .list()
            .unwrap()
            .iter()
            .any(|i| i.name.as_str() == "demo"));
        assert_eq!(reg.usage_event_count(&name).unwrap(), 0);
    }

    #[test]
    fn register_invalid_name_rejected_without_touching_disk() {
        let (_tmp, reg) = open_temp();
        let err = reg.register("Bad Name", "mock").unwrap_err();
        assert!(matches!(err, RegistryError::InvalidName { .. }));
        // No agents dir entries created.
        let agents = reg.paths().agents_dir();
        assert!(!agents.join("Bad Name").exists());
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn duplicate_registration_leaves_no_partial_state() {
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let home = reg.paths().agent_home(&InstanceName::new("demo").unwrap());
        let config_before = std::fs::read_to_string(
            reg.paths()
                .instance_config(&InstanceName::new("demo").unwrap()),
        )
        .unwrap();

        // Re-register the same NAME (kind must still resolve, so reuse `mock`);
        // the UNIQUE-name constraint yields DuplicateName after adapter
        // resolution passes.
        let err = reg.register("demo", "mock").unwrap_err();
        assert!(matches!(err, RegistryError::DuplicateName { name } if name == "demo"));

        // The original is untouched; exactly one row; config byte-identical.
        assert_eq!(reg.list().unwrap().len(), 1);
        assert!(home.is_dir());
        let config_after = std::fs::read_to_string(
            reg.paths()
                .instance_config(&InstanceName::new("demo").unwrap()),
        )
        .unwrap();
        assert_eq!(config_before, config_after);
    }

    #[test]
    fn two_instances_same_kind_get_disjoint_homes() {
        // AC3: two instances of the same kind get distinct, independent homes.
        let (_tmp, reg) = open_temp();
        reg.register("alpha", "mock").unwrap();
        reg.register("beta", "mock").unwrap();
        let alpha_home = reg.paths().agent_home(&InstanceName::new("alpha").unwrap());
        let beta_home = reg.paths().agent_home(&InstanceName::new("beta").unwrap());
        assert_ne!(alpha_home, beta_home);
        assert!(alpha_home.is_dir() && beta_home.is_dir());

        // Writing into alpha's home leaves beta's config byte-unchanged.
        let beta_config = reg
            .paths()
            .instance_config(&InstanceName::new("beta").unwrap());
        let beta_before = std::fs::read(&beta_config).unwrap();
        std::fs::write(alpha_home.join("scratch.txt"), b"hello").unwrap();
        let beta_after = std::fs::read(&beta_config).unwrap();
        assert_eq!(beta_before, beta_after);
    }

    #[test]
    fn remove_retain_keeps_home_and_deletes_row() {
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let home = reg.paths().agent_home(&InstanceName::new("demo").unwrap());
        reg.remove("demo", RemoveDisposition::Retain, false)
            .unwrap();
        assert!(home.is_dir(), "retain leaves the home on disk");
        assert!(reg.list().unwrap().is_empty(), "row is gone");
    }

    #[test]
    fn remove_delete_removes_home_and_row() {
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let home = reg.paths().agent_home(&InstanceName::new("demo").unwrap());
        reg.remove("demo", RemoveDisposition::Delete, false)
            .unwrap();
        assert!(!home.exists(), "delete removes the home tree");
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn remove_delete_isolation_other_home_byte_identical() {
        // AC4 isolation proof: removing one instance leaves every other Agent
        // Home byte-identical.
        let (_tmp, reg) = open_temp();
        reg.register("keep", "mock").unwrap();
        reg.register("drop", "mock").unwrap();
        let keep_config = reg
            .paths()
            .instance_config(&InstanceName::new("keep").unwrap());
        let before = std::fs::read(&keep_config).unwrap();

        reg.remove("drop", RemoveDisposition::Delete, false)
            .unwrap();

        let after = std::fs::read(&keep_config).unwrap();
        assert_eq!(
            before, after,
            "other home must be byte-identical after removal"
        );
        let drop_home = reg.paths().agent_home(&InstanceName::new("drop").unwrap());
        assert!(!drop_home.exists());
    }

    #[test]
    fn remove_missing_returns_not_found() {
        let (_tmp, reg) = open_temp();
        let err = reg
            .remove("ghost", RemoveDisposition::Delete, false)
            .unwrap_err();
        assert!(matches!(err, RegistryError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn remove_invalid_name_returns_invalid_name() {
        let (_tmp, reg) = open_temp();
        let err = reg
            .remove("Bad Name", RemoveDisposition::Delete, false)
            .unwrap_err();
        assert!(matches!(err, RegistryError::InvalidName { .. }));
    }

    #[test]
    fn remove_running_without_force_is_rejected() {
        // AC5: seed a running instance directly (no supervision core yet) and
        // confirm the guard fires without --force.
        let (_tmp, reg) = open_temp();
        let now = now_rfc3339();
        let running = AgentInstance {
            name: InstanceName::new("live").unwrap(),
            kind: "mock".to_string(),
            state: LifecycleState::Running,
            agent_home: reg
                .paths()
                .agent_home(&InstanceName::new("live").unwrap())
                .to_string_lossy()
                .into_owned(),
            created_at: now.clone(),
            updated_at: now,
        };
        reg.seed_instance(&running).unwrap();

        let err = reg
            .remove("live", RemoveDisposition::Delete, false)
            .unwrap_err();
        assert!(matches!(err, RegistryError::RunningRequiresForce { name } if name == "live"));
        // Still present (removal refused).
        assert_eq!(reg.list().unwrap().len(), 1);
    }

    #[test]
    fn remove_running_with_force_succeeds() {
        // AC5: --force bypasses the running-guard.
        let (_tmp, reg) = open_temp();
        let now = now_rfc3339();
        let running = AgentInstance {
            name: InstanceName::new("live").unwrap(),
            kind: "mock".to_string(),
            state: LifecycleState::Running,
            agent_home: reg
                .paths()
                .agent_home(&InstanceName::new("live").unwrap())
                .to_string_lossy()
                .into_owned(),
            created_at: now.clone(),
            updated_at: now,
        };
        reg.seed_instance(&running).unwrap();

        reg.remove("live", RemoveDisposition::Retain, true).unwrap();
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn register_rolls_back_row_when_home_cannot_be_created() {
        // Force materialize_home to fail by pre-creating a *file* where the
        // agents dir must be a directory, so create_dir_all errors.
        let tmp = TempDir::new().unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        // Place a regular file at <base>/agents so create_dir_all(<base>/agents/demo) fails.
        let agents = reg.paths().agents_dir();
        std::fs::write(&agents, b"not a dir").unwrap();

        let err = reg.register("demo", "mock").unwrap_err();
        assert!(matches!(err, RegistryError::Io { .. }), "got {err:?}");
        // Row must have been rolled back — the Fleet is empty.
        assert!(
            reg.list().unwrap().is_empty(),
            "row should be rolled back after home creation failure"
        );
    }

    #[test]
    fn register_rolls_back_when_config_file_cannot_be_written() {
        // Force the config *write* (not the dir creation) to fail by placing a
        // directory where config.toml must be a file. Since story 11-2
        // (review-1 patch 5) the config write is ATOMIC (temp + rename), so the
        // injected failure is the RENAME failing onto the occupied path: the
        // helper's own temp is cleaned up, the typed Io branch + its rollback
        // run exactly as before, and the rollback sweeps the whole home — no
        // partial config, no temp litter, nothing partial left in agents/.
        let tmp = TempDir::new().unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        let name = InstanceName::new("demo").unwrap();
        // Pre-create <base>/agents/demo/config.toml AS A DIRECTORY.
        let config_as_dir = reg.paths().instance_config(&name);
        std::fs::create_dir_all(&config_as_dir).unwrap();

        let err = reg.register("demo", "mock").unwrap_err();
        match err {
            RegistryError::Io { name: n, path, .. } => {
                assert_eq!(n, "demo");
                assert!(
                    path.ends_with("config.toml"),
                    "the error must name the config write; path={path}"
                );
            }
            other => panic!("expected Io, got {other:?}"),
        }
        // Row rolled back.
        assert!(reg.list().unwrap().is_empty());
        assert!(matches!(
            reg.lookup(&name),
            Err(RegistryError::NotFound { .. })
        ));
        // Nothing partial left behind: the rolled-back home is gone entirely —
        // no half-written config.toml, no `.tmp-*` residue anywhere under it.
        assert!(
            !reg.paths().agent_home(&name).exists(),
            "the registration rollback must remove the partial home"
        );
    }

    #[test]
    fn register_rolls_back_when_adapter_snapshot_cannot_be_written() {
        // Sibling of the config.toml rollback arm: the snapshot write is the
        // LAST step of materialize_home, so its failure must roll back a row
        // whose config.toml write already SUCCEEDED — proving the rollback
        // sweeps a partially-populated home, not just an empty one. Same
        // injection as the config arm: pre-create adapter.json AS A DIRECTORY
        // so std::fs::write fails with a typed RegistryError::Io naming the
        // snapshot path (the AD-6 atomicity contract, third leg).
        let tmp = TempDir::new().unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        let name = InstanceName::new("demo").unwrap();
        // materialize_home's earlier steps must be ABLE to succeed, so seed
        // only the snapshot path — agents/demo/ and config.toml are writable.
        let snapshot_as_dir = reg.paths().agent_home(&name).join(ADAPTER_SNAPSHOT_FILE);
        std::fs::create_dir_all(&snapshot_as_dir).unwrap();

        let err = reg.register("demo", "mock").unwrap_err();
        match err {
            RegistryError::Io { name: n, path, .. } => {
                assert_eq!(n, "demo");
                assert!(
                    path.ends_with(ADAPTER_SNAPSHOT_FILE),
                    "the error must name the snapshot write; path={path}"
                );
            }
            other => panic!("expected Io, got {other:?}"),
        }
        // Row rolled back.
        assert!(reg.list().unwrap().is_empty());
        assert!(matches!(
            reg.lookup(&name),
            Err(RegistryError::NotFound { .. })
        ));
        // The home (including the SUCCEEDED config.toml and the injected
        // snapshot directory) is swept by the rollback — nothing partial.
        assert!(
            !reg.paths().agent_home(&name).exists(),
            "the registration rollback must remove the partially-populated home"
        );
    }

    #[test]
    fn register_orphan_row_when_rollback_delete_also_fails() {
        // F2 compound failure: materialize_home fails (file at the agents dir)
        // AND the rollback delete fails (delete-blocking trigger). The result
        // must be the distinct RegisterOrphanRow error naming the leaked row,
        // not the bare Io error (which would hide the orphaned row).
        let tmp = TempDir::new().unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        // (a) make materialize_home fail: a regular file where agents/ must be.
        let agents = reg.paths().agents_dir();
        std::fs::write(&agents, b"not a dir").unwrap();
        // (b) make the compensating delete fail deterministically.
        reg.write(|store| {
            store.break_deletes_for_test();
            Ok(())
        })
        .unwrap();

        let err = reg.register("demo", "mock").unwrap_err();
        match err {
            RegistryError::RegisterOrphanRow {
                name,
                home_error,
                rollback_error,
            } => {
                assert_eq!(name, "demo");
                assert!(!home_error.is_empty());
                assert!(!rollback_error.is_empty());
            }
            other => panic!("expected RegisterOrphanRow, got {other:?}"),
        }
        // The orphan row is indeed still present (the delete was blocked), which
        // is exactly the partial-failure state the error names for the operator.
        assert_eq!(reg.list().unwrap().len(), 1);
    }

    // ---- Registration with its first config entries, as one step ----

    fn entries(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    fn acp() -> AdapterRef {
        AdapterRef::Native("acp".to_string())
    }

    #[test]
    fn register_with_config_writes_every_entry_with_the_instance() {
        let (_tmp, reg) = open_temp();
        let (instance, warnings) = reg
            .register_with_config(
                "coder",
                &acp(),
                &entries(&[
                    // `block` before the key that makes it legal: the entries
                    // are read together, so their order does not matter.
                    ("budget.breach_action", "block"),
                    ("acp.command", "opencode"),
                    ("acp.args", "acp"),
                    ("metering.upstream_base_url", "https://example.com/v1"),
                    ("budget.tokens.cumulative", "500000"),
                    ("agent.note", "a = \"quoted\"\nsecond line"),
                    // A shared beginning that is not a shared segment.
                    ("agent.noted", "yes"),
                ]),
            )
            .unwrap();
        assert_eq!(instance.kind, "acp");
        assert!(warnings.is_empty(), "{warnings:?}");

        let effective = reg
            .effective_config(&instance.name, ConfigLayer::empty())
            .unwrap();
        for (key, value) in [
            ("acp.command", "opencode"),
            ("acp.args", "acp"),
            ("metering.upstream_base_url", "https://example.com/v1"),
            ("budget.tokens.cumulative", "500000"),
            ("budget.breach_action", "block"),
            ("agent.note", "a = \"quoted\"\nsecond line"),
        ] {
            let resolved = effective.get(key).unwrap_or_else(|| panic!("{key}"));
            assert_eq!(resolved.value, toml::Value::String(value.into()), "{key}");
            assert_eq!(resolved.source, SourceLayer::Instance, "{key}");
        }
        // A later single write keeps what registration wrote.
        reg.set_config(&instance.name, "acp.args", "acp --pure")
            .unwrap();
        let effective = reg
            .effective_config(&instance.name, ConfigLayer::empty())
            .unwrap();
        assert_eq!(
            effective.value("acp.command"),
            Some(&toml::Value::String("opencode".into()))
        );
    }

    #[test]
    fn a_refused_entry_registers_nothing_and_touches_no_kept_home() {
        let (_tmp, reg) = open_temp();
        // An Agent Home an earlier removal kept, with the operator's own file.
        reg.register("coder", "mock").unwrap();
        reg.remove("coder", RemoveDisposition::Retain, false)
            .unwrap();
        let name = InstanceName::new("coder").unwrap();
        let home = reg.paths().agent_home(&name);
        std::fs::write(home.join("notes.txt"), "mine").unwrap();
        let config = std::fs::read(reg.paths().instance_config(&name)).unwrap();

        for (adapter, pairs) in [
            (acp(), vec![("acp.command", "x"), ("nope.key", "1")]),
            (acp(), vec![("budget.tokens.cumulative", "many")]),
            // One key inside another, either way round, and one key twice.
            (acp(), vec![("agent.a.b", "1"), ("agent.a", "2")]),
            (acp(), vec![("agent.a", "2"), ("agent.a.b", "1")]),
            (acp(), vec![("acp.command", "x"), ("acp.command", "y")]),
            // Legal alone, but this instance's calls pass no proxy.
            (
                acp(),
                vec![("acp.command", "x"), ("budget.breach_action", " block ")],
            ),
            (
                AdapterRef::Native("mock".to_string()),
                vec![("budget.breach_action", "block")],
            ),
        ] {
            let err = reg
                .register_with_config("coder", &adapter, &entries(&pairs))
                .unwrap_err();
            assert!(matches!(err, RegisterError::Config(_)), "{pairs:?}: {err}");
            assert!(reg.list().unwrap().is_empty(), "{pairs:?}");
            assert_eq!(
                std::fs::read_to_string(home.join("notes.txt")).unwrap(),
                "mine"
            );
            assert_eq!(
                std::fs::read(reg.paths().instance_config(&name)).unwrap(),
                config
            );
        }
        // The name and the adapter are still refused as registry errors.
        for (name, adapter) in [
            ("Bad Name", acp()),
            ("ok", AdapterRef::Native("nope".to_string())),
        ] {
            assert!(matches!(
                reg.register_with_config(name, &adapter, &entries(&[("acp.command", "x")])),
                Err(RegisterError::Registry(_))
            ));
        }
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn a_limit_on_an_unmetered_acp_agent_warns_once_and_is_written() {
        let (_tmp, reg) = open_temp();
        let limits = [
            ("acp.command", "opencode"),
            ("budget.tokens.cumulative", "500000"),
            ("budget.dollars.per_run", "2"),
        ];
        let (instance, warnings) = reg
            .register_with_config("coder", &acp(), &entries(&limits))
            .unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("never triggers"), "{warnings:?}");
        assert!(warnings[0].contains("metering.upstream_base_url"));

        // The same words from a later write, on each limit and on no other key.
        for key in [
            "budget.tokens.per_run",
            "budget.tokens.cumulative",
            "budget.dollars.per_run",
            "budget.dollars.cumulative",
        ] {
            assert_eq!(reg.set_config(&instance.name, key, "9").unwrap(), warnings);
        }
        assert!(reg
            .set_config(&instance.name, "budget.breach_action", "stop")
            .unwrap()
            .is_empty());

        // Metered: silent. Another self-reported kind: silent too.
        reg.set_config(
            &instance.name,
            "metering.upstream_base_url",
            "https://example.com/v1",
        )
        .unwrap();
        assert!(reg
            .set_config(&instance.name, "budget.tokens.cumulative", "8")
            .unwrap()
            .is_empty());
        let mock = reg.register("demo", "mock").unwrap();
        assert!(reg
            .set_config(&mock.name, "budget.tokens.cumulative", "8")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn open_maps_path_resolution_failure_and_names_the_base() {
        // F8 + AI-4: when EnginePaths::new fails (here: a relative
        // KTESIO_STATE_DIR), Registry::open must surface RegistryError::Io whose
        // `path` names the OFFENDING VALUE the operator supplied — not blank and
        // not the `<default via KTESIO_STATE_DIR>` placeholder, which would hide
        // the actual path that failed. Save/restore the shared env.
        const OFFENDING: &str = "relative/base";
        // Hold the shared env lock from the paths tests module: this test
        // mutates the process-global KTESIO_STATE_DIR, which the paths
        // env-family tests also touch — without the lock the mutation
        // windows can interleave under default --test-threads and both
        // tests observe phantom ConflictingStateDir failures.
        let _env_guard = crate::paths::tests::STATE_DIR_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev = std::env::var_os(crate::paths::STATE_DIR_ENV);
        std::env::set_var(crate::paths::STATE_DIR_ENV, OFFENDING);
        let result = Registry::open(None);
        std::env::set_var(crate::paths::STATE_DIR_ENV, ""); // neutralize before restore
        match prev {
            Some(v) => std::env::set_var(crate::paths::STATE_DIR_ENV, v),
            None => std::env::remove_var(crate::paths::STATE_DIR_ENV),
        }
        // (Registry has no Debug impl, so inspect the Err arm without binding
        // the Ok value into a formatted panic.)
        let err = match result {
            Ok(_) => panic!("expected Io from a relative env base, got Ok"),
            Err(e) => e,
        };
        match err {
            RegistryError::Io { path, .. } => {
                // AI-4: the diagnostic names the actual relative path that was
                // rejected (the source error still carries the full context).
                assert_eq!(path, OFFENDING, "path must name the offending value");
            }
            other => panic!("expected Io from a relative env base, got {other:?}"),
        }
    }

    #[test]
    fn open_maps_conflicting_state_dirs_naming_the_alias_value() {
        // AI-4 sibling arm: HEKMA_STATE_DIR and KTESIO_STATE_DIR both set to
        // DIFFERENT absolute paths is PathError::ConflictingStateDir — the
        // registry mapping must surface RegistryError::Io whose `path` names
        // the ALIAS value (the source error text itself quotes both). Save and
        // restore both names; hold the shared env lock for the same
        // interleaving hazard as the relative-base test above.
        let alias = TempDir::new().unwrap();
        let legacy = TempDir::new().unwrap();
        let _env_guard = crate::paths::tests::STATE_DIR_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prev_alias = std::env::var_os(crate::paths::STATE_DIR_ENV_ALIAS);
        let prev_legacy = std::env::var_os(crate::paths::STATE_DIR_ENV);
        std::env::set_var(crate::paths::STATE_DIR_ENV_ALIAS, alias.path());
        std::env::set_var(crate::paths::STATE_DIR_ENV, legacy.path());
        let result = Registry::open(None);
        std::env::set_var(crate::paths::STATE_DIR_ENV_ALIAS, ""); // neutralize first
        std::env::set_var(crate::paths::STATE_DIR_ENV, "");
        match prev_alias {
            Some(v) => std::env::set_var(crate::paths::STATE_DIR_ENV_ALIAS, v),
            None => std::env::remove_var(crate::paths::STATE_DIR_ENV_ALIAS),
        }
        match prev_legacy {
            Some(v) => std::env::set_var(crate::paths::STATE_DIR_ENV, v),
            None => std::env::remove_var(crate::paths::STATE_DIR_ENV),
        }
        let err = match result {
            Ok(_) => panic!("expected Io from conflicting state dirs, got Ok"),
            Err(e) => e,
        };
        match err {
            RegistryError::Io { path, .. } => {
                assert_eq!(
                    path,
                    alias.path().to_string_lossy(),
                    "path must name the alias (HEKMA) value"
                );
            }
            other => panic!("expected Io from conflicting state dirs, got {other:?}"),
        }
    }

    #[test]
    fn spawn_record_registry_pass_through_round_trips_and_clears() {
        // The registry's write-ahead-record surface (write → read → clear) is a
        // thin pass-through to the store; pin it once at the REGISTRY layer —
        // the only production caller of clear_spawn_record (the reaper's
        // clean-stop path) discards the Result, so nothing else exercises its
        // Ok arm.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        assert!(reg.spawn_record(&name).unwrap().is_none());

        let record = SpawnRecord {
            name: name.clone(),
            fingerprint: crate::ports::ProcessFingerprint::new(4321, 987_654),
            restart_policy: RestartPolicy::OnFailure,
            restart_count: 0,
            last_known_cause: None,
            detach: false,
            acp_session_id: None,
            run_id: None,
            owner: None,
            lease: None,
            shim: None,
        };
        reg.write_spawn_record(&record).unwrap();
        assert_eq!(reg.spawn_record(&name).unwrap(), Some(record));

        reg.clear_spawn_record(&name).unwrap();
        assert!(reg.spawn_record(&name).unwrap().is_none());
    }

    #[test]
    fn release_clears_the_owner_and_the_adoption_lease() {
        // Cites int-gdcjjk#ac1.
        // An in-place upgrade's successor opens while the releasing engine is
        // still alive. An engine that ADOPTED the process holds it through
        // the lease: a release that cleared only the owner left the lease
        // naming the live engine, and the successor skipped the record.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let held = |owner, lease| SpawnRecord {
            name: name.clone(),
            fingerprint: crate::ports::ProcessFingerprint::new(4321, 987_654),
            restart_policy: RestartPolicy::OnFailure,
            restart_count: 0,
            last_known_cause: None,
            detach: false,
            acp_session_id: None,
            run_id: None,
            owner,
            lease,
            shim: None,
        };
        let me = crate::ports::ProcessFingerprint::new(777, 1_000);
        let dead = crate::ports::ProcessFingerprint::new(555, 2_000);
        let other = crate::ports::ProcessFingerprint::new(888, 3_000);
        for (owner, lease) in [
            (Some(dead), Some(me)), // adopted after a crash
            (None, Some(me)),       // adopted, owner already cleared
            (Some(me), None),       // started here
        ] {
            reg.write_spawn_record(&held(owner, lease)).unwrap();
            reg.release_spawn_owner(&name, Some(me)).unwrap();
            let record = reg.spawn_record(&name).unwrap().expect("kept");
            assert_eq!(
                (record.owner, record.lease),
                (None, None),
                "{owner:?}/{lease:?}"
            );
            assert_eq!(record.fingerprint, held(None, None).fingerprint);
        }
        // A lease another engine took meanwhile is kept; the owner goes.
        reg.write_spawn_record(&held(Some(me), Some(other)))
            .unwrap();
        reg.release_spawn_owner(&name, Some(me)).unwrap();
        let record = reg.spawn_record(&name).unwrap().unwrap();
        assert_eq!((record.owner, record.lease), (None, Some(other)));
        // Without its own fingerprint an engine clears no lease.
        reg.write_spawn_record(&held(Some(me), Some(me))).unwrap();
        reg.release_spawn_owner(&name, None).unwrap();
        let record = reg.spawn_record(&name).unwrap().unwrap();
        assert_eq!((record.owner, record.lease), (None, Some(me)));
        // Giving a lease back keeps the owner, and only takes this engine's.
        reg.write_spawn_record(&held(Some(dead), Some(me))).unwrap();
        reg.give_back_adoption_lease(&name, other).unwrap();
        assert_eq!(reg.spawn_record(&name).unwrap().unwrap().lease, Some(me));
        reg.give_back_adoption_lease(&name, me).unwrap();
        let record = reg.spawn_record(&name).unwrap().unwrap();
        assert_eq!((record.owner, record.lease), (Some(dead), None));
        // No record: a no-op.
        reg.clear_spawn_record(&name).unwrap();
        reg.release_spawn_owner(&name, Some(me)).unwrap();
        assert!(reg.spawn_record(&name).unwrap().is_none());
    }

    #[test]
    fn remove_delete_succeeds_when_home_already_gone() {
        // F6 TOCTOU: if the Agent Home is already absent, a Delete removal must
        // succeed (desired end state already holds) rather than fail with
        // RemoveLeftoverHome. Register, delete the home out from under the
        // engine, then remove --delete.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let home = reg.paths().agent_home(&InstanceName::new("demo").unwrap());
        std::fs::remove_dir_all(&home).unwrap();
        assert!(!home.exists());

        // Must succeed: the home is already gone.
        reg.remove("demo", RemoveDisposition::Delete, false)
            .unwrap();
        assert!(reg.list().unwrap().is_empty(), "row is gone");
        assert!(!home.exists());
    }

    #[test]
    fn remove_delete_reports_leftover_home_on_failure() {
        // Exercise the RemoveLeftoverHome branch portably: register, then
        // replace the Agent Home directory with a regular *file*. A Delete
        // removal deletes the row, then calls remove_dir_all on a path that
        // exists but is not a directory, which errors -> RemoveLeftoverHome
        // (naming the leftover path, NFR-1).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let home = reg.paths().agent_home(&InstanceName::new("demo").unwrap());
        std::fs::remove_dir_all(&home).unwrap();
        std::fs::write(&home, b"now a file").unwrap();

        let err = reg
            .remove("demo", RemoveDisposition::Delete, false)
            .unwrap_err();
        assert!(
            matches!(&err, RegistryError::RemoveLeftoverHome { name, .. } if name == "demo"),
            "got {err:?}"
        );
        // Row was still deleted (removal proceeds past the row).
        assert!(reg.list().unwrap().is_empty());
    }

    // ---- Story 1.3: adapter resolution + validation at registration ----

    const VALID_MANIFEST: &str = r#"
contract_version = "1.0.0"

[adapter]
kind = "demo-manifest"

[lifecycle.start]
exec = "demo-agent"

[capabilities.pause]
linux = "guaranteed"
macos = "guaranteed"
windows = "best-effort"

[metering]
source = "self-reported"
"#;

    fn write_manifest_dir(dir: &std::path::Path, body: &str) {
        std::fs::write(dir.join(crate::adapter::MANIFEST_FILE), body).unwrap();
    }

    #[test]
    fn register_native_mock_persists_effective_declaration() {
        // AC1: the mock kind resolves; the effective (current-OS) declaration is
        // persisted and re-readable via effective_capabilities.
        let (_tmp, reg) = open_temp();
        let instance = reg.register("demo", "mock").unwrap();
        assert_eq!(instance.kind, "mock");

        // The adapter snapshot exists in the home.
        let name = InstanceName::new("demo").unwrap();
        let snap = reg.paths().agent_home(&name).join(ADAPTER_SNAPSHOT_FILE);
        assert!(snap.is_file(), "adapter.json snapshot should exist");

        let eff = reg.effective_capabilities("demo").unwrap();
        assert_eq!(eff.os, OsId::current());
        // The mock declares pause + interaction, so both project onto this OS.
        assert_eq!(eff.entries.len(), 2);
    }

    #[test]
    fn register_unknown_kind_leaves_no_partial_state() {
        // AC2 + atomicity: an unknown native kind is rejected BEFORE any row or
        // home is created.
        let (_tmp, reg) = open_temp();
        let err = reg.register("demo", "does-not-exist").unwrap_err();
        assert!(
            matches!(&err, RegistryError::UnknownAdapterKind { kind } if kind == "does-not-exist"),
            "got {err:?}"
        );
        assert!(reg.list().unwrap().is_empty(), "no row on rejected adapter");
        let home = reg.paths().agent_home(&InstanceName::new("demo").unwrap());
        assert!(!home.exists(), "no home on rejected adapter");
    }

    #[test]
    fn register_manifest_from_dir_succeeds_and_records_effective_declaration() {
        // AC1: register a manifest adapter from a temp dir; read back the
        // effective declaration.
        let (_tmp, reg) = open_temp();
        let manifest_dir = TempDir::new().unwrap();
        write_manifest_dir(manifest_dir.path(), VALID_MANIFEST);

        let instance = reg
            .register_with_adapter(
                "m",
                &AdapterRef::Manifest(manifest_dir.path().to_path_buf()),
            )
            .unwrap();
        assert_eq!(instance.kind, "demo-manifest");

        let eff = reg.effective_capabilities("m").unwrap();
        assert_eq!(eff.os, OsId::current());
        assert!(!eff.is_empty());

        // The snapshot records the manifest path for 1.4.
        let name = InstanceName::new("m").unwrap();
        let snap_text =
            std::fs::read_to_string(reg.paths().agent_home(&name).join(ADAPTER_SNAPSHOT_FILE))
                .unwrap();
        assert!(
            snap_text.contains(crate::adapter::MANIFEST_FILE),
            "snapshot should record the manifest path: {snap_text}"
        );
    }

    #[test]
    fn register_manifest_not_found_leaves_no_partial_state() {
        let (_tmp, reg) = open_temp();
        let empty = TempDir::new().unwrap();
        let err = reg
            .register_with_adapter("m", &AdapterRef::Manifest(empty.path().to_path_buf()))
            .unwrap_err();
        assert!(
            matches!(&err, RegistryError::ManifestNotFound { path } if path.ends_with(crate::adapter::MANIFEST_FILE)),
            "got {err:?}"
        );
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn register_manifest_invalid_names_the_section_and_leaves_no_partial_state() {
        // AC2: a manifest missing [capabilities] is rejected naming the section,
        // with zero partial state.
        let (_tmp, reg) = open_temp();
        let manifest_dir = TempDir::new().unwrap();
        let body = VALID_MANIFEST.replace(
            "[capabilities.pause]\nlinux = \"guaranteed\"\nmacos = \"guaranteed\"\nwindows = \"best-effort\"\n",
            "",
        );
        write_manifest_dir(manifest_dir.path(), &body);

        let err = reg
            .register_with_adapter(
                "m",
                &AdapterRef::Manifest(manifest_dir.path().to_path_buf()),
            )
            .unwrap_err();
        match &err {
            RegistryError::ManifestInvalid { detail, .. } => {
                assert!(detail.contains("[capabilities]"), "detail={detail}")
            }
            other => panic!("expected ManifestInvalid, got {other:?}"),
        }
        assert!(reg.list().unwrap().is_empty());
        let home = reg.paths().agent_home(&InstanceName::new("m").unwrap());
        assert!(!home.exists());
    }

    #[test]
    fn register_manifest_no_metering_is_rejected_ac4() {
        // AC4: a manifest with no [metering] section is rejected at
        // registration; no "register anyway" path. The diagnostic names
        // [metering], and nothing is written.
        let (_tmp, reg) = open_temp();
        let manifest_dir = TempDir::new().unwrap();
        let body = VALID_MANIFEST.replace("[metering]\nsource = \"self-reported\"\n", "");
        write_manifest_dir(manifest_dir.path(), &body);

        let err = reg
            .register_with_adapter(
                "m",
                &AdapterRef::Manifest(manifest_dir.path().to_path_buf()),
            )
            .unwrap_err();
        assert!(
            err.to_string().contains("[metering]"),
            "AC4 diagnostic must name [metering]: {err}"
        );
        assert!(reg.list().unwrap().is_empty());
    }

    #[test]
    fn effective_capabilities_unknown_instance_is_not_found() {
        let (_tmp, reg) = open_temp();
        let err = reg.effective_capabilities("ghost").unwrap_err();
        assert!(matches!(&err, RegistryError::NotFound { name } if name == "ghost"));
    }

    #[test]
    fn effective_capabilities_invalid_name_is_invalid_name() {
        let (_tmp, reg) = open_temp();
        let err = reg.effective_capabilities("Bad Name").unwrap_err();
        assert!(matches!(err, RegistryError::InvalidName { .. }));
    }

    #[test]
    fn effective_capabilities_missing_snapshot_reports_io() {
        // A registered instance whose snapshot file was removed (corrupt home)
        // surfaces an Io error naming the missing snapshot path, not a panic.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let snap = reg.paths().agent_home(&name).join(ADAPTER_SNAPSHOT_FILE);
        std::fs::remove_file(&snap).unwrap();

        let err = reg.effective_capabilities("demo").unwrap_err();
        assert!(
            matches!(&err, RegistryError::Io { path, .. } if path.ends_with(ADAPTER_SNAPSHOT_FILE)),
            "got {err:?}"
        );
    }

    #[test]
    fn effective_capabilities_corrupt_snapshot_reports_io() {
        // A snapshot that is not valid JSON surfaces an Io(InvalidData) error
        // rather than panicking.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let snap = reg.paths().agent_home(&name).join(ADAPTER_SNAPSHOT_FILE);
        std::fs::write(&snap, b"{ not valid json").unwrap();

        let err = reg.effective_capabilities("demo").unwrap_err();
        assert!(matches!(err, RegistryError::Io { .. }), "got {err:?}");
    }

    #[test]
    fn adapter_snapshot_round_trips_through_json() {
        // F3: the persisted snapshot carries the FULL per-OS declaration and
        // round-trips (kind, metering source, manifest path, declaration).
        use hekma_adapter_api::{Capability, SupportLevel};
        let declaration = CapabilityDeclaration::new()
            .with(Capability::Pause, OsId::Linux, SupportLevel::Guaranteed)
            .with(Capability::Pause, OsId::Windows, SupportLevel::BestEffort)
            .with(
                Capability::Interaction,
                OsId::Macos,
                SupportLevel::Guaranteed,
            );
        // The resolved `start` launch is snapshotted alongside the declaration.
        let launch = StartLaunch {
            exec: "the-agent".to_string(),
            args: vec!["--serve".to_string(), "--port".to_string(), "0".to_string()],
            env: std::collections::BTreeMap::from([("MODE".to_string(), "test".to_string())]),
        };
        let snapshot = AdapterSnapshot {
            kind: "demo".to_string(),
            metering_source: "self-reported".to_string(),
            manifest_path: Some("/some/adapter.toml".to_string()),
            declaration: declaration.clone(),
            // Persisted through the DTO (the live StartLaunch is non-Serialize).
            launch: Some(LaunchSnapshot::from(&launch)),
        };
        let json = serde_json::to_string_pretty(&snapshot).unwrap();
        let back: AdapterSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(back.kind, "demo");
        assert_eq!(back.metering_source, "self-reported");
        assert_eq!(back.manifest_path.as_deref(), Some("/some/adapter.toml"));
        // The full declaration survives, all three OS entries intact.
        assert_eq!(back.declaration, declaration);
        assert_eq!(
            back.declaration.support(Capability::Pause, OsId::Windows),
            SupportLevel::BestEffort
        );
        // The launch (exec + args + env) survives the full StartLaunch → DTO →
        // JSON → DTO → StartLaunch round-trip.
        assert_eq!(back.launch.map(StartLaunch::from), Some(launch));
    }

    #[test]
    fn adapter_snapshot_without_launch_field_deserializes_to_none() {
        // Backward compat: a snapshot written BEFORE the `launch` field existed has
        // no `launch` key. It must deserialize to `None` (never a hard parse error)
        // so the start path falls back to re-reading the manifest, exactly as it
        // did before this change. Simulate a legacy file by serializing a snapshot
        // and dropping the `launch` key.
        let declaration = CapabilityDeclaration::new().with(
            Capability::Pause,
            OsId::Linux,
            SupportLevel::Guaranteed,
        );
        let snapshot = AdapterSnapshot {
            kind: "demo".to_string(),
            metering_source: "self-reported".to_string(),
            manifest_path: Some("/some/adapter.toml".to_string()),
            declaration,
            launch: Some(LaunchSnapshot {
                exec: "x".to_string(),
                args: Vec::new(),
                env: std::collections::BTreeMap::new(),
            }),
        };
        let mut value = serde_json::to_value(&snapshot).unwrap();
        value.as_object_mut().unwrap().remove("launch");
        let back: AdapterSnapshot = serde_json::from_value(value).unwrap();
        assert_eq!(back.kind, "demo");
        assert!(
            back.launch.is_none(),
            "an absent launch key must deserialize to None (fallback to re-read)"
        );
    }

    #[test]
    fn effective_capabilities_projects_at_read_time_not_register_time() {
        // F3: a snapshot persisted with a FULL declaration whose pause level
        // differs on every modeled OS must project onto the CURRENTLY running OS
        // at read time — never a level frozen to some other (registering) OS.
        // We hand-write the snapshot (simulating "registered as if on any OS")
        // and confirm effective_capabilities returns the current-OS level.
        use hekma_adapter_api::{Capability, SupportLevel};
        let (_tmp, reg) = open_temp();
        // Register normally to create the row + home, then overwrite the snapshot
        // with a full declaration that distinguishes every OS.
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        let declaration = CapabilityDeclaration::new()
            .with(Capability::Pause, OsId::Linux, SupportLevel::Guaranteed)
            .with(Capability::Pause, OsId::Macos, SupportLevel::BestEffort)
            .with(Capability::Pause, OsId::Windows, SupportLevel::Unsupported);
        let snapshot = AdapterSnapshot {
            kind: "demo".to_string(),
            metering_source: "self-reported".to_string(),
            manifest_path: None,
            declaration,
            launch: None,
        };
        let snap_path = reg.adapter_snapshot_path(&name);
        std::fs::write(&snap_path, serde_json::to_string_pretty(&snapshot).unwrap()).unwrap();

        let eff = reg.effective_capabilities("demo").unwrap();
        assert_eq!(eff.os, OsId::current(), "projection is for the running OS");
        // The pause level returned must equal the current OS's declared level —
        // proving the projection happened at read time from the full map.
        let expected = match OsId::current() {
            OsId::Linux => SupportLevel::Guaranteed,
            OsId::Macos => SupportLevel::BestEffort,
            OsId::Windows => SupportLevel::Unsupported,
            OsId::Other => SupportLevel::Unsupported,
        };
        let pause = eff
            .entries
            .iter()
            .find(|(c, _)| *c == Capability::Pause)
            .map(|(_, l)| *l);
        // On Other, pause has no entry → not present; on modeled OSes it matches.
        if OsId::current() == OsId::Other {
            assert!(pause.is_none() || pause == Some(SupportLevel::Unsupported));
        } else {
            assert_eq!(pause, Some(expected), "read-time projection for current OS");
        }
    }

    #[test]
    fn effective_support_reads_the_current_os_pause_level_at_read_time() {
        // AC5 (1-5): effective_support projects the FULL persisted declaration
        // onto OsId::current() at READ time. Overwrite the snapshot with a
        // declaration that distinguishes every OS and assert the current OS's
        // level is returned — proving it is read, not re-derived or frozen.
        use hekma_adapter_api::{Capability, SupportLevel};
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        let declaration = CapabilityDeclaration::new()
            .with(Capability::Pause, OsId::Linux, SupportLevel::Guaranteed)
            .with(Capability::Pause, OsId::Macos, SupportLevel::Guaranteed)
            .with(Capability::Pause, OsId::Windows, SupportLevel::BestEffort);
        let snapshot = AdapterSnapshot {
            kind: "demo".to_string(),
            metering_source: "self-reported".to_string(),
            manifest_path: None,
            declaration,
            launch: None,
        };
        std::fs::write(
            reg.adapter_snapshot_path(&name),
            serde_json::to_string_pretty(&snapshot).unwrap(),
        )
        .unwrap();

        let level = reg.effective_support(&name, Capability::Pause).unwrap();
        let expected = match OsId::current() {
            OsId::Linux | OsId::Macos => SupportLevel::Guaranteed,
            OsId::Windows => SupportLevel::BestEffort,
            OsId::Other => SupportLevel::Unsupported,
        };
        assert_eq!(level, expected, "read-time projection for the current OS");
    }

    #[test]
    fn effective_support_defaults_to_unsupported_when_capability_absent_for_this_os() {
        // AC5/AC3 default: a declaration that omits pause for the current OS
        // projects to Unsupported (the honest default that drives fail-fast).
        use hekma_adapter_api::{Capability, SupportLevel};
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        // Declare pause only for OsId::Other so no modeled host has an entry.
        let declaration = CapabilityDeclaration::new().with(
            Capability::Interaction,
            OsId::current(),
            SupportLevel::Guaranteed,
        );
        let snapshot = AdapterSnapshot {
            kind: "demo".to_string(),
            metering_source: "self-reported".to_string(),
            manifest_path: None,
            declaration,
            launch: None,
        };
        std::fs::write(
            reg.adapter_snapshot_path(&name),
            serde_json::to_string_pretty(&snapshot).unwrap(),
        )
        .unwrap();

        let level = reg.effective_support(&name, Capability::Pause).unwrap();
        assert_eq!(level, SupportLevel::Unsupported);
    }

    // ---- Story 2-1: unified layered config through path authority ----

    #[test]
    fn engine_defaults_layer_parses_and_is_empty_in_2_1() {
        // Review decision #1: the embedded engine defaults parse (compile-time
        // constant) but ship EMPTY — config no longer seeds restart.policy (the
        // reaper owns the policy default via RestartPolicy::default, not config).
        let layer = engine_defaults_layer().unwrap();
        assert!(layer.is_empty(), "engine defaults must be empty in 2-1");
        let eff = config::resolve([
            layer,
            ConfigLayer::empty(),
            ConfigLayer::empty(),
            ConfigLayer::empty(),
        ]);
        assert!(eff.is_empty());
        assert_eq!(eff.value("restart.policy"), None);
    }

    #[test]
    fn set_config_then_effective_config_reflects_it_at_the_instance_layer() {
        // AC-A/AC10 round trip: set a known key, then the effective config shows
        // it tagged as the INSTANCE layer (beating the engine default).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        reg.set_config(&name, "model", "gpt-4").unwrap();
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        let r = eff.get("model").unwrap();
        assert_eq!(r.value, toml::Value::String("gpt-4".into()));
        assert_eq!(r.source, SourceLayer::Instance);
    }

    #[test]
    fn resolve_secrets_maps_only_secret_leaves_to_resolved_cleartext() {
        // Story 2-4 (AC5/AC9): resolve_secrets returns the resolved cleartext for a
        // `secret:NAME` leaf (env resolver) and IGNORES non-secret leaves. The
        // effective config's display() still MASKS the secret leaf (delivery vs
        // display diverge). Uses a unique env-var name (in-process env is global).
        let env_key = "KTESIO_REG_SECRET_TEST_KEY";
        let prev = std::env::var_os(env_key);
        std::env::set_var(env_key, "resolved-cleartext");

        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        reg.set_config(&name, "model", &format!("secret:{env_key}"))
            .unwrap();
        reg.set_config(&name, "agent.plain", "visible").unwrap();

        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        // display() masks the secret leaf, leaves the plain leaf alone.
        assert_eq!(eff.value_display("model").as_deref(), Some("secret:****"));
        assert_eq!(eff.value_display("agent.plain").as_deref(), Some("visible"));

        // resolve_secrets returns the CLEARTEXT for the secret leaf ONLY.
        let secrets = reg.resolve_secrets(&eff).unwrap();
        assert_eq!(
            secrets.get("model").map(|s| s.expose_secret()),
            Some("resolved-cleartext")
        );
        assert!(!secrets.contains_key("agent.plain"), "only secret leaves");

        // reveal_secrets returns the same cleartext as plain strings for the read.
        let revealed = reg.reveal_secrets(&name, ConfigLayer::empty()).unwrap();
        assert_eq!(
            revealed.get("model").map(String::as_str),
            Some("resolved-cleartext")
        );

        match prev {
            Some(v) => std::env::set_var(env_key, v),
            None => std::env::remove_var(env_key),
        }
    }

    #[test]
    fn resolve_secrets_walks_past_non_string_leaves_without_failing_the_start() {
        // resolve_secrets iterates EVERY leaf of the effective config on EVERY
        // start, and only a STRING leaf can be a `secret:` reference. Non-string
        // leaves are not exotic — a budgeted instance has integer token ceilings
        // and a boolean-ish flag is a hand-edit away — so the skip arm is on the
        // hot start path for ordinary configs. If it mis-handled them, budgeting an
        // agent would break starting it. Assert the walk both SKIPS them and still
        // finds a secret sitting after them in dotted-key order.
        let env_key = "KTESIO_REG_NON_STRING_LEAF_TEST_KEY";
        let prev = std::env::var_os(env_key);
        std::env::set_var(env_key, "resolved-cleartext");

        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        reg.set_config(&name, "model", &format!("secret:{env_key}"))
            .unwrap();
        // `set_config` stores every value as a TOML string, so a genuine
        // non-string leaf has to come from parsed TOML — exactly how a
        // hand-edited config.toml or a kind-default layer supplies one.
        // `budget.*` sorts BEFORE `model`, so it is walked first.
        let typed = ConfigLayer::parse(
            SourceLayer::InvocationOverride,
            "<test>",
            "[budget.tokens]\ncumulative = 500\n",
        )
        .unwrap();

        let eff = reg.effective_config(&name, typed).unwrap();
        // The ceiling really is a non-string leaf (not a quoted "500"), otherwise
        // this test would not exercise the skip at all.
        assert!(
            matches!(
                eff.value("budget.tokens.cumulative"),
                Some(toml::Value::Integer(500))
            ),
            "expected an integer leaf, got {:?}",
            eff.value("budget.tokens.cumulative")
        );

        let secrets = reg.resolve_secrets(&eff).unwrap();
        assert_eq!(
            secrets.get("model").map(|s| s.expose_secret()),
            Some("resolved-cleartext")
        );
        assert!(
            !secrets.contains_key("budget.tokens.cumulative"),
            "a non-string leaf must contribute nothing to the secret map"
        );

        match prev {
            Some(v) => std::env::set_var(env_key, v),
            None => std::env::remove_var(env_key),
        }
    }

    #[test]
    fn resolve_secrets_unresolved_is_a_typed_error_naming_the_name() {
        // A `secret:NAME` unresolved by env + the (absent) secrets file is a typed
        // SecretError::Unresolved naming NAME + resolvers, NEVER a value; reveal
        // surfaces it as ConfigError::SecretReveal.
        let env_key = "KTESIO_REG_UNSET_SECRET_KEY_XYZ";
        std::env::remove_var(env_key);
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        reg.set_config(&name, "model", &format!("secret:{env_key}"))
            .unwrap();
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();

        let err = reg.resolve_secrets(&eff).unwrap_err();
        assert!(err.to_string().contains(env_key), "names NAME: {err}");

        // reveal surfaces the SecretReveal config error (a read diagnostic).
        let rev_err = reg.reveal_secrets(&name, ConfigLayer::empty()).unwrap_err();
        assert!(
            matches!(rev_err, ConfigError::SecretReveal { .. }),
            "got {rev_err:?}"
        );
    }

    #[test]
    fn set_config_instance_beats_invocation_and_records_provenance() {
        // AC-A end-to-end through the engine: set `model` at the instance layer;
        // with NO overrides it resolves from the instance layer (tagged Instance),
        // and an invocation override for the same key beats it (tagged
        // InvocationOverride). (Engine + kind defaults are empty in 2-1, so
        // instance-vs-override is the precedence pair observable via the engine;
        // the full 4-layer precedence is covered by the pure-resolver tests.)
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        reg.set_config(&name, "model", "instance-model").unwrap();
        let plain = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        let r = plain.get("model").unwrap();
        assert_eq!(r.value, toml::Value::String("instance-model".into()));
        assert_eq!(r.source, SourceLayer::Instance);

        let overrides =
            ConfigLayer::parse(SourceLayer::InvocationOverride, "<ov>", "model = \"ov\"").unwrap();
        let overridden = reg.effective_config(&name, overrides).unwrap();
        let r = overridden.get("model").unwrap();
        assert_eq!(r.value, toml::Value::String("ov".into()));
        assert_eq!(r.source, SourceLayer::InvocationOverride);
    }

    #[test]
    fn set_config_unknown_key_is_rejected_and_config_is_byte_unchanged() {
        // AC-B atomicity: a rejected write persists NOTHING — the on-disk
        // config.toml is byte-identical before and after.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let path = reg.paths().instance_config(&name);
        let before = std::fs::read(&path).unwrap();

        let err = reg.set_config(&name, "notakey", "x").unwrap_err();
        assert!(matches!(err, ConfigError::UnknownKey { key, .. } if key == "notakey"));

        let after = std::fs::read(&path).unwrap();
        assert_eq!(
            before, after,
            "rejected write must leave config byte-unchanged"
        );
    }

    // ---- Story 11-2: AI-24 (atomic set_config) + AI-33 (secret→flag steering) ----

    /// Story 11-2 (AI-33): register a manifest adapter whose `[config.model]`
    /// maps onto a FLAG target — the shape the set-time steering fires on (the
    /// native `mock` maps `model` → env `MODEL`, the quiet path).
    fn register_flag_target_instance(reg: &Registry, name: &str, manifest_dir: &Path) {
        let body = format!(
            "contract_version = \"1.0.0\"\n\n\
             [adapter]\nkind = \"{name}\"\n\n\
             [lifecycle.start]\nexec = \"the-agent\"\n\n\
             [capabilities.interaction]\nlinux = \"guaranteed\"\nmacos = \"guaranteed\"\nwindows = \"guaranteed\"\n\n\
             [metering]\nsource = \"self-reported\"\n\n\
             [config.model]\nflag = \"--model\"\n"
        );
        std::fs::write(manifest_dir.join("adapter.toml"), body).unwrap();
        reg.register_with_adapter(name, &AdapterRef::Manifest(manifest_dir.to_path_buf()))
            .unwrap();
    }

    // NOTE (review-1 patch 5 follow-up): the set_config WRITE-failure shape
    // (forced write error -> old bytes intact, no temp residue, typed
    // MalformedLayer) is pinned in
    // `crates/hekma-engine/tests/atomic_config_writes.rs`
    // (`config_set_write_failure_leaves_old_bytes_and_no_temp_residue`,
    // unix-gated: the injection needs a read-only home directory). The
    // temp-path-planting injection this in-module test used cannot predict the
    // review-1 collision-safe temp name (`<file>.tmp-<pid>-<tid>-<seq>`), and
    // dir-at-target here would trip the earlier READ arm instead of the write.

    #[test]
    fn set_config_secret_on_flag_target_warns_but_succeeds() {
        // AI-33 (the positive): a `secret:NAME` value on a FLAG-targeted key set
        // SUCCEEDS (warn-only) and the returned warnings name the key + the
        // argv-leak risk + the env/file alternative. The value still persists.
        let (_tmp, reg) = open_temp();
        let manifest = TempDir::new().unwrap();
        register_flag_target_instance(&reg, "flgsec", manifest.path());
        let name = InstanceName::new("flgsec").unwrap();

        let warnings = reg.set_config(&name, "model", "secret:MY_SECRET").unwrap();
        assert_eq!(warnings.len(), 1, "exactly one steering warning");
        assert!(
            warnings[0].contains("model"),
            "names the config key with the steering warning"
        );
        assert!(
            warnings[0].contains("FLAG"),
            "names the flag-target leak risk"
        );
        assert!(
            warnings[0].contains("env") && warnings[0].contains("file"),
            "names the env/file alternative"
        );

        // The value is persisted as the reference (the write is unaffected).
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        assert_eq!(
            eff.value("model"),
            Some(&toml::Value::String("secret:MY_SECRET".into()))
        );
    }

    #[test]
    fn set_config_stays_quiet_without_a_secret_flag_combination() {
        // AI-33 (the quiet paths — the common case must stay silent): a plain
        // value on a flag-targeted key, a secret on an ENV-targeted key (the
        // mock maps model → env MODEL), a secret on a pass-through key (delivered
        // to env by tail regardless of any rule), and a secret on an unmapped
        // documented key (Decision 6) all warn NOTHING.
        let (_tmp, reg) = open_temp();
        let manifest = TempDir::new().unwrap();
        register_flag_target_instance(&reg, "flgq", manifest.path());
        let flag_name = InstanceName::new("flgq").unwrap();
        reg.register("mck", "mock").unwrap();
        let mock_name = InstanceName::new("mck").unwrap();

        assert!(
            reg.set_config(&flag_name, "model", "plain-value")
                .unwrap()
                .is_empty(),
            "a non-secret value on a flag target is quiet"
        );
        assert!(
            reg.set_config(&mock_name, "model", "secret:QUIET_ENV")
                .unwrap()
                .is_empty(),
            "a secret on an env target is quiet"
        );
        assert!(
            reg.set_config(&flag_name, "agent.TAIL", "secret:QUIET_PT")
                .unwrap()
                .is_empty(),
            "a secret on a pass-through key is quiet (delivered to env by tail)"
        );
        assert!(
            reg.set_config(
                &flag_name,
                "metering.upstream_base_url",
                "secret:QUIET_UNMAPPED"
            )
            .unwrap()
            .is_empty(),
            "a secret on a known key the adapter maps NOWHERE is quiet (Decision 6 no-op)"
        );
    }

    #[test]
    fn set_config_steering_stays_quiet_when_facts_degrade() {
        // AI-33 degradation contract: steering is BEST-EFFORT and must never
        // fail (or complicate) an otherwise-valid write. Sabotage the two
        // facts it consults AFTER registration — (a) the adapter.json snapshot
        // becomes unreadable, (b) the manifest referenced by a snapshot turns
        // into garbage TOML — and the secret-onto-flag-target write still
        // SUCCEEDS with ZERO warnings (the honest degraded answer: no facts,
        // no steering), and the value still persists.
        let (_tmp, reg) = open_temp();

        // (a) unreadable adapter.json: pre-register the flag-target instance,
        // then plant a DIRECTORY at the snapshot path.
        let manifest = TempDir::new().unwrap();
        register_flag_target_instance(&reg, "snpgone", manifest.path());
        let snap_name = InstanceName::new("snpgone").unwrap();
        let snapshot_path = reg.paths().agent_home(&snap_name).join("adapter.json");
        std::fs::remove_file(&snapshot_path).unwrap();
        std::fs::create_dir(&snapshot_path).unwrap();
        let warnings = reg
            .set_config(&snap_name, "model", "secret:SOME_SECRET")
            .unwrap();
        assert!(
            warnings.is_empty(),
            "an unreadable snapshot yields no steering"
        );
        let eff = reg
            .effective_config(&snap_name, ConfigLayer::empty())
            .unwrap();
        assert_eq!(
            eff.value("model"),
            Some(&toml::Value::String("secret:SOME_SECRET".into()))
        );

        // (b) manifest garbage: register a SECOND instance sharing the same
        // manifest DIRECTORY, then corrupt the shared adapter.toml in place.
        // The steering resolve re-reads the manifest; a from_toml_str failure
        // is LaunchResolveError::ManifestUnreadable — quiet, per the contract.
        register_flag_target_instance(&reg, "mfnbad", manifest.path());
        let mfn_name = InstanceName::new("mfnbad").unwrap();
        std::fs::write(manifest.path().join("adapter.toml"), b"not = [valid toml").unwrap();
        let warnings = reg
            .set_config(&mfn_name, "model", "secret:SOME_SECRET")
            .unwrap();
        assert!(
            warnings.is_empty(),
            "a corrupted manifest yields no steering"
        );
        let eff = reg
            .effective_config(&mfn_name, ConfigLayer::empty())
            .unwrap();
        assert_eq!(
            eff.value("model"),
            Some(&toml::Value::String("secret:SOME_SECRET".into()))
        );
    }

    #[test]
    fn set_config_agent_pass_through_key_round_trips_verbatim() {
        // AC7: an agent.* key writes successfully and round-trips verbatim at the
        // instance layer (no native mapping — that is 2-2).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        reg.set_config(&name, "agent.custom_flag", "verbatim-value")
            .unwrap();
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        let r = eff.get("agent.custom_flag").unwrap();
        assert_eq!(r.value, toml::Value::String("verbatim-value".into()));
        assert_eq!(r.source, SourceLayer::Instance);
    }

    #[test]
    fn set_config_preserves_sibling_keys_deep_set() {
        // AC4/AC-B: setting a scalar (model), then a nested agent.* key, then a
        // SIBLING under the same nested table preserves all three — the deep dotted
        // set does not clobber siblings, and neither does re-serialization.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        reg.set_config(&name, "model", "gpt-4").unwrap();
        reg.set_config(&name, "agent.tools.web", "on").unwrap();
        reg.set_config(&name, "agent.tools.shell", "off").unwrap();

        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        assert_eq!(
            eff.value("model"),
            Some(&toml::Value::String("gpt-4".into()))
        );
        // Both nested siblings survive (deep per-leaf set).
        assert_eq!(
            eff.value("agent.tools.web"),
            Some(&toml::Value::String("on".into()))
        );
        assert_eq!(
            eff.value("agent.tools.shell"),
            Some(&toml::Value::String("off".into()))
        );
    }

    #[test]
    fn set_config_child_under_existing_scalar_fails_closed_byte_unchanged() {
        // Review patch #3: `set agent.a v1` then `set agent.a.b v2` would destroy
        // the scalar `agent.a` — instead it FAILS CLOSED with WriteShapeConflict
        // (naming the conflicting ancestor) and the on-disk config is byte-unchanged.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        reg.set_config(&name, "agent.a", "v1").unwrap();
        let path = reg.paths().instance_config(&name);
        let before = std::fs::read(&path).unwrap();

        let err = reg.set_config(&name, "agent.a.b", "v2").unwrap_err();
        match err {
            ConfigError::WriteShapeConflict {
                key,
                conflicting_ancestor,
            } => {
                assert_eq!(key, "agent.a.b");
                assert_eq!(conflicting_ancestor, "agent.a");
            }
            other => panic!("expected WriteShapeConflict, got {other:?}"),
        }
        // AC-B atomicity: nothing persisted — the scalar agent.a survives intact.
        let after = std::fs::read(&path).unwrap();
        assert_eq!(
            before, after,
            "failed write must leave config byte-unchanged"
        );
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        assert_eq!(
            eff.value("agent.a"),
            Some(&toml::Value::String("v1".into()))
        );
        assert_eq!(eff.value("agent.a.b"), None);
    }

    #[test]
    fn set_config_rejects_empty_dotted_segment_byte_unchanged() {
        // Patch #5 at the write API: an empty-segment key is rejected and nothing
        // is persisted.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let path = reg.paths().instance_config(&name);
        let before = std::fs::read(&path).unwrap();

        let err = reg.set_config(&name, "agent..b", "v").unwrap_err();
        assert!(matches!(err, ConfigError::UnknownKey { key, .. } if key == "agent..b"));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn effective_config_filters_the_seeded_name_identity_key() {
        // Review patch #4: materialize_home seeds `name = "<instance>"` into
        // config.toml; the resolved effective config must NOT surface it as a
        // settable key (it is identity, and `config set … name …` is rejected).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        // The on-disk file still has it (a human-readable marker)...
        let body = std::fs::read_to_string(reg.paths().instance_config(&name)).unwrap();
        assert!(
            body.contains("name = \"demo\""),
            "seed still on disk: {body}"
        );
        // ...but the resolved view filters it out.
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        assert_eq!(eff.value("name"), None, "identity key must not be surfaced");
        // And `config set … name …` is rejected as unknown (coherent now).
        assert!(matches!(
            reg.set_config(&name, "name", "renamed").unwrap_err(),
            ConfigError::UnknownKey { .. }
        ));
    }

    #[test]
    fn effective_config_threads_invocation_overrides_strongest() {
        // Decision 8 + AC-A: an invocation-override layer beats the instance
        // layer for the same key.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        reg.set_config(&name, "model", "instance-model").unwrap();

        let overrides = ConfigLayer::parse(
            SourceLayer::InvocationOverride,
            "<ov>",
            "model = \"override-model\"",
        )
        .unwrap();
        let eff = reg.effective_config(&name, overrides).unwrap();
        let r = eff.get("model").unwrap();
        assert_eq!(r.value, toml::Value::String("override-model".into()));
        assert_eq!(r.source, SourceLayer::InvocationOverride);
    }

    // ---- set_config's per-instance write lock (story 11-2 serialization) ----
    //
    // The lock arms live here because the fault is FILESYSTEM-shaped: the
    // lock's residue path is unusable, or a second writer holds the advisory
    // lock across the engine's bounded wait. Both must surface the typed
    // `ConfigError::Store` naming the lock (never hang, never write).

    #[test]
    fn set_config_fails_closed_when_the_config_write_lock_path_is_unusable() {
        // Plant a DIRECTORY at the per-instance lock residue path: the
        // open-or-create fails, and the write must fail closed with the typed
        // Store error naming the lock — never touching the instance config
        // (reject before side effect, the AI-24 atomicity discipline).
        let (_tmp, reg) = open_temp();
        reg.register("lockgone", "mock").unwrap();
        let name = InstanceName::new("lockgone").unwrap();
        let lock_path = reg.paths().instance_config_lock(&name);
        std::fs::create_dir(&lock_path).unwrap();
        let config_path = reg.paths().instance_config(&name);
        let before = std::fs::read(&config_path).unwrap();

        let err = reg.set_config(&name, "model", "claude-op").unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::Store { name, detail, .. }
                    if name == "lockgone"
                        && detail.contains("could not open the config write lock")
            ),
            "an unusable lock path must fail the write with the typed Store error naming the lock"
        );
        assert_eq!(
            std::fs::read(&config_path).unwrap(),
            before,
            "a failed lock acquisition must leave the instance config byte-unchanged"
        );
    }

    #[test]
    fn set_config_times_out_against_a_held_write_lock_and_succeeds_after_release() {
        // A second writer holds the advisory lock: the engine's bounded wait
        // (the store's BUSY_TIMEOUT_MS discipline) surfaces the typed Store
        // error naming the lock without writing, and the SAME write succeeds
        // once the holder releases — the OS owns the lock, so the residue
        // file left behind is inert for the next writer.
        let (_tmp, reg) = open_temp();
        reg.register("lockheld", "mock").unwrap();
        let name = InstanceName::new("lockheld").unwrap();
        let lock_path = reg.paths().instance_config_lock(&name);
        let holder = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .unwrap();
        holder.try_lock().unwrap();
        let config_path = reg.paths().instance_config(&name);
        let before = std::fs::read(&config_path).unwrap();

        // Pin the TIMEOUT arm exactly (not any lock-flavored detail) and that
        // the engine WAITED on the holder instead of failing fast: the
        // WouldBlock retry loop must run out its BUSY_TIMEOUT_MS deadline
        // (the timeout wording is engine-written, identical on every OS —
        // no errno reaches it). Lower bound only: a slow runner stretches
        // the wait, never shrinks it below half the budget.
        let started = std::time::Instant::now();
        let err = reg.set_config(&name, "model", "claude-op").unwrap_err();
        let waited = started.elapsed();
        assert!(
            matches!(
                &err,
                ConfigError::Store { name, detail, .. }
                    if name == "lockheld"
                        && detail.contains("timed out waiting for the config write lock")
            ),
            "a held lock must time out with the typed Store error naming the lock"
        );
        assert!(
            waited >= std::time::Duration::from_millis(crate::store::BUSY_TIMEOUT_MS / 2),
            "the held lock must be waited on, not failed fast (waited {waited:?})"
        );
        assert_eq!(
            std::fs::read(&config_path).unwrap(),
            before,
            "the timed-out write must leave the instance config byte-unchanged"
        );

        // Release: the retry acquires the lock through the SAME residue file
        // and the value persists (the lock, never the content, decides).
        drop(holder);
        reg.set_config(&name, "model", "claude-op").unwrap();
        let after = std::fs::read_to_string(&config_path).unwrap();
        assert!(
            after.contains("claude-op"),
            "the retried write must persist the value after the holder releases"
        );
    }

    // ---- Story 19-2 (FR-49): block refusal on an unreadable metering source ----
    // Deliberately its own banner, outside the write-lock section above: this
    // is the fail-closed money-config refusal, not a lock fault (it never
    // touches the lock and asserts `ConfigError::InvalidValue`). Sibling
    // block-refusal pins: the supervisor's
    // `the_config_write_refuses_block_on_an_instance_without_a_listener`
    // (domain/supervisor/tests.rs) and the CLI-level
    // `config_set_refuses_block_on_a_self_reported_instance_naming_the_source`
    // (crates/hekma/tests/agent_cli.rs).
    #[test]
    fn set_config_refuses_block_when_the_metering_source_cannot_be_read() {
        // FR-49 fail-closed leg: `budget.breach_action = block` on an instance
        // whose resolved metering source is UNREADABLE (a degraded
        // registration snapshot) is refused with the remediation reason —
        // money config is never accepted on a guess — and nothing is written.
        let (_tmp, reg) = open_temp();
        let manifest = TempDir::new().unwrap();
        register_flag_target_instance(&reg, "blkbad", manifest.path());
        let name = InstanceName::new("blkbad").unwrap();
        let snapshot_path = reg.paths().agent_home(&name).join("adapter.json");
        std::fs::remove_file(&snapshot_path).unwrap();
        std::fs::create_dir(&snapshot_path).unwrap();
        let config_path = reg.paths().instance_config(&name);
        let before = std::fs::read(&config_path).unwrap();

        let err = reg
            .set_config(&name, "budget.breach_action", "block")
            .unwrap_err();
        assert!(
            matches!(
                &err,
                ConfigError::InvalidValue { key, value, reason, .. }
                    if key == "budget.breach_action"
                        && value == "block"
                        && reason.contains("could not be read")
                        && reason.contains("pause, stop or warn")
            ),
            "an unreadable metering source must refuse block with the remediation reason"
        );
        assert_eq!(
            std::fs::read(&config_path).unwrap(),
            before,
            "the refused write must leave the instance config byte-unchanged"
        );
    }

    // ---- Story 2-3: the persisted effective-config snapshot (AC5/AC7, AD-9/AD-6) ----

    #[test]
    fn effective_config_snapshot_dto_has_one_entry_per_leaf_with_value_and_source() {
        // The DTO built from a multi-layer EffectiveConfig carries every resolved
        // leaf (rendered value via the ONE display path + its source-layer label)
        // and the schema version. Instance beats kind for the same key; a sibling
        // from the weaker layer survives with its own provenance.
        let layers = [
            config::ConfigLayer::empty(),
            config::ConfigLayer::parse(
                SourceLayer::KindDefault,
                "<k>",
                "[a]\nb = \"kind-b\"\nc = \"kind-c\"\n",
            )
            .unwrap(),
            config::ConfigLayer::parse(SourceLayer::Instance, "<i>", "[a]\nb = \"inst-b\"\n")
                .unwrap(),
            config::ConfigLayer::empty(),
        ];
        let eff = config::resolve(layers);
        let snap = EffectiveConfigSnapshot::from_effective(&eff);
        assert_eq!(
            snap.schema_version,
            EFFECTIVE_CONFIG_SNAPSHOT_SCHEMA_VERSION
        );
        // Two leaves: a.b (instance) and a.c (kind), sorted by key.
        assert_eq!(snap.entries.len(), 2);
        let ab = snap.entries.iter().find(|e| e.key == "a.b").unwrap();
        assert_eq!(ab.value, "inst-b"); // rendered bare via display()
        assert_eq!(ab.source, SourceLayer::Instance);
        let ac = snap.entries.iter().find(|e| e.key == "a.c").unwrap();
        assert_eq!(ac.value, "kind-c");
        assert_eq!(ac.source, SourceLayer::KindDefault);
    }

    #[test]
    fn effective_config_snapshot_round_trips_through_json() {
        // The snapshot serializes to JSON and parses back identically; the source
        // label is the kebab-case wire form (SourceLayer serde) and the value is
        // the rendered string (a non-string scalar renders in TOML inline form).
        let eff = config::resolve([
            config::ConfigLayer::parse(SourceLayer::EngineDefault, "<e>", "n = 42\n").unwrap(),
            config::ConfigLayer::empty(),
            config::ConfigLayer::parse(SourceLayer::Instance, "<i>", "model = \"gpt-4\"\n")
                .unwrap(),
            config::ConfigLayer::empty(),
        ]);
        let snap = EffectiveConfigSnapshot::from_effective(&eff);
        let json = serde_json::to_string_pretty(&snap).unwrap();
        // The kebab-case source label appears in the wire form.
        assert!(json.contains("\"instance\""), "json={json}");
        assert!(json.contains("\"engine-default\""), "json={json}");
        // A non-string scalar renders in inline form via display().
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let n = value["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == "n")
            .unwrap();
        assert_eq!(n["value"], serde_json::json!("42"));
        assert_eq!(n["source"], serde_json::json!("engine-default"));
    }

    #[test]
    fn write_effective_config_snapshot_writes_to_path_authority_and_parses_back() {
        // The writer persists the snapshot at EnginePaths::effective_config_snapshot
        // (path authority — the engine is the sole writer); the file parses back and
        // carries the resolved leaf tagged with its source layer.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        reg.set_config(&name, "model", "claude-opus").unwrap();

        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        reg.write_effective_config_snapshot(&name, &eff).unwrap();

        let path = reg.paths().effective_config_snapshot(&name);
        assert!(path.is_file(), "the snapshot file should exist at {path:?}");
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(value["schema_version"], serde_json::json!(1));
        let model = value["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == "model")
            .unwrap();
        assert_eq!(model["value"], serde_json::json!("claude-opus"));
        assert_eq!(model["source"], serde_json::json!("instance"));
    }

    #[test]
    fn write_effective_config_snapshot_overwrites_in_place() {
        // AC7: the snapshot is OVERWRITTEN each write, always reflecting the latest
        // resolved config — never a stale earlier resolution.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();

        reg.set_config(&name, "model", "first").unwrap();
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        reg.write_effective_config_snapshot(&name, &eff).unwrap();

        reg.set_config(&name, "model", "second").unwrap();
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        reg.write_effective_config_snapshot(&name, &eff).unwrap();

        let path = reg.paths().effective_config_snapshot(&name);
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let model = value["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == "model")
            .unwrap();
        assert_eq!(
            model["value"],
            serde_json::json!("second"),
            "the snapshot must reflect the latest resolved value (overwrite)"
        );
    }

    #[test]
    fn write_effective_config_snapshot_write_failure_is_typed_not_panic() {
        // AC6: a snapshot-write failure surfaces a typed RegistryError::SnapshotWrite
        // naming the instance + path (never a panic). Force the write to fail by
        // making the snapshot path a DIRECTORY (std::fs::write on a dir errors).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let path = reg.paths().effective_config_snapshot(&name);
        std::fs::create_dir(&path).unwrap();

        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        let err = reg
            .write_effective_config_snapshot(&name, &eff)
            .unwrap_err();
        match err {
            RegistryError::SnapshotWrite {
                name: n, path: p, ..
            } => {
                assert_eq!(n, "demo");
                assert!(p.ends_with("effective-config.json"), "path={p}");
            }
            other => panic!("expected SnapshotWrite, got {other:?}"),
        }
    }

    #[test]
    fn config_ops_on_unknown_instance_are_not_found() {
        let (_tmp, reg) = open_temp();
        let ghost = InstanceName::new("ghost").unwrap();
        assert!(matches!(
            reg.effective_config(&ghost, ConfigLayer::empty()).unwrap_err(),
            ConfigError::NotFound { name } if name == "ghost"
        ));
        assert!(matches!(
            reg.set_config(&ghost, "model", "x").unwrap_err(),
            ConfigError::NotFound { name } if name == "ghost"
        ));
    }

    #[test]
    fn config_ops_surface_a_store_error_without_leaking_registry_error() {
        // The require_instance Store arm: if the store read fails (table dropped),
        // both effective_config and set_config surface ConfigError::Store naming
        // the instance — never a RegistryError across the AD-1 boundary.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        reg.write(|store| {
            store.break_instance_reads_for_test();
            Ok(())
        })
        .unwrap();

        assert!(matches!(
            reg.effective_config(&name, ConfigLayer::empty()).unwrap_err(),
            ConfigError::Store { name: n, .. } if n == "demo"
        ));
        assert!(matches!(
            reg.set_config(&name, "model", "x").unwrap_err(),
            ConfigError::Store { name: n, .. } if n == "demo"
        ));
    }

    #[test]
    fn instance_config_layer_read_failure_is_a_typed_error_not_panic() {
        // instance_config_layer's non-NotFound read-failure arm: a config.toml
        // that is a DIRECTORY makes read_to_string fail with a non-NotFound error
        // → MalformedLayer, never a panic. This is the read arm BOTH config reads
        // funnel through, exercised via both entry points:
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let path = reg.paths().instance_config(&name);
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();

        // effective_config surfaces it (read at resolve time).
        let err = reg
            .effective_config(&name, ConfigLayer::empty())
            .unwrap_err();
        match err {
            ConfigError::MalformedLayer { layer, detail, .. } => {
                assert_eq!(layer, SourceLayer::Instance);
                assert!(detail.contains("could not read"), "detail={detail}");
            }
            other => panic!("expected MalformedLayer, got {other:?}"),
        }
        // set_config surfaces it too (it reads the current layer before writing) —
        // so a rejected write never blindly clobbers an unreadable config.
        let err = reg.set_config(&name, "model", "gpt-4").unwrap_err();
        assert!(
            matches!(err, ConfigError::MalformedLayer { .. }),
            "got {err:?}"
        );
    }

    #[test]
    fn kind_defaults_layer_is_empty_for_every_kind_in_2_1() {
        // Decision 2: no per-kind config defaults in 2-1 — every kind resolves to
        // an EMPTY layer (a valid "no defaults", not an error).
        assert!(kind_defaults_layer("mock").is_empty());
        assert!(kind_defaults_layer("anything-else").is_empty());
    }

    #[test]
    fn effective_config_reports_malformed_instance_layer_without_panic() {
        // AC8: a present-but-malformed config.toml surfaces MalformedLayer naming
        // the instance layer + path, never a panic.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let path = reg.paths().instance_config(&name);
        std::fs::write(&path, "this is = = not valid toml").unwrap();

        let err = reg
            .effective_config(&name, ConfigLayer::empty())
            .unwrap_err();
        match err {
            ConfigError::MalformedLayer { layer, path: p, .. } => {
                assert_eq!(layer, SourceLayer::Instance);
                assert!(p.ends_with("config.toml"), "path={p}");
            }
            other => panic!("expected MalformedLayer, got {other:?}"),
        }
    }

    #[test]
    fn effective_config_missing_instance_file_resolves_without_error() {
        // A registered instance whose config.toml was removed still RESOLVES
        // (the instance layer is treated as empty) rather than erroring. With the
        // engine + kind defaults both empty in 2-1 and no instance file, the
        // effective config is empty — but the read succeeds (no panic, no error).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        std::fs::remove_file(reg.paths().instance_config(&name)).unwrap();

        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        assert!(eff.is_empty());
        // A later-set key still resolves after the file is recreated by set_config.
        reg.set_config(&name, "model", "gpt-4").unwrap();
        let eff = reg.effective_config(&name, ConfigLayer::empty()).unwrap();
        assert_eq!(
            eff.value("model"),
            Some(&toml::Value::String("gpt-4".into()))
        );
    }

    #[test]
    fn set_dotted_creates_nested_tables_and_preserves_siblings() {
        // Unit-test the deep dotted set helper directly: a.b then a.c coexist;
        // setting a.b again overwrites only a.b. Each set returns Ok.
        let mut t = toml::value::Table::new();
        set_dotted(&mut t, "a.b", toml::Value::Integer(1)).unwrap();
        set_dotted(&mut t, "a.c", toml::Value::Integer(2)).unwrap();
        set_dotted(&mut t, "a.b", toml::Value::Integer(9)).unwrap();
        let a = t.get("a").unwrap().as_table().unwrap();
        assert_eq!(a.get("b"), Some(&toml::Value::Integer(9)));
        assert_eq!(a.get("c"), Some(&toml::Value::Integer(2)));
        // Overwriting a leaf with another leaf at the same key is fine.
        set_dotted(&mut t, "a.b", toml::Value::String("s".into())).unwrap();
        assert_eq!(
            t.get("a").unwrap().as_table().unwrap().get("b"),
            Some(&toml::Value::String("s".into()))
        );
    }

    #[test]
    fn set_dotted_fails_closed_on_scalar_intermediate_and_mutates_nothing() {
        // Review patch #3: nesting a child under an existing scalar returns
        // WriteShapeConflict (naming the conflicting ancestor) and mutates the
        // table NOT AT ALL — the scalar survives.
        let mut t = toml::value::Table::new();
        set_dotted(&mut t, "x", toml::Value::Integer(5)).unwrap();
        let err = set_dotted(&mut t, "x.y", toml::Value::Integer(6)).unwrap_err();
        match err {
            ConfigError::WriteShapeConflict {
                key,
                conflicting_ancestor,
            } => {
                assert_eq!(key, "x.y");
                assert_eq!(conflicting_ancestor, "x");
            }
            other => panic!("expected WriteShapeConflict, got {other:?}"),
        }
        // The scalar `x` is untouched (fail-closed, no partial mutation).
        assert_eq!(t.get("x"), Some(&toml::Value::Integer(5)));

        // A DEEPER conflict names the deepest scalar ancestor walked: a.b is a
        // scalar; setting a.b.c.d conflicts at a.b.
        let mut t2 = toml::value::Table::new();
        set_dotted(&mut t2, "a.b", toml::Value::Integer(1)).unwrap();
        let err = set_dotted(&mut t2, "a.b.c.d", toml::Value::Integer(2)).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::WriteShapeConflict { conflicting_ancestor, .. }
                if conflicting_ancestor == "a.b"
        ));
    }

    #[test]
    fn register_manifest_rejection_when_adapter_toml_is_a_directory() {
        // Defensive: if adapter.toml exists but is a directory, reading it fails
        // with an I/O error and is surfaced as ManifestUnreadable (its own
        // variant — F4), leaving no partial state.
        let (_tmp, reg) = open_temp();
        let manifest_dir = TempDir::new().unwrap();
        std::fs::create_dir(manifest_dir.path().join(crate::adapter::MANIFEST_FILE)).unwrap();
        let err = reg
            .register_with_adapter(
                "m",
                &AdapterRef::Manifest(manifest_dir.path().to_path_buf()),
            )
            .unwrap_err();
        assert!(
            matches!(&err, RegistryError::ManifestUnreadable { path, .. } if path.ends_with(crate::adapter::MANIFEST_FILE)),
            "got {err:?}"
        );
        assert!(reg.list().unwrap().is_empty());
    }

    // ---- Story 5-1: Memory Backing attach/detach/read (AD-11) ----

    /// Seed an instance in an arbitrary state directly into the store (no home
    /// materialization) — the exact `remove_running_without_force_is_rejected`
    /// pattern (DC-3: the guard is pure persisted-state validation).
    fn seed_in_state(reg: &Registry, n: &str, state: LifecycleState) -> InstanceName {
        let iname = InstanceName::new(n).unwrap();
        let now = now_rfc3339();
        reg.seed_instance(&AgentInstance {
            name: iname.clone(),
            kind: "mock".to_string(),
            state,
            agent_home: reg
                .paths()
                .agent_home(&iname)
                .to_string_lossy()
                .into_owned(),
            created_at: now.clone(),
            updated_at: now,
        })
        .unwrap();
        iname
    }

    #[test]
    fn attach_creates_the_managed_directory_and_the_read_reports_it() {
        // AC1 + DC-1: the directory is created INSIDE the Agent Home at the
        // engine-computed path (returned by the engine — never computed by the
        // caller), and the public read reports kind + path.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();

        let dir = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap();
        let expected = reg
            .paths()
            .agent_home(&InstanceName::new("demo").unwrap())
            .join(crate::paths::MEMORY_DIR);
        assert_eq!(dir, expected);
        assert!(dir.is_dir(), "managed directory should exist");

        let status = reg.memory_status("demo").unwrap().unwrap();
        assert_eq!(status.kind, MemoryBackingKind::Filesystem);
        assert_eq!(status.dir, dir);
        // The builtin mock declares a mapping for the reserved key (story 5-1
        // lockstep), so delivery IS declared for this adapter.
        assert!(status.declared, "mock maps memory.dir → env");
    }

    #[test]
    fn a_file_at_the_managed_memory_dir_path_fails_after_the_row_commits() {
        // Cites int-ykv4k5#ac6.
        // The symlink refusal is a pure read BEFORE the transaction; a
        // regular FILE at the path passes it, the row commits, and only the
        // post-commit directory ensure fails — surfaced as the
        // row-committed partial failure (the row IS in place), never as a
        // bare I/O error that reads as "the attach failed".
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let name = InstanceName::new("demo").unwrap();
        let dir = reg.paths().agent_memory_dir(&name);
        std::fs::write(&dir, "not a directory").unwrap();
        let err = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap_err();
        match &err {
            RegistryError::MemoryBackingRowCommittedDirFailed {
                name: row,
                path,
                detail,
            } => {
                assert_eq!(row, "demo");
                assert_eq!(std::path::Path::new(path), dir.as_path());
                assert!(!detail.is_empty(), "the directory problem is named");
            }
            other => panic!("expected the row-committed partial failure, got {other:?}"),
        }
        let status = reg
            .memory_status("demo")
            .unwrap()
            .expect("the backing row IS committed");
        assert_eq!(status.kind, MemoryBackingKind::Filesystem);
        assert!(dir.is_file(), "the planted file is left in place");
    }

    #[test]
    fn re_attaching_the_same_kind_is_an_idempotent_success() {
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let first = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap();
        // Read the attached_at, re-attach, and confirm the row did NOT change.
        let before = reg
            .store
            .get_memory_backing(&InstanceName::new("demo").unwrap())
            .unwrap();
        let second = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap();
        assert_eq!(first, second);
        assert_eq!(
            reg.store
                .get_memory_backing(&InstanceName::new("demo").unwrap())
                .unwrap(),
            before,
            "re-attach must not rewrite the row"
        );
    }

    #[test]
    fn attaching_a_different_kind_over_an_existing_one_is_rejected() {
        // A-6: kinds never hot-swap; detach first. Nothing changes on rejection.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        reg.attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap();
        let err = reg
            .attach_memory("demo", MemoryBackingKind::Native)
            .unwrap_err();
        match &err {
            RegistryError::MemoryBackingKindConflict {
                name,
                attached,
                requested,
            } => {
                assert_eq!(name, "demo");
                assert_eq!(attached, "filesystem");
                assert_eq!(requested, "native");
            }
            other => panic!("expected MemoryBackingKindConflict, got {other:?}"),
        }
        // The original attachment stands untouched.
        assert_eq!(
            reg.memory_status("demo").unwrap().unwrap().kind,
            MemoryBackingKind::Filesystem
        );
    }

    #[test]
    fn attaching_filesystem_over_an_attached_native_backing_is_rejected_symmetrically() {
        // A5 (story 11-3): the REVERSE conflict direction — a `native` backing
        // attached, `filesystem` requested. Symmetric to the forward case
        // above: the same typed error naming attached/requested, and NOTHING
        // mutates — the native row stands and the rejected request creates no
        // managed directory (the side effects run only after every fallible
        // check passes).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        reg.attach_memory("demo", MemoryBackingKind::Native)
            .unwrap();
        let err = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap_err();
        match &err {
            RegistryError::MemoryBackingKindConflict {
                name,
                attached,
                requested,
            } => {
                assert_eq!(name, "demo");
                assert_eq!(attached, "native");
                assert_eq!(requested, "filesystem");
            }
            other => panic!("expected MemoryBackingKindConflict, got {other:?}"),
        }
        // The original attachment stands untouched ...
        assert_eq!(
            reg.memory_status("demo").unwrap().unwrap().kind,
            MemoryBackingKind::Native
        );
        // ... and no managed directory was created by the rejected request.
        assert!(
            !reg.paths()
                .agent_home(&InstanceName::new("demo").unwrap())
                .join(crate::paths::MEMORY_DIR)
                .exists(),
            "a rejected conflict must not create the managed directory"
        );
    }

    #[test]
    fn native_attach_persists_the_row_without_a_directory_and_status_reports_delegation() {
        // Story 5-2, AC1 + DC-1/DC-2: the registry round-trip for `native` —
        // metadata only. The row persists (visible on the public read), NO
        // managed directory is created (the delegation marker is not a
        // directory), `declared` reads FALSE honestly (nothing is delivered, so
        // there is no mapping fact to resolve), and the typed guarantee level
        // names the delegation boundary.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();

        let dir = reg
            .attach_memory("demo", MemoryBackingKind::Native)
            .unwrap();
        assert!(!dir.exists(), "native attaches metadata, never a directory");

        let status = reg.memory_status("demo").unwrap().unwrap();
        assert_eq!(status.kind, MemoryBackingKind::Native);
        assert_eq!(status.dir, dir);
        assert!(
            !dir.exists(),
            "memory_status must not materialize anything for native"
        );
        assert!(
            !status.declared,
            "nothing is delivered for native — declared must not read as a promise"
        );
        assert_eq!(
            status.guarantee,
            crate::ports::GuaranteeLevel::HomePersistenceOnly
        );

        // The filesystem contrast on the SAME surface: same struct, opposite
        // guarantee + a resolved delivery fact.
        let (_tmp2, reg2) = open_temp();
        reg2.register("fs", "mock").unwrap();
        let fs_dir = reg2
            .attach_memory("fs", MemoryBackingKind::Filesystem)
            .unwrap();
        assert!(fs_dir.is_dir());
        let fs_status = reg2.memory_status("fs").unwrap().unwrap();
        assert!(fs_status.declared);
        assert_eq!(
            fs_status.guarantee,
            crate::ports::GuaranteeLevel::ManagedDirByteDurable
        );
    }

    #[test]
    fn native_idempotent_re_attach_stays_metadata_only() {
        // Same-kind re-attach for native: idempotent success, row untouched,
        // and STILL no directory (the filesystem self-heal branch must not
        // leak into the native path).
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        reg.attach_memory("demo", MemoryBackingKind::Native)
            .unwrap();
        let before = reg
            .store
            .get_memory_backing(&InstanceName::new("demo").unwrap())
            .unwrap();
        let again = reg
            .attach_memory("demo", MemoryBackingKind::Native)
            .unwrap();
        assert!(!again.exists(), "re-attach of native creates no directory");
        assert_eq!(
            reg.store
                .get_memory_backing(&InstanceName::new("demo").unwrap())
                .unwrap(),
            before,
            "re-attach must not rewrite the row"
        );
    }

    #[test]
    fn attach_on_every_non_terminal_state_is_rejected_and_changes_nothing() {
        // AC3 + DC-3: the guard reads ONLY the persisted Lifecycle State — seeded
        // rows, no live process — and a rejection leaves NO side effect (no
        // directory, no row). Terminal-only per A-5: registered/stopped/failed are
        // permitted; running/starting/stopping/paused are all refused.
        for state in [
            LifecycleState::Running,
            LifecycleState::Starting,
            LifecycleState::Stopping,
            LifecycleState::Paused,
        ] {
            let (tmp, reg) = open_temp();
            let label = state.as_str();
            let iname = seed_in_state(&reg, "live", state);

            let err = reg
                .attach_memory("live", MemoryBackingKind::Filesystem)
                .unwrap_err();
            match &err {
                RegistryError::MemoryBackingHotSwap {
                    name,
                    state: reported,
                } => {
                    assert_eq!(name, "live");
                    assert_eq!(reported, label);
                }
                other => panic!("expected MemoryBackingHotSwap for {label}, got {other:?}"),
            }
            // NO side effect: neither the directory nor the row exists.
            assert!(
                !reg.paths().agent_memory_dir(&iname).exists(),
                "{label}: guard must reject BEFORE creating the directory"
            );
            assert!(
                reg.store.get_memory_backing(&iname).unwrap().is_none(),
                "{label}: guard must reject BEFORE persisting the row"
            );
            drop(tmp);
        }
    }

    #[test]
    fn detach_on_every_non_terminal_state_is_rejected() {
        for state in [
            LifecycleState::Running,
            LifecycleState::Starting,
            LifecycleState::Stopping,
            LifecycleState::Paused,
        ] {
            let (_tmp, reg) = open_temp();
            seed_in_state(&reg, "live", state);
            let err = reg.detach_memory("live").unwrap_err();
            assert!(
                matches!(&err, RegistryError::MemoryBackingHotSwap { name, state: s }
                    if name == "live" && s == state.as_str()),
                "detach must refuse {state:?}, got {err:?}"
            );
        }
    }

    #[test]
    fn attach_succeeds_from_stopped_and_failed_terminal_states() {
        for state in [LifecycleState::Stopped, LifecycleState::Failed] {
            let (_tmp, reg) = open_temp();
            seed_in_state(&reg, "svc", state);
            let dir = reg
                .attach_memory("svc", MemoryBackingKind::Filesystem)
                .unwrap();
            assert!(
                dir.is_dir(),
                "{state}: attach permitted from a terminal state"
            );
            // The attachment ROW persisted (store-level read; the delivery-fact
            // read needs the adapter snapshot, which a seeded row's home
            // deliberately lacks — real instances get that coverage in the
            // register()-based tests below and in tests/memory.rs).
            assert_eq!(
                reg.store
                    .get_memory_backing(&InstanceName::new("svc").unwrap())
                    .unwrap()
                    .expect("row persisted")
                    .kind,
                MemoryBackingKind::Filesystem
            );
        }
    }

    #[test]
    fn detach_clears_the_attachment_but_leaves_directory_contents() {
        // A-4 / DC-7: detach is metadata-only; operator data survives untouched
        // and a later re-attach re-adopts it.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let dir = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap();
        std::fs::write(dir.join("memory.txt"), b"operator data").unwrap();

        reg.detach_memory("demo").unwrap();
        assert!(reg.memory_status("demo").unwrap().is_none(), "row cleared");
        assert_eq!(
            std::fs::read(dir.join("memory.txt")).unwrap(),
            b"operator data",
            "detach must never touch the managed directory contents"
        );

        // Re-attaching re-adopts the existing contents (same directory).
        let again = reg
            .attach_memory("demo", MemoryBackingKind::Filesystem)
            .unwrap();
        assert_eq!(again, dir);
        assert!(dir.join("memory.txt").is_file());
    }

    #[test]
    fn detaching_when_nothing_is_attached_is_a_successful_noop() {
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        reg.detach_memory("demo").unwrap();
        assert!(reg.memory_status("demo").unwrap().is_none());
    }

    #[test]
    fn attaching_to_a_native_backing_records_the_row_without_creating_the_directory() {
        // Only `filesystem` materializes a managed directory; `native` is the
        // delegation marker (reserved for story 5-2's behavior) — the vocabulary
        // ships now so 5-2 adds behavior without an enum-shape break.
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let dir = reg
            .attach_memory("demo", MemoryBackingKind::Native)
            .unwrap();
        assert!(!dir.exists(), "native attaches no directory");
        assert_eq!(
            reg.memory_status("demo").unwrap().unwrap().kind,
            MemoryBackingKind::Native
        );
    }

    #[test]
    fn memory_ops_report_not_found_for_unregistered_names() {
        let (_tmp, reg) = open_temp();
        let err = reg
            .attach_memory("ghost", MemoryBackingKind::Filesystem)
            .unwrap_err();
        assert!(matches!(err, RegistryError::NotFound { name } if name == "ghost"));
        let err = reg.detach_memory("ghost").unwrap_err();
        assert!(matches!(err, RegistryError::NotFound { name } if name == "ghost"));
        assert!(reg
            .memory_status("ghost")
            .unwrap_err()
            .to_string()
            .contains("ghost"));
    }

    #[test]
    fn memory_status_surfaces_an_unresolvable_mapping_as_io_not_a_panic() {
        // The DC-10 delivery fact resolves the adapter's declared mapping; when
        // that resolution FAILS (here: the manifest file vanished after
        // registration), the read must surface the typed Io error — never panic
        // and never report a fabricated delivered/undelivered fact.
        let (_tmp, reg) = open_temp();
        let manifest_dir = TempDir::new().unwrap();
        write_manifest_dir(manifest_dir.path(), VALID_MANIFEST);
        reg.register_with_adapter(
            "m",
            &AdapterRef::Manifest(manifest_dir.path().to_path_buf()),
        )
        .unwrap();
        reg.attach_memory("m", MemoryBackingKind::Filesystem)
            .unwrap();

        std::fs::remove_file(manifest_dir.path().join(crate::adapter::MANIFEST_FILE)).unwrap();

        let err = reg.memory_status("m").unwrap_err();
        assert!(matches!(err, RegistryError::Io { .. }), "got {err:?}");
    }

    #[test]
    fn memory_ops_reject_malformed_names_as_invalid_name() {
        let (_tmp, reg) = open_temp();
        let err = reg
            .attach_memory("Bad Name", MemoryBackingKind::Filesystem)
            .unwrap_err();
        assert!(matches!(err, RegistryError::InvalidName { .. }));
        let err = reg.detach_memory("Bad Name").unwrap_err();
        assert!(matches!(err, RegistryError::InvalidName { .. }));
        assert!(matches!(
            reg.memory_status("Bad Name").unwrap_err(),
            RegistryError::InvalidName { .. }
        ));
    }

    #[test]
    fn memory_read_reports_undelivered_for_an_adapter_without_the_reserved_mapping() {
        // DC-10: the delivery fact distinguishes declared vs undeclared mappings.
        // The VALID_MANIFEST fixture declares no `[config]` section → empty
        // mapping → the reserved key is NOT targeted.
        let (_tmp, reg) = open_temp();
        let manifest_dir = TempDir::new().unwrap();
        write_manifest_dir(manifest_dir.path(), VALID_MANIFEST);
        reg.register_with_adapter(
            "m",
            &AdapterRef::Manifest(manifest_dir.path().to_path_buf()),
        )
        .unwrap();
        reg.attach_memory("m", MemoryBackingKind::Filesystem)
            .unwrap();
        let status = reg.memory_status("m").unwrap().unwrap();
        assert!(!status.declared, "no declared target ⇒ not delivered");
    }

    // ---- Story 21-1: the one-time v12 import of the legacy event files ----

    fn legacy_state_dir() -> (TempDir, EnginePaths) {
        use crate::domain::{
            BreachAction, BreachScope, BudgetBreachEvent, EngineEvent, OutboxEntry,
            TransitionCause, TransitionEvent, OUTBOX_SCHEMA_VERSION,
        };
        let tmp = TempDir::new().unwrap();
        let paths = EnginePaths::new(Some(tmp.path().to_path_buf())).unwrap();
        std::fs::create_dir_all(paths.state_base()).unwrap();
        let name = InstanceName::new("legacy").unwrap();
        let home = paths.agent_home(&name);
        let conn = crate::store::create_v11_for_test(&paths.state_db());
        conn.execute(
            "INSERT INTO agent_instances (name, kind, state, agent_home, created_at, updated_at) \
             VALUES ('legacy', 'mock', 'running', ?1, '2026-10-30T00:00:00Z', '2026-10-30T00:00:00Z')",
            [home.to_string_lossy()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO agent_runtime (instance_id, pid, start_time, restart_policy, run_id) \
             VALUES (1, 4242, 77, 'never', 'run-live')",
            [],
        )
        .unwrap();
        drop(conn);
        let logs = home.join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let transition = |prior, new, at: &str| {
            TransitionEvent::new("legacy", prior, new, TransitionCause::AdapterReady, at)
        };
        let t1 = transition(
            LifecycleState::Registered,
            LifecycleState::Starting,
            "2026-10-30T00:00:01Z",
        );
        let t2 = transition(
            LifecycleState::Starting,
            LifecycleState::Running,
            "2026-10-30T00:00:02Z",
        );
        std::fs::write(
            logs.join("instance.log"),
            format!(
                "{}\n{}\n{{\"schema_version\":1,\"inst",
                serde_json::to_string(&t1).unwrap(),
                serde_json::to_string(&t2).unwrap()
            ),
        )
        .unwrap();
        let breach = |run: &str| {
            BudgetBreachEvent::new(
                "legacy",
                run,
                BreachScope::PerRun,
                100,
                120,
                BreachAction::Pause,
                "self-reported",
                "2026-10-30T00:00:03Z",
            )
        };
        std::fs::write(
            logs.join("breaches.log"),
            format!(
                "{}\n{}\n",
                serde_json::to_string(&breach("run-old")).unwrap(),
                serde_json::to_string(&breach("run-live")).unwrap()
            ),
        )
        .unwrap();
        let mut journal = String::new();
        for seq in 5..=7u64 {
            let entry = OutboxEntry {
                schema_version: OUTBOX_SCHEMA_VERSION,
                seq,
                event: EngineEvent::Transition(t1.clone()),
            };
            journal.push_str(&serde_json::to_string(&entry).unwrap());
            journal.push('\n');
        }
        std::fs::write(paths.outbox_journal(), journal).unwrap();
        std::fs::write(paths.outbox_ack(), "{\"schema_version\":1,\"seq\":6}\n").unwrap();
        (tmp, paths)
    }

    #[test]
    fn the_v12_upgrade_imports_the_legacy_event_files_once() {
        use crate::domain::{BreachAction, BreachDimension, BreachScope, EngineEvent, LatchKey};
        let (tmp, paths) = legacy_state_dir();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        let name = InstanceName::new("legacy").unwrap();

        // Transitions and breaches, in file order; the torn tail is named.
        let transitions = reg.transition_events(&name).unwrap();
        assert_eq!(transitions.len(), 2);
        assert_eq!(transitions[1].new_state, LifecycleState::Running);
        let breaches = reg.breach_events(&name).unwrap();
        let runs: Vec<&str> = breaches.iter().map(|b| b.run_id.as_str()).collect();
        assert_eq!(runs, vec!["run-old", "run-live"]);
        let notes = reg.take_open_notes();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("skipped 1 unreadable line(s)")),
            "{notes:?}"
        );
        assert!(reg.take_open_notes().is_empty(), "the notes drain once");

        // The latch is seeded for the live instance's CURRENT run only.
        let latched = |run: &str| {
            reg.reader()
                .latches(&crate::domain::RunId::from_wire(run))
                .unwrap()
        };
        assert_eq!(
            latched("run-live"),
            vec![(
                LatchKey::new(BreachDimension::Tokens, BreachScope::PerRun),
                BreachAction::Pause
            )]
        );
        assert!(latched("run-old").is_empty());

        // The outbox: seqs and the ack carry over; the next seq continues.
        let batch = crate::domain::export_core(&reg, None, 0).unwrap();
        let seqs: Vec<u64> = batch.events.iter().map(|e| e.seq).collect();
        // Story 21-3: the open's FR-21 upgrade finish emits its ONE event
        // after the imported tail — the fixture's instance carries no
        // explicit Breach Action, so it was kept on `pause` (seq 8).
        assert_eq!(
            seqs,
            vec![7, 8],
            "the default pull resumes after the imported ack, then the upgrade event"
        );
        assert!(matches!(
            batch.events[1].event,
            EngineEvent::BreachDefaultUpgraded(_)
        ));
        assert_eq!(batch.retained_from, 5);
        let event = batch.events[0].event.clone();
        let next = reg
            .writer()
            .call(move |ctx| {
                ctx.store()
                    .append_outbox(&event, crate::domain::OUTBOX_MAX_BYTES)
            })
            .unwrap();
        assert_eq!(next.seq, 9);
        assert!(matches!(batch.events[0].event, EngineEvent::Transition(_)));

        // The journal pair is retired; the log files stay as mirrors.
        assert!(!paths.outbox_journal().exists());
        assert!(tmp.path().join("outbox.jsonl.migrated").exists());
        assert!(tmp.path().join("outbox-ack.json.migrated").exists());
        assert!(reg.instance_log_path(&name).exists());

        // A reopen imports nothing again.
        drop(reg);
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        assert_eq!(reg.transition_events(&name).unwrap().len(), 2);
        assert_eq!(reg.breach_events(&name).unwrap().len(), 2);
        assert!(reg.take_open_notes().is_empty());
    }

    #[test]
    fn a_busy_foreign_reload_notes_nothing_and_retries_on_the_next_tick() {
        // Story 23-1: a reload that only met a busy store is retried, not
        // reported and not forgotten.
        let tmp = TempDir::new().unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        let paths = EnginePaths::new(Some(tmp.path().to_path_buf())).unwrap();
        let foreign = rusqlite::Connection::open(paths.state_db()).unwrap();
        foreign
            .execute_batch("CREATE TABLE foreign_probe (x INTEGER)")
            .unwrap();
        let before = *reg.data_version.lock().unwrap();
        // The foreign connection now holds the write transaction.
        foreign.execute_batch("BEGIN IMMEDIATE").unwrap();
        reg.poll_foreign_commits()
            .expect("a busy store is retried, not reported");
        assert_eq!(
            *reg.data_version.lock().unwrap(),
            before,
            "the foreign commit stays unseen, so the next tick retries it"
        );
        foreign.execute_batch("ROLLBACK").unwrap();
        reg.poll_foreign_commits().expect("the retry reloads");
        assert_eq!(
            *reg.data_version.lock().unwrap(),
            reg.store.data_version().unwrap(),
            "the retry records the version it reloaded"
        );
    }

    #[test]
    fn a_legacy_log_that_cannot_be_read_is_named_in_a_note_and_its_sibling_still_imports() {
        // Cites int-ykv4k5#ac7.
        // A legacy log file that is a DIRECTORY is a read error other than
        // NotFound: the open succeeds, ONE note names the file and says its
        // records were not imported, the file stays in place, and the
        // readable sibling file still imports.
        let (tmp, paths) = legacy_state_dir();
        let name = InstanceName::new("legacy").unwrap();
        let breaches = paths.agent_home(&name).join("logs").join("breaches.log");
        std::fs::remove_file(&breaches).unwrap();
        std::fs::create_dir(&breaches).unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        let notes = reg.take_open_notes();
        let named: Vec<&String> = notes
            .iter()
            .filter(|note| {
                note.contains("the upgrade could not read")
                    && note.contains("breaches.log")
                    && note.contains("its records were not imported")
            })
            .collect();
        assert_eq!(
            named.len(),
            1,
            "one note names the unreadable file: {notes:?}"
        );
        assert!(reg.breach_events(&name).unwrap().is_empty());
        assert_eq!(
            reg.transition_events(&name).unwrap().len(),
            2,
            "the readable sibling file still imports"
        );
        assert!(breaches.is_dir(), "the file is left in place");
    }

    #[test]
    fn an_unreadable_legacy_journal_refuses_the_open_and_leaves_v11() {
        let (tmp, paths) = legacy_state_dir();
        std::fs::write(paths.outbox_journal(), "{\"seq\":\"not a record\"}\n").unwrap();
        let err = match Registry::open(Some(tmp.path().to_path_buf())) {
            Err(err) => err,
            Ok(_) => panic!("an unverifiable journal must refuse the open"),
        };
        assert!(
            matches!(err, RegistryError::OutboxOpenRefused { .. }),
            "{err:?}"
        );
        let conn = rusqlite::Connection::open(paths.state_db()).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, 11, "nothing of the v12 step committed");
        assert!(paths.outbox_journal().exists(), "the journal is untouched");
    }

    #[test]
    fn an_unreadable_legacy_log_is_named_and_the_upgrade_still_opens() {
        let (tmp, paths) = legacy_state_dir();
        let name = InstanceName::new("legacy").unwrap();
        let breaches = paths.agent_home(&name).join("logs").join("breaches.log");
        std::fs::remove_file(&breaches).unwrap();
        std::fs::create_dir(&breaches).unwrap();
        let reg = Registry::open(Some(tmp.path().to_path_buf())).unwrap();
        let notes = reg.take_open_notes();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("could not read") && n.contains("breaches.log")),
            "{notes:?}"
        );
        assert!(reg.breach_events(&name).unwrap().is_empty());
        assert_eq!(reg.transition_events(&name).unwrap().len(), 2);
    }

    #[test]
    fn the_legacy_reader_skips_blank_lines_and_ignores_an_unnamable_instance() {
        use crate::domain::{TransitionCause, TransitionEvent};
        let tmp = TempDir::new().unwrap();
        let paths = EnginePaths::new(Some(tmp.path().to_path_buf())).unwrap();
        let legacy = LegacyFiles { paths: &paths };
        // A name that is not an instance name has no Agent Home to read.
        let none = legacy.transitions("Not A Name");
        assert!(none.records.is_empty() && none.notes.is_empty());
        // Blank framing lines between records are skipped, not counted as
        // unreadable.
        let name = InstanceName::new("legacy").unwrap();
        let logs = paths.agent_home(&name).join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        let event = TransitionEvent::new(
            "legacy",
            LifecycleState::Registered,
            LifecycleState::Starting,
            TransitionCause::AdapterReady,
            "2026-10-30T00:00:01Z",
        );
        let line = serde_json::to_string(&event).unwrap();
        std::fs::write(
            logs.join("instance.log"),
            format!("\n{line}\n   \n{line}\n"),
        )
        .unwrap();
        let read = legacy.transitions("legacy");
        assert_eq!(read.records.len(), 2);
        assert!(read.notes.is_empty(), "{:?}", read.notes);
    }

    #[test]
    fn breach_events_read_past_one_page_in_commit_order() {
        use crate::domain::{BreachScope, BudgetBreachEvent};
        let (_tmp, reg) = open_temp();
        reg.register("demo", "mock").unwrap();
        let total = crate::ports::PAGE_MAX + 2;
        reg.writer()
            .call(move |ctx| {
                for index in 0..total {
                    ctx.store().append_breach(&BudgetBreachEvent::new(
                        "demo",
                        format!("run-{index}"),
                        BreachScope::PerRun,
                        100,
                        120,
                        BreachAction::Warn,
                        "self-reported",
                        "2026-10-30T00:00:03Z",
                    ))?;
                }
                Ok(())
            })
            .unwrap();
        let events = reg
            .breach_events(&InstanceName::new("demo").unwrap())
            .unwrap();
        assert_eq!(events.len(), total, "every page is read");
        assert_eq!(events[0].run_id, "run-0");
        assert_eq!(events[total - 1].run_id, format!("run-{}", total - 1));
    }

    #[test]
    fn policy_and_breach_default_upgrade_events_name_no_subject_run() {
        // Cites int-ykv4k5#ac5.
        // The SSE Selector filter's subject read: a Policy event and the
        // FR-21 upgrade event belong to no Run — a `run=` filter must never
        // claim them, so they are delivered only without a Selector.
        use crate::domain::runs::policy::{
            BreachDefaultUpgradedEvent, PolicyEvent, PolicyEventKind, POLICY_EVENT_SCHEMA_VERSION,
        };
        use crate::domain::EngineEvent;
        let (_tmp, reg) = open_temp();
        let policy = EngineEvent::Policy(Box::new(PolicyEvent {
            schema_version: POLICY_EVENT_SCHEMA_VERSION,
            kind: PolicyEventKind::Changed,
            name: "cap".to_string(),
            selector: Some("team=core".parse().unwrap()),
            limits: None,
            prior_limits: None,
            rates: std::collections::BTreeMap::new(),
            matched: 1,
            fallbacks: 0,
            at: "t".to_string(),
        }));
        assert_eq!(reg.event_subject_run(&policy), None);
        let upgraded = EngineEvent::BreachDefaultUpgraded(BreachDefaultUpgradedEvent {
            schema_version: POLICY_EVENT_SCHEMA_VERSION,
            instances: Vec::new(),
            at: "t".to_string(),
        });
        assert_eq!(reg.event_subject_run(&upgraded), None);
    }

    #[test]
    fn an_unreadable_open_run_starts_the_run_snapshot_empty_with_a_note() {
        // A corrupt Run row cannot be read into the published Run snapshot:
        // the open still succeeds (graceful degradation), and a note says the
        // snapshot starts empty and fills as Runs change.
        let tmp = TempDir::new().unwrap();
        let base = tmp.path().to_path_buf();
        drop(Registry::open(Some(base.clone())).unwrap());
        let db = EnginePaths::new(Some(base.clone())).unwrap().state_db();
        rusqlite::Connection::open(&db)
            .unwrap()
            .execute_batch(
                "INSERT INTO runs (run_id, control_depth, status, created_at, updated_at) \
                 VALUES ('run_bad', 'wire', 'sideways', 't', 't');",
            )
            .unwrap();
        let reg = Registry::open(Some(base)).unwrap();
        let notes = reg.take_open_notes();
        assert!(
            notes.iter().any(|n| n.contains("published Run snapshot")
                && n.contains("starts empty and fills as Runs change")),
            "{notes:?}"
        );
    }
}
