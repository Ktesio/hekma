//! The Control API's own DTOs (story 17-3) — the AD-2 amendment's "its own
//! Control-API types" rule: the host defines its WIRE shapes here and
//! projects the engine's already-versioned payload structs VERBATIM inside
//! them, never re-deriving engine internals.
//!
//! Versioning discipline (AD-14 / the content-family rule): every payload is
//! stamped `schema_version`. Two stamping flavors live side by side, each
//! honest about its family:
//!
//! * Payloads that WRAP an engine document (`fleet`, the show/status/config
//!   reads) reuse that document's OWN schema version — the number the CLI's
//!   identical wire shape already carries (`FLEET_SCHEMA_VERSION` = 2, the
//!   config-get family's 1). The Control API does not mint a second version
//!   space for a shape the engine already versions.
//! * Payloads that are Control-API originals (`/v0/version`, the per-instance
//!   status/capabilities wrappers — shapes no CLI renders) carry
//!   [`CONTROL_API_SCHEMA_VERSION`], minted here at 1 under the
//!   unstable-`v0` marker (`/v0/version` self-describes it; additive-only
//!   evolution until a second Host validates the surface).

use hekma_engine::{AgentInstance, EffectiveCapabilities, RestartPolicy};
use serde::{Deserialize, Serialize};

/// The Control-API-original document schema version (the version + status +
/// capabilities + config-write wrappers minted by this module). v0's first
/// stamp; additive fields only while `stability` reads `unstable`.
pub(crate) const CONTROL_API_SCHEMA_VERSION: u32 = 1;

/// The `/v0` path prefix — ONE version segment for the whole surface (the
/// Adapter-Contract discipline: additive routes/fields only until a second
/// Host validates).
pub(crate) const API_VERSION: &str = "v0";

/// The stability marker every self-description carries. v0 is UNSTABLE by
/// definition (the frozen intent): the surface freezes only after a second
/// Host validates it.
pub(crate) const STABILITY: &str = "unstable";

/// The API identity string `/v0/version` self-describes with.
pub(crate) const API_ID: &str = "hekma-control-api";

/// The config document's schema version — MIRRORED from the CLI's
/// `config get --json` family (`CONFIG_GET_SCHEMA_VERSION` in
/// `crates/hekma/src/cli/agent.rs`): the Control API serves the SAME wire
/// shape (`{schema_version, entries: [{key, value, source, unvalidated}]}`),
/// so it carries the SAME version. The constant is re-declared here (the CLI
/// crate is not a host dependency — AD-2), and the two declarations are held
/// equal by the SOURCE-SCAN pin in `scripts/test_automation.py`
/// (`test_config_version_mirror_across_the_cli_and_host_crates`) — the host
/// crate cannot see the CLI crate's constant at compile time, so the pin
/// reads both source files and fails the automation run on drift. The unit
/// test below additionally pins THIS crate's value so a local change cannot
/// slip past unnoticed.
pub(crate) const CONFIG_GET_SCHEMA_VERSION: u32 = 1;

/// `GET /v0/version` — the self-description every client reads first.
#[derive(Serialize)]
pub(crate) struct VersionDocument {
    /// The API identity ([`API_ID`]).
    pub api: &'static str,
    /// The path-version segment ([`API_VERSION`]) — the `/v0` the routes
    /// live under.
    pub version: &'static str,
    /// The stability marker ([`STABILITY`]) — `"unstable"` for v0.
    pub stability: &'static str,
    /// The Control-API-original document schema version.
    pub schema_version: u32,
    /// The HOST crate's version — the binary a Host is talking to. A
    /// top-level field: it describes THIS surface's build, not the engine's
    /// payload families.
    pub host_version: &'static str,
    /// The engine-side wire-schema versions this build projects.
    pub engine: EngineVersions,
    /// The engine's log-capture posture (story 17-4, review finding 21):
    /// `full` | `metadata` | `off` — the self-description that tells a Host
    /// what `output.log` holds and which capture surfaces serve, without a
    /// failed round-trip (and the honest bound on what "off" announces:
    /// the version document, the typed read refusals, and the Fleet's
    /// `capture-off` gap cell).
    pub log_capture: &'static str,
    /// What this host serves beyond a 0.12 host (since 0.13.0): the words
    /// in `control::insight::FEATURES`. A host without the field has none.
    pub features: &'static [&'static str],
}

/// The engine-side wire-schema versions [`VersionDocument`] carries — the
/// SAME constants the engine's own payloads stamp, read from
/// `hekma_engine`'s public re-exports (never re-hardcoded).
#[derive(Serialize)]
pub(crate) struct EngineVersions {
    /// The instance-log event family's version (`EVENT_SCHEMA_VERSION`).
    pub event: u32,
    /// The Fleet document family's version (`FLEET_SCHEMA_VERSION`).
    pub fleet: u32,
    /// The usage-ledger family's version (`USAGE_SCHEMA_VERSION`).
    pub usage: u32,
    /// The budget-breach family's version (`BUDGET_SCHEMA_VERSION`).
    pub budget: u32,
    /// The instance-log line family's version (`LOG_SCHEMA_VERSION`).
    pub log: u32,
    /// The Run event family's version (`RUN_EVENT_SCHEMA_VERSION`).
    pub run: u32,
}

/// `GET /v0/instances/{name}` — the single-instance read. The SAME shape
/// `kt agent show <name> --json` renders: the Fleet document family's
/// schema version over one [`FleetEntry`].
#[derive(Serialize)]
pub(crate) struct ShowDocument {
    /// The Fleet document schema version (`FLEET_SCHEMA_VERSION`) — the SAME
    /// stamp `kt agent show --json` carries for the same shape.
    pub schema_version: u32,
    /// The instance's Fleet row (budget/usage/metering included — the v0
    /// usage/budget projection: no separate routes, the Fleet row IS it).
    pub instance: hekma_engine::FleetEntry,
    /// `resume` only (additive): why the agent's calls are still parked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_parked: Option<String>,
    /// Registration with `config` only (additive): the entries were written
    /// with the instance, and these are their warn-only steering warnings
    /// (often empty). Absent means the host wrote no entry, which is how a
    /// client tells a host that does not know the `config` field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_warnings: Option<Vec<String>>,
    /// `start` only (additive): the open Run id of the started instance, when
    /// one is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    /// `start` only (additive): the established ACP session id, for an `acp`
    /// instance whose handshake established one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acp_session_id: Option<String>,
}

/// `GET /v0/instances/{name}/status` — the runtime status read.
#[derive(Serialize)]
pub(crate) struct StatusDocument {
    /// The document family stamp — ONE schema-version discipline for the
    /// whole 0.x API ([`CONTROL_API_SCHEMA_VERSION`]); the status family has
    /// no separate counter.
    pub schema_version: u32,
    /// The status itself.
    pub status: StatusDetail,
    /// Story 21-4 (additive): whether this host holds a live attributed
    /// capture (a tailer) for the instance — `false` for an adopted one. A
    /// raw-log reader falls back to `agent.log` only when it is `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_capture: Option<bool>,
}

/// The status payload — [`hekma_engine::InstanceStatus`]'s fields rendered
/// one-for-one (that struct is a host-facing read, not `Serialize`, so the
/// wire shape is minted here; the field set mirrors it exactly).
#[derive(Serialize)]
pub(crate) struct StatusDetail {
    /// The instance's registry row.
    pub instance: AgentInstance,
    /// The effective per-instance Restart Policy (AD-15).
    pub restart_policy: RestartPolicy,
    /// The consecutive-failure restart count (0 when never restarted).
    pub restart_count: u32,
    /// The last-known failure cause, for a `failed` instance.
    pub failed_cause: Option<String>,
}

impl From<hekma_engine::InstanceStatus> for StatusDetail {
    fn from(status: hekma_engine::InstanceStatus) -> Self {
        StatusDetail {
            instance: status.instance,
            restart_policy: status.restart_policy,
            restart_count: status.restart_count,
            failed_cause: status.failed_cause,
        }
    }
}

/// `GET /v0/instances/{name}/capabilities` — the effective Capability
/// Declaration projected onto the current OS.
#[derive(Serialize)]
pub(crate) struct CapabilitiesDocument {
    /// The capabilities document schema version (Control-API original).
    pub schema_version: u32,
    /// The engine's own versioned projection, verbatim.
    pub capabilities: EffectiveCapabilities,
}

/// One rendered config leaf — the EXACT leaf shape the CLI's
/// `config get --json` document carries (`{key, value, source, unvalidated}`).
/// `value` is the single-display-path rendering, which MASKS a `secret:` leaf
/// by construction (the API projects NO reveal: `reveal_secrets` is never
/// called — FR-41's hard line).
#[derive(Serialize)]
pub(crate) struct ConfigLeaf {
    /// The dotted leaf key.
    pub key: String,
    /// The rendered winning value (masked for secrets, like the CLI table).
    pub value: String,
    /// The winning source layer's kebab-case label.
    pub source: String,
    /// `true` for an `agent.*` pass-through leaf (skipped known-key validation).
    pub unvalidated: bool,
}

/// `POST /v0/instances/{name}/config/revealed` (story 22-2): the
/// custodied secret names whose reveal was just committed as a
/// `secret_revealed` event (empty when the instance custodies nothing, and
/// no event was written). Names only, never a value.
#[derive(Serialize)]
pub(crate) struct RevealedDocument {
    pub schema_version: u32,
    pub secrets: Vec<String>,
}

/// `GET /v0/instances/{name}/config` — the effective config, the SAME
/// document `config get --json` renders ([`CONFIG_GET_SCHEMA_VERSION`]).
#[derive(Serialize)]
pub(crate) struct ConfigDocument {
    /// The config-get family's schema version.
    pub schema_version: u32,
    /// The resolved leaves, key-ordered.
    pub entries: Vec<ConfigLeaf>,
}

/// `PUT /v0/instances/{name}/config` — the write acknowledgment: the
/// post-write config read-back (the GET document's shape) PLUS the
/// zero-or-more WARN-ONLY steering warnings the engine returned (AI-18:
/// a warning that only the host saw would be a silent degradation — they
/// ride the response body).
#[derive(Serialize)]
pub(crate) struct ConfigPutDocument {
    /// The config-get family's schema version (the read-back's shape).
    pub schema_version: u32,
    /// The effective config AFTER the write.
    pub entries: Vec<ConfigLeaf>,
    /// The WARN-ONLY steering warnings (empty on the common path).
    pub warnings: Vec<String>,
}

/// `POST /v0/instances` — the registration body. EXACTLY ONE adapter source:
/// `kind` (a native, compiled-in kind) or `manifest` (an adapter.toml
/// directory/file path) — both, or neither, is a 400 (`invalid_body`), the
/// body-level mirror of the CLI's mutually-exclusive `--kind`/`--manifest`
/// flags. Unknown fields are TOLERATED (serde default), the 0.x additive
/// posture: a newer Host may send fields this build does not know.
#[derive(Deserialize)]
pub(crate) struct RegisterRequest {
    /// The Fleet-unique instance name (`^[a-z0-9][a-z0-9_-]*$`).
    pub name: String,
    /// A native adapter kind (e.g. `mock`). Mutually exclusive with `manifest`.
    pub kind: Option<String>,
    /// A manifest adapter path (directory or direct `adapter.toml`). Mutually
    /// exclusive with `kind`.
    pub manifest: Option<String>,
    /// The instance's first config entries, written with the registration as
    /// one step: one refused entry and nothing is registered.
    pub config: Option<Vec<ConfigPutRequest>>,
}

/// `POST /v0/instances/{name}/stop` — the optional stop body. ABSENT (an
/// empty request body) is the engine default window; `window_secs` bounds
/// the graceful ladder explicitly ([`crate::MIN_STOP_WINDOW_SECS`]..
/// [`crate::MAX_STOP_WINDOW_SECS`] — the same bounds the `--stop-window`
/// flag enforces; out-of-bounds is a 400).
#[derive(Deserialize, Default)]
pub(crate) struct StopRequest {
    /// The graceful stop window in whole seconds (`None` = engine default).
    pub window_secs: Option<u64>,
}

/// `POST /v0/instances/{name}/drain` (story 18-4) — the DRAIN composite's
/// body: the optional bound override in milliseconds (`None`/absent body =
/// the manifest `[drain].timeout_ms` tier, else the engine's 30 s default —
/// the three-tier rule). Bounds-checked in the route (`1..=600_000`, the
/// same ceiling the adapter contract pins — out-of-bounds is a 400), the
/// same shape as `window_secs` above.
#[derive(Deserialize, Default)]
pub(crate) struct DrainRequest {
    /// The drain bound override in milliseconds (`None` = the manifest tier,
    /// else the engine default).
    pub timeout_ms: Option<u64>,
}

/// The `POST /v0/instances/{name}/drain` response (story 18-4): the
/// post-drain read-back PLUS the composite's durable outcome. Both outcomes
/// are a `200` — the drain's last step (the stop) is unconditional, so
/// `completed: false` (the bound burned first) is STILL a stopped agent,
/// reported honestly rather than as an error.
#[derive(Serialize)]
pub(crate) struct DrainDocument {
    /// The Fleet document family's version — the same stamp the show read
    /// carries for the same instance shape.
    pub schema_version: u32,
    /// The instance's post-drain Fleet row (`stopped` in both outcomes).
    pub instance: hekma_engine::FleetEntry,
    /// Whether the bounded wait COMPLETED before the bound (or no wait was
    /// declared). `false` = the bound burned first; the stop still happened.
    pub completed: bool,
    /// The measured wall clock of the whole bounded phase (the pause
    /// command included), in milliseconds — as-spent, honest.
    pub waited_ms: u64,
}

/// `PUT /v0/instances/{name}/config` — the write body: one dotted key and
/// its string value, the body-form of `config set <name> <key> <value>`.
#[derive(Deserialize)]
pub(crate) struct ConfigPutRequest {
    /// The dotted config key to set.
    pub key: String,
    /// The value to set (string form; the engine validates per key).
    pub value: String,
}

/// `GET /v0/export` — the outbox-pull body (story 17-4): the engine's
/// [`ExportBatch`](hekma_engine::ExportBatch) served VERBATIM (the
/// projection rule above — the host wraps nothing it can reuse). The batch
/// is already `schema_version`-stamped (`OUTBOX_SCHEMA_VERSION`),
/// single-ordered across event families, cursor-bearing, and
/// `torn_tail_skipped`-honest — re-wrapping it would mint a second version
/// space for a shape the engine already versions.
///
/// The ack document's mirror ([`ExportAckDocument`]) is Control-API-original
/// (no CLI renders it), so it alone carries [`CONTROL_API_SCHEMA_VERSION`].
pub(crate) type ExportBody = hekma_engine::ExportBatch;

/// `POST /v0/export/ack` — the request body: the highest seq the caller has
/// DURABLY stored. The engine monotonically advances to
/// `max(current, given)`.
#[derive(Deserialize)]
pub(crate) struct ExportAckRequest {
    /// The highest exported seq the caller has durably persisted.
    pub seq: u64,
}

/// `POST /v0/export/ack` — the response body: the ack cursor AS PERSISTED
/// (the monotonic `max(current, given)` — so a re-ack reads back its own
/// idempotence instead of guessing). Control-API-original, stamped
/// [`CONTROL_API_SCHEMA_VERSION`].
#[derive(Serialize)]
pub(crate) struct ExportAckDocument {
    /// The Control-API-original family version.
    pub schema_version: u32,
    /// The ack cursor now durable in the engine's `outbox-ack.json`.
    pub seq: u64,
}

/// `POST /v0/runs` — open a child Run (FR-43, FR-49). EXACTLY ONE parent:
/// `parent_run_id` (any non-ended Run) or `parent_instance` (that instance's
/// open supervised Run); both or neither is a 400. `labels` are caller
/// labels; `dollar_cap` is a dollar string (`"3.00"`); `breach_action` is
/// `warn` (the default) — `pause`, `stop` and `block` are refused for a
/// child Run today. Unknown fields are tolerated (the 0.x additive posture).
#[derive(Deserialize)]
pub(crate) struct RunOpenRequest {
    /// The parent Run's id.
    pub parent_run_id: Option<String>,
    /// The instance whose open Run is the parent.
    pub parent_instance: Option<String>,
    /// Caller labels.
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
    /// A per-run token ceiling over the child's subtree.
    pub token_budget: Option<u64>,
    /// A per-run dollar cap over the child's subtree (`"3.00"`).
    pub dollar_cap: Option<String>,
    /// The Breach Action for the child's ceilings.
    pub breach_action: Option<String>,
    /// An id under which a retried open returns the same Run.
    pub external_id: Option<String>,
    /// Story 22-1: whether to issue the child's Run Key and refresh
    /// credential (default `true`); they come back once in the 201.
    pub issue_credentials: Option<bool>,
    /// Optional durable Lease term in seconds (15..=3600). When supplied, the
    /// child Run carries a Lease from creation so its Run Key is automatically
    /// revoked if the caller exits without heartbeating or closing it.
    #[serde(default)]
    pub lease_secs: Option<u64>,
}

/// `POST /v0/runs`'s 201 (story 22-1): the Run, and — when issued — its
/// credentials, shown this once.
#[derive(Serialize)]
pub(crate) struct RunOpenedDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run: hekma_engine::RunView,
    /// Its Run Key and refresh credential (absent when not issued).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credentials: Option<CredentialsDocument>,
}

/// `POST /v0/runs/announce` (story 23-2): the external id to claim beneath
/// the credential's binding, and Caller labels. Unknown fields are
/// tolerated (the 0.x additive posture).
#[derive(Deserialize)]
pub(crate) struct AnnounceRequest {
    /// The identity (1 to 128 visible ASCII characters).
    pub external_id: String,
    /// Caller labels.
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
}

/// `POST /v0/runs/announce`'s answer (story 23-2): `201` with the Run and
/// its credentials, shown this once, when the announce created it; `200`
/// with the renewed Run and no credentials when the identity was open.
#[derive(Serialize)]
pub(crate) struct AnnouncedDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run: hekma_engine::RunView,
    /// Whether this announce created the Run.
    pub created: bool,
    /// Its Run Key and refresh credential (on create only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credentials: Option<CredentialsDocument>,
    /// What to do with what came back.
    pub note: &'static str,
}

/// The note on a created announce.
pub(crate) const ANNOUNCE_CREATED_NOTE: &str =
    "This Run Key is shown once and is not stored. Keep it somewhere safe.";

/// The note on a renewed announce.
pub(crate) const ANNOUNCE_RENEWED_NOTE: &str = "This identity already announced; the existing Run \
     was renewed and no new Run Key was issued.";

/// One issued Run Key + refresh credential pair, on the wire ONCE (the 201
/// of a child open, the 200 of a refresh). The cleartext crosses into a
/// serializable value here and nowhere else (story 22-1: one greppable
/// `expose_secret` site); `Debug` shows the token ids only.
#[derive(Serialize)]
pub(crate) struct CredentialsDocument {
    /// The Run Key (`hk_run_…`).
    pub run_key: String,
    /// The refresh credential (`hk_ref_…`).
    pub refresh_credential: String,
    /// The Run Key's token id.
    pub token_id: String,
    /// The refresh credential's token id.
    pub refresh_token_id: String,
}

impl From<&hekma_engine::IssuedCredentials> for CredentialsDocument {
    fn from(issued: &hekma_engine::IssuedCredentials) -> Self {
        CredentialsDocument {
            run_key: issued.run_key().expose_secret().to_string(),
            refresh_credential: issued.refresh_credential().expose_secret().to_string(),
            token_id: issued.token_id(),
            refresh_token_id: issued.refresh_token_id(),
        }
    }
}

impl std::fmt::Debug for CredentialsDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialsDocument")
            .field("token_id", &self.token_id)
            .field("refresh_token_id", &self.refresh_token_id)
            .finish()
    }
}

/// `POST /v0/runs/refresh`'s 200 (story 22-1): the new pair, once.
#[derive(Serialize)]
pub(crate) struct RefreshDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run the credentials belong to.
    pub run_id: hekma_engine::RunId,
    /// The new Run Key and refresh credential.
    pub credentials: CredentialsDocument,
}

/// `POST /v0/runs/{id}/revoke-keys` (story 22-1). An empty body cascades.
#[derive(Deserialize, Default)]
pub(crate) struct RevokeKeysRequest {
    /// Revoke the credentials issued under the Run's own too (default
    /// `true`).
    pub cascade: Option<bool>,
}

/// `POST /v0/runs/{id}/revoke-keys`'s answer (story 22-1).
#[derive(Serialize)]
pub(crate) struct RevokeKeysDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// What was revoked (token ids, never a token).
    #[serde(flatten)]
    pub outcome: hekma_engine::RevokeOutcome,
}

/// `GET /v0/runs/{id}/keys` (story 22-1): a Run's credential metadata.
#[derive(Serialize)]
pub(crate) struct RunKeysDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run_id: hekma_engine::RunId,
    /// Every credential it was issued, oldest first: token ids, classes,
    /// states — never a token or a hash.
    pub keys: Vec<hekma_engine::CredentialSummary>,
}

/// `GET /v0/runs/{id}/labels` (story 21-9): one Run's labels, bound and
/// Caller, each with its source and (bound) origin.
#[derive(Serialize)]
pub(crate) struct RunLabelsDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run_id: hekma_engine::RunId,
    /// Its labels, sorted by key.
    pub labels: Vec<hekma_engine::Label>,
}

/// `PATCH /v0/runs/{id}/labels` (story 21-9): bind (`set`) and unbind
/// (`remove`) labels as the Operator; `dry_run` plans without writing. An
/// empty change, a malformed key or value, or a key both set and removed is
/// a `400 invalid_body`. Unlike the other bodies, an unknown field is
/// refused: a misspelled `dry_run` (`dry-run`, `dryRun`) would otherwise
/// turn a preview into a real write.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunLabelsPatch {
    /// `key: value` labels to bind.
    #[serde(default)]
    pub set: std::collections::BTreeMap<String, String>,
    /// Keys to unbind.
    #[serde(default)]
    pub remove: Vec<String>,
    /// Plan only: answer with the labels the change would leave.
    #[serde(default)]
    pub dry_run: bool,
}

/// The `PATCH /v0/runs/{id}/labels` answer: the labels after the change (or
/// as planned), the labels before, and whether the set changed.
#[derive(Serialize)]
pub(crate) struct RunLabelsChangeDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run_id: hekma_engine::RunId,
    /// Its labels after the change (or as planned).
    pub labels: Vec<hekma_engine::Label>,
    /// Its labels before the change.
    pub prior_labels: Vec<hekma_engine::Label>,
    /// Whether the label set changed (or would change).
    pub changed: bool,
    /// Whether this was a dry run (nothing written).
    pub dry_run: bool,
}

/// `GET /v0/runs/{id}` and the Run verbs' read-back: one Run under the
/// Control API schema version.
#[derive(Serialize)]
pub(crate) struct RunDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run: hekma_engine::RunView,
}

/// `GET /v0/calls/{call_id}`: one per-call record under the Control API
/// schema version. The item itself is the engine's own record shape, so
/// `hekma calls show --json` is byte-equal to this document's `call`.
#[derive(Serialize)]
pub(crate) struct CallDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The record.
    pub call: hekma_engine::CallRecord,
}

/// `POST /v0/instances/{name}/start` (story 21-4) — the optional start body.
/// ABSENT (an empty request body) or `{"detach": false}` is a supervised
/// start; `{"detach": true}` disarms the child's handle at spawn, so the
/// agent survives this host's crash or kill too (the engine's
/// `start_detached`).
#[derive(Deserialize, Default)]
pub(crate) struct StartRequest {
    /// Detach the agent from this host's lifetime: it survives this host's
    /// crash or kill. A normal stop of this host still stops it, unless it
    /// runs in its own Shim with Handoff Mode on; an in-place upgrade stops
    /// it unless it runs in its own Shim.
    #[serde(default)]
    pub detach: bool,
}

/// `POST /v0/instances/{name}/send` (story 21-4) — text for the running
/// agent's native input channel (the engine's `send_input`).
#[derive(Deserialize)]
pub(crate) struct SendRequest {
    /// The text to deliver (sent as-is).
    pub text: String,
}

/// `PUT /v0/instances/{name}/memory` (story 21-4) — attach a Memory Backing
/// of this kind (`filesystem` or `native`).
#[derive(Deserialize)]
pub(crate) struct MemoryPutRequest {
    /// The backing kind's wire form.
    pub kind: String,
}

/// The `PUT /v0/instances/{name}/memory` response (story 21-4): the managed
/// directory the attach returned plus the attachment read back — the same
/// fields the CLI's `memory attach --json` document carries. A read-back
/// that fails after the attach COMMITTED still answers `200` (the attach
/// stands): the three read-back fields are then `null` and
/// `readback_error` names the failure — never a fabricated status.
#[derive(Serialize)]
pub(crate) struct MemoryDocument {
    /// The Control-API document family version.
    pub schema_version: u32,
    /// The instance the backing is attached to.
    pub instance: String,
    /// The engine-computed managed directory.
    pub dir: String,
    /// The attached kind's wire form (`None` when the read-back failed).
    pub kind: Option<String>,
    /// The NFR-7 guarantee level's wire form (`None` when the read-back
    /// failed).
    pub guarantee: Option<String>,
    /// Whether the adapter's config mapping targets `memory.dir` (`None` when
    /// the read-back failed).
    pub declared: Option<bool>,
    /// The read-back failure, when there was one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readback_error: Option<String>,
}

/// `PUT /v0/instances/{name}/restart-policy` (story 21-4) — the Restart
/// Policy's wire form (the engine setter the 17-3 projection excluded).
#[derive(Deserialize)]
pub(crate) struct RestartPolicyRequest {
    /// The policy's wire form (e.g. `never`, `on-failure`).
    pub policy: String,
}

/// The `POST /v0/policies` body (story 21-3): a named Policy, its Selector
/// over bound labels, and the limits it sets. Unknown fields are refused
/// (a misspelled limit would otherwise be silently dropped).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyCreate {
    /// The Policy's name.
    pub name: String,
    /// Its Selector (`key=value[,key=value…]`, bound labels only).
    pub selector: hekma_engine::Selector,
    /// A per-run token ceiling.
    #[serde(default)]
    pub tokens_per_run: Option<u64>,
    /// A cumulative token ceiling.
    #[serde(default)]
    pub tokens_cumulative: Option<u64>,
    /// A per-run Cost Cap, micro-dollars.
    #[serde(default)]
    pub dollars_per_run_micros: Option<u64>,
    /// A cumulative Cost Cap, micro-dollars.
    #[serde(default)]
    pub dollars_cumulative_micros: Option<u64>,
    /// The Breach Action for these ceilings.
    #[serde(default)]
    pub breach_action: Option<hekma_engine::BreachAction>,
    /// The Scent-Check Mode (`off` only for now).
    #[serde(default)]
    pub scent_check: Option<hekma_engine::ScentCheckMode>,
    /// A flat Rate for the matched Runs.
    #[serde(default)]
    pub rate: Option<RatePatch>,
    /// Plan only: report the matched and fallback counts, write nothing.
    #[serde(default)]
    pub dry_run: bool,
}

/// The `set` part of a `PATCH /v0/policies/{name}` body: the same limit
/// fields a create carries, with UNKNOWN FIELDS REFUSED (a misspelled
/// limit would otherwise be silently dropped — the create body's rule,
/// applied to the nested object too).
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyLimitsPatch {
    /// A per-run token ceiling.
    #[serde(default)]
    pub tokens_per_run: Option<u64>,
    /// A cumulative token ceiling.
    #[serde(default)]
    pub tokens_cumulative: Option<u64>,
    /// A per-run Cost Cap, micro-dollars.
    #[serde(default)]
    pub dollars_per_run_micros: Option<u64>,
    /// A cumulative Cost Cap, micro-dollars.
    #[serde(default)]
    pub dollars_cumulative_micros: Option<u64>,
    /// The Breach Action for these ceilings.
    #[serde(default)]
    pub breach_action: Option<hekma_engine::BreachAction>,
    /// The Scent-Check Mode (`off` only for now).
    #[serde(default)]
    pub scent_check: Option<hekma_engine::ScentCheckMode>,
    /// A flat Rate for the matched Runs (a named Policy only).
    #[serde(default)]
    pub rate: Option<RatePatch>,
}

impl PolicyLimitsPatch {
    /// The engine limits this patch sets.
    pub(crate) fn into_limits(self) -> hekma_engine::PolicyLimits {
        hekma_engine::PolicyLimits {
            tokens_per_run: self.tokens_per_run,
            tokens_cumulative: self.tokens_cumulative,
            dollars_per_run_micros: self.dollars_per_run_micros,
            dollars_cumulative_micros: self.dollars_cumulative_micros,
            breach_action: self.breach_action,
            scent_check: self.scent_check,
            rate: self.rate.map(RatePatch::into_rate),
        }
    }
}

/// A Rate in a Policy body: the engine [`Rate`] fields, with UNKNOWN
/// FIELDS REFUSED (money code: a misspelled micros field would silently
/// price at 0).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RatePatch {
    /// Input micro-dollars per 1M tokens (REQUIRED: a half-priced Rate
    /// understates cost and passes every cap — a missing direction is a
    /// 422, never an implicit $0).
    pub input_micros_per_1m: u64,
    /// Output micro-dollars per 1M tokens (REQUIRED, same rule).
    pub output_micros_per_1m: u64,
    /// Cached-token micro-dollars per 1M tokens (optional; defaults to
    /// the input rate).
    #[serde(default)]
    pub cached_micros_per_1m: Option<u64>,
}

impl RatePatch {
    pub(crate) fn into_rate(self) -> hekma_engine::Rate {
        let rate = hekma_engine::Rate::new(self.input_micros_per_1m, self.output_micros_per_1m);
        match self.cached_micros_per_1m {
            Some(cached) => rate.with_cached(cached),
            None => rate,
        }
    }
}

/// The `rates` part of a `PATCH /v0/policies/{name}` body: model-keyed
/// Rate-table edits on the `default` Policy.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyRatesPatch {
    /// Models to price (exact model names).
    #[serde(default)]
    pub set: std::collections::BTreeMap<String, RatePatch>,
    /// Models whose entry to remove.
    #[serde(default)]
    pub remove: Vec<String>,
}

/// The `PATCH /v0/policies/{name}` body (story 21-3). Unknown fields are
/// refused at every level (`set`, the Rates, the body itself).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyPatch {
    /// A new Selector (never on `default`).
    #[serde(default)]
    pub selector: Option<hekma_engine::Selector>,
    /// Limits to set.
    #[serde(default)]
    pub set: PolicyLimitsPatch,
    /// Limits to clear (`tokens-per-run`, `tokens-cumulative`,
    /// `dollars-per-run`, `dollars-cumulative`, `breach-action`,
    /// `scent-check`, `rate`); an unknown name is a `400 invalid_body`.
    #[serde(default)]
    pub clear: Vec<String>,
    /// Rate-table edits (`default` only).
    #[serde(default)]
    pub rates: PolicyRatesPatch,
    /// Plan only.
    #[serde(default)]
    pub dry_run: bool,
}

/// `DELETE /v0/policies/{name}` query: `?dry_run=true` previews.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyDeleteQuery {
    /// Plan only.
    #[serde(default)]
    pub dry_run: bool,
}

/// `GET /v0/policies`: every stored Policy, `default` included.
#[derive(Serialize)]
pub(crate) struct PolicyListDocument {
    pub schema_version: u32,
    pub policies: Vec<hekma_engine::PolicyRecord>,
}

/// `GET /v0/policies/{name}`: one stored Policy.
#[derive(Serialize)]
pub(crate) struct PolicyShowDocument {
    pub schema_version: u32,
    pub policy: hekma_engine::PolicyRecord,
}

/// A create, change or delete answer (story 21-3, PRD FR-60): the Policy
/// after the change (absent on a delete), how many open Runs it matches,
/// and how many of those fall back to `warn` at their Control Depth.
#[derive(Serialize)]
pub(crate) struct PolicyChangeDocument {
    pub schema_version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<hekma_engine::PolicyRecord>,
    pub matched: usize,
    pub fallbacks: usize,
    /// Runs the change could not re-resolve, each with the reason.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    pub dry_run: bool,
}

// ---------------------------------------------------------------------------
// Story 21-6: Selector sets, the Run-grain verbs and Run-level limits.
// ---------------------------------------------------------------------------

/// The act-results family's schema version (the per-Run results every
/// set-form verb answers, and the CLI's `--json` document for every verb).
pub(crate) const ACT_RESULTS_SCHEMA_VERSION: u32 = 1;

/// `POST /v0/runs/select` — resolve a Selector into a set to act on.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SelectRequest {
    /// `key=value[,key=value…]` — every non-ended Run carrying all the
    /// terms (bound or Caller labels).
    pub selector: String,
}

/// The `POST /v0/runs/select` answer: the set token and the exact Runs a
/// set-form verb will act on.
#[derive(Serialize)]
pub(crate) struct SelectDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The set token (`hkset_…`): single-use, bound to this credential,
    /// expiring at `expires_at`. Present it in a set-form verb's BODY.
    pub token: String,
    /// The matched Runs, ordered by run id, each as its listing row (the
    /// `GET /v0/runs` item: the Run's fields plus labels, usage, latches
    /// and headroom).
    pub runs: Vec<hekma_engine::RunSummary>,
    /// How many Runs matched.
    pub matched: usize,
    /// When the token expires (RFC 3339 UTC).
    pub expires_at: String,
}

/// The body of a set-form verb (`POST /v0/runs/stop|pause|resume|drain|close`)
/// — the set token, plus the verb's own optional bound.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetActRequest {
    /// The token `POST /v0/runs/select` answered.
    pub set_token: String,
    /// `stop` only: the graceful window in whole seconds.
    #[serde(default)]
    pub window_secs: Option<u64>,
    /// `drain` only: the drain bound in milliseconds.
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

/// `POST /v0/runs/{id}/reroute` (story 23-4): the route, or `null` to
/// return the Run to its own upstream.
#[derive(Deserialize)]
pub(crate) struct RerouteRequest {
    /// `<binding>/<route>`, or `null`.
    pub route: Option<String>,
    /// `true` asks for the plan instead of the act (since 0.13.0).
    #[serde(default)]
    pub dry_run: bool,
}

/// The hold-family set forms (story 23-4): the set token, and for reroute
/// the route (or `null`).
#[derive(Deserialize)]
pub(crate) struct SetDispositionRequest {
    /// The token `POST /v0/runs/select` answered.
    pub set_token: String,
    /// `reroute` only.
    #[serde(default)]
    pub route: Option<String>,
}

/// A hold-family verb's answer on one Run (story 23-4).
#[derive(Serialize)]
pub(crate) struct DispositionDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run_id: String,
    /// Whether the verb changed anything.
    pub changed: bool,
    /// The verb reasons standing afterwards.
    pub reasons: Vec<String>,
    /// `release` only: why the calls are parked all the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_parked: Option<String>,
    /// A Run with no wire path: what the verb acts on (the calls made
    /// through the metering proxy with its Run Key, not calls sent straight
    /// to a provider). A `reroute` off on any Run: also that a Run above is
    /// still set to send its calls to a route.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<String>,
    /// What the verb does and does not do.
    pub note: &'static str,
}

/// The note every hold-family answer carries.
pub(crate) const DISPOSITION_NOTE: &str = "This acts on the Run's model calls at the metering \
     proxy. The process keeps running, and calls already sent complete and are billed.";

/// `PATCH /v0/runs/labels` — bind and unbind labels on a selected set.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetLabelsRequest {
    /// The token `POST /v0/runs/select` answered.
    pub set_token: String,
    /// `key: value` labels to bind.
    #[serde(default)]
    pub set: std::collections::BTreeMap<String, String>,
    /// Keys to unbind.
    #[serde(default)]
    pub remove: Vec<String>,
}

/// `PATCH /v0/runs/{id}/limits` — one Run's limits: ceilings to set
/// (dollars as decimal strings, `"3.00"`), the Breach Action, the limits
/// to clear (`tokens-per-run`, `tokens-cumulative`, `dollars-per-run`,
/// `dollars-cumulative`, `breach-action`). An unknown key is refused — a
/// typo on a money field must never be silently dropped.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunLimitsPatch {
    /// A per-run token ceiling.
    #[serde(default)]
    pub tokens_per_run: Option<u64>,
    /// A cumulative token ceiling (a process-owning Run only).
    #[serde(default)]
    pub tokens_cumulative: Option<u64>,
    /// A per-run dollar cap, `"3.00"`.
    #[serde(default)]
    pub dollars_per_run: Option<String>,
    /// A cumulative dollar cap, `"3.00"` (a process-owning Run only).
    #[serde(default)]
    pub dollars_cumulative: Option<String>,
    /// The Run's Breach Action (`warn`, `pause`, `stop`, `block`).
    #[serde(default)]
    pub breach_action: Option<String>,
    /// Story 22-3: the Run's Scent-Check Mode (`off`, `shadow`, `enforce`)
    /// — a Caller field, tighten-only; the Operator sets modes on Policies.
    #[serde(default)]
    pub scent_check: Option<String>,
    /// Limits to clear.
    #[serde(default)]
    pub clear: Vec<String>,
    /// Plan only: answer with the planned outcome, write nothing.
    #[serde(default)]
    pub dry_run: bool,
}

/// `POST /v0/runs/limits` — limits on a selected set (the
/// [`RunLimitsPatch`] fields, with the set token instead of a dry run).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetLimitsRequest {
    /// The token `POST /v0/runs/select` answered.
    pub set_token: String,
    /// A per-run token ceiling.
    #[serde(default)]
    pub tokens_per_run: Option<u64>,
    /// A cumulative token ceiling (a process-owning Run only).
    #[serde(default)]
    pub tokens_cumulative: Option<u64>,
    /// A per-run dollar cap, `"3.00"`.
    #[serde(default)]
    pub dollars_per_run: Option<String>,
    /// A cumulative dollar cap, `"3.00"` (a process-owning Run only).
    #[serde(default)]
    pub dollars_cumulative: Option<String>,
    /// The Run's Breach Action (`warn`, `pause`, `stop`, `block`).
    #[serde(default)]
    pub breach_action: Option<String>,
    /// Story 22-3: the Run's Scent-Check Mode (`off`, `shadow`, `enforce`)
    /// — a Caller field, tighten-only; the Operator sets modes on Policies.
    #[serde(default)]
    pub scent_check: Option<String>,
    /// Limits to clear.
    #[serde(default)]
    pub clear: Vec<String>,
}

impl SetLimitsRequest {
    /// The change fields, as the per-Run patch carries them.
    pub(crate) fn into_parts(self) -> (String, RunLimitsPatch) {
        (
            self.set_token,
            RunLimitsPatch {
                tokens_per_run: self.tokens_per_run,
                tokens_cumulative: self.tokens_cumulative,
                dollars_per_run: self.dollars_per_run,
                dollars_cumulative: self.dollars_cumulative,
                breach_action: self.breach_action,
                scent_check: self.scent_check,
                clear: self.clear,
                dry_run: false,
            },
        )
    }
}

/// `acts_on`'s one value: a lifecycle verb on a Run with no process acted on
/// its model calls at the metering proxy.
pub(crate) const ACTS_ON_CALLS: &str = "calls";

/// One Run-grain verb's answer (`POST /v0/runs/{id}/stop|pause|resume|drain`):
/// the Run, the instance it acted on or ([`ACTS_ON_CALLS`]) its model calls,
/// and (drain) the composite's outcome.
#[derive(Serialize)]
pub(crate) struct RunActDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The Run.
    pub run_id: String,
    /// The instance's Fleet row after the verb — absent when the verb acted
    /// on the Run's calls (`acts_on`), or when it committed but the
    /// read-back failed (the act still happened: it is never reported as
    /// refused).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<hekma_engine::FleetEntry>,
    /// [`ACTS_ON_CALLS`] on a Run with no process; absent on an agent verb.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts_on: Option<&'static str>,
    /// With no `instance` only: the agent the Run belongs to, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// `drain` only: whether the bounded wait completed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<bool>,
    /// `drain` only: the measured bounded phase, milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waited_ms: Option<u64>,
    /// `resume` only: why the Run's calls are parked all the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_parked: Option<String>,
}

/// `GET /v0/runs/{id}/limits` — one Run's budget read.
#[derive(Serialize)]
pub(crate) struct RunLimitsDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The read.
    #[serde(flatten)]
    pub view: hekma_engine::RunLimitsView,
}

/// `PATCH /v0/runs/{id}/limits` — the outcome on one Run.
#[derive(Serialize)]
pub(crate) struct RunLimitsChangeDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The outcome.
    #[serde(flatten)]
    pub outcome: hekma_engine::RunLimitsOutcome,
}

/// One Run's result in a set-form verb's answer.
#[derive(Serialize, Default)]
pub(crate) struct ActResult {
    /// The Run.
    pub run_id: String,
    /// The verb's past tense (`stopped`, `paused`, `resumed`, `drained`,
    /// `closed`, `labeled`, `held`, `released`, `rejected`, `rerouted`, a
    /// limits direction), `unchanged`, or `refused`.
    pub outcome: String,
    /// The instance's Fleet row after a lifecycle verb.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<hekma_engine::FleetEntry>,
    /// A lifecycle verb on a Run with no process only: [`ACTS_ON_CALLS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts_on: Option<&'static str>,
    /// A lifecycle verb's row with no `instance` only: the agent the Run
    /// belongs to, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// `drain` only: whether the bounded wait completed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed: Option<bool>,
    /// `drain` only: the measured bounded phase, milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waited_ms: Option<u64>,
    /// `close` only: the Run after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<hekma_engine::RunView>,
    /// `labels` only: the labels after.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<hekma_engine::Label>>,
    /// `labels` only: the labels before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prior_labels: Option<Vec<hekma_engine::Label>>,
    /// `limits` only: the budget job's outcome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limits: Option<hekma_engine::RunLimitsOutcome>,
    /// A release or a resume only: why the calls are parked all the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub still_parked: Option<String>,
    /// A hold-family verb on a Run with no wire path: what it acts on. A
    /// `reroute` off on any Run: also that a Run above is still set to send
    /// its calls to a route.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualifier: Option<String>,
    /// A refusal: the error envelope's `error` object (`kind`, `code`,
    /// `message`, and `engine_error` when the instance verb failed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<serde_json::Value>,
}

/// A set-form verb's answer: one result per Run of the set, in set order.
#[derive(Serialize)]
pub(crate) struct ActResultsDocument {
    /// [`ACT_RESULTS_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The verb, named as the CLI's `--json` document names it (`stop`,
    /// `pause`, `resume`, `drain`, `close`, `label`, `budget`).
    pub verb: &'static str,
    /// Always `false`: a set act acts (plan with the CLI's `--dry-run`, or
    /// a single Run's `dry_run`). Present so the document is the CLI's
    /// shape field for field.
    pub dry_run: bool,
    /// How many Runs the set held.
    pub matched: usize,
    /// One result per Run.
    pub results: Vec<ActResult>,
}

// ---- Story 23-1: the endpoint bindings and the metering proxy ----

/// `GET /v0/bindings?after=&limit=` — the keyset listing by name.
#[derive(Serialize)]
pub(crate) struct BindingsDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The bindings, by name order, at most `limit`.
    pub bindings: Vec<hekma_engine::Binding>,
    /// The last name of this page (the next request's `after`), present
    /// when the page is non-empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_after: Option<String>,
}

/// `POST /v0/bindings` — create one binding; `201` + `Location` + the
/// binding. A refusal is `400 invalid_body` (a field) or `409 conflict`
/// (a taken name, a taken or legacy-held prefix, a limit).
#[derive(Serialize)]
pub(crate) struct BindingDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The binding after the change.
    pub binding: hekma_engine::Binding,
}

/// `POST /v0/bindings/{name}/credentials` — issue (rotating any previous
/// one). The token is in this answer ONCE and is never stored or shown
/// again; the note says what accepts it.
#[derive(Serialize)]
pub(crate) struct BindingCredentialDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The class as the request named it.
    pub class: hekma_engine::BindingCredentialClass,
    /// The token id (the metadata listing shows this).
    pub token_id: String,
    /// The token itself — this response is its only delivery.
    pub token: String,
    /// The one-time note (never the token).
    pub note: String,
}

/// `GET /v0/bindings/{name}/credentials` — the metadata listing: token ids,
/// classes and states, never a value.
#[derive(Serialize)]
pub(crate) struct BindingCredentialsDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The binding's credentials, oldest first.
    pub credentials: Vec<hekma_engine::BindingCredential>,
}

/// `GET /v0/proxy` — where the shared Metering Proxy listens, or why it is
/// not running.
#[derive(Serialize)]
pub(crate) struct ProxyDocument {
    /// [`CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// `true` when the proxy is running.
    pub running: bool,
    /// Its URL (`http://127.0.0.1:<port>`), present when running.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The bound port, present when running.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Why it is not running, present when it is not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Story 22-5: the bound address (`127.0.0.1` unless widened), when
    /// running.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bind: Option<String>,
    /// Story 22-5: whether the proxy serves TLS (bound beyond loopback).
    pub tls: bool,
    /// Story 22-5: the address clients on other machines use, when bound
    /// beyond loopback.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    /// Story 21-8: whether forwarded calls carry `x-hekma-run-id` and
    /// `x-hekma-labels` on this host run (a binding's override aside).
    pub identity_headers: bool,
    /// Story 21-8: the stored setting every host start reads.
    pub stored_identity_headers: bool,
    /// Story 21-8: `true` when this run's serve flag overrides the stored
    /// setting.
    pub forced_by_flag: bool,
}

/// The `PATCH /v0/proxy` body (story 21-8): the stored outbound
/// identity-header setting. Unknown fields are refused, so a typo never
/// reads as a no-op.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProxySettingsRequest {
    /// `true` adds the identity headers to forwarded calls; `false` sends
    /// neither.
    pub identity_headers: bool,
}

/// The `POST /v0/runs/{id}/reconciliation` body (story 19-5). Unknown
/// fields are refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReconcileBody {
    pub reference: String,
    #[serde(default)]
    pub source: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub cached_tokens: Option<u64>,
    #[serde(default)]
    pub cost_micros: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
}

/// The `POST /v0/runs/{id}/reconciliation` answer.
#[derive(Serialize)]
pub(crate) struct ReconcileDocument {
    pub schema_version: u32,
    pub reconciliation: hekma_engine::Reconciliation,
    pub replayed: bool,
}

/// The `GET /v0/runs/{id}/reconciliation` answer, newest first.
#[derive(Serialize)]
pub(crate) struct ReconciliationsDocument {
    pub schema_version: u32,
    pub reconciliations: Vec<hekma_engine::Reconciliation>,
}

/// `GET`/`PUT /v0/retention` (story 24-4): the two windows and what the
/// compaction passes have done.
#[derive(Serialize)]
pub(crate) struct RetentionDocument {
    pub schema_version: u32,
    pub settings: hekma_engine::RetentionSettings,
    pub compaction: hekma_engine::CompactionState,
}

impl RetentionDocument {
    pub(crate) fn of(view: hekma_engine::RetentionView) -> Self {
        RetentionDocument {
            schema_version: CONTROL_API_SCHEMA_VERSION,
            settings: view.settings,
            compaction: view.compaction,
        }
    }
}

/// The `PUT /v0/retention` body (story 24-4): either window, in days.
/// Unknown fields are refused, so a typo never reads as a no-op.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RetentionRequest {
    #[serde(default)]
    pub run_retention_days: Option<u32>,
    #[serde(default)]
    pub calls_retention_days: Option<u32>,
}

/// `GET`/`PATCH /v0/sweep`: the sweep settings the next tick uses.
#[derive(Serialize)]
pub(crate) struct SweepDocument {
    pub schema_version: u32,
    #[serde(flatten)]
    pub settings: hekma_engine::LeaseSettings,
}

/// The `PATCH /v0/sweep` body: any of the three settings. Unknown fields are
/// refused, so a typo never reads as a no-op.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SweepRequest {
    #[serde(default)]
    pub wire_inactivity_secs: Option<u64>,
    #[serde(default)]
    pub silent_window_secs: Option<u64>,
    /// `wire` or `wire-and-children`.
    #[serde(default)]
    pub sweep_scope: Option<String>,
}

/// The `POST /v0/bindings/{name}/credentials` body: the class to issue
/// (`announce` or `proxy-access`).
#[derive(Deserialize, Default)]
pub(crate) struct BindingCredentialRequest {
    /// The credential class as its wire string.
    pub class: String,
}

/// `GET /v0/approvals` response: pending interactive ACP permission requests.
#[derive(Serialize)]
pub(crate) struct ApprovalsDocument {
    pub schema_version: u32,
    pub approvals: Vec<hekma_engine::PendingApprovalView>,
}

/// `POST /v0/approvals/{id}/decide` request body.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApprovalDecideRequest {
    /// `"allow"` or `"deny"`.
    pub decision: String,
    /// When `true`, prefer `allow_always` / `reject_always` when offered.
    #[serde(default)]
    pub always: bool,
}

/// `POST /v0/approvals/{id}/decide` response body.
#[derive(Serialize)]
pub(crate) struct ApprovalDecideDocument {
    pub schema_version: u32,
    pub id: String,
    pub instance: String,
    pub decision: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mirror pin: the CLI's `config get --json` family is version 1.
    /// If the CLI's constant ever moves, this pin goes red in the SAME
    /// review that moves it (the Control API serves the SAME shape — the
    /// versions must move together, never silently).
    #[test]
    fn the_config_document_mirrors_the_cli_config_get_family_version() {
        assert_eq!(CONFIG_GET_SCHEMA_VERSION, 1);
    }

    #[test]
    fn the_version_document_self_describes_the_unstable_v0_surface() {
        let document = VersionDocument {
            api: API_ID,
            version: API_VERSION,
            stability: STABILITY,
            schema_version: CONTROL_API_SCHEMA_VERSION,
            host_version: env!("CARGO_PKG_VERSION"),
            engine: EngineVersions {
                event: hekma_engine::EVENT_SCHEMA_VERSION,
                fleet: hekma_engine::FLEET_SCHEMA_VERSION,
                usage: hekma_engine::USAGE_SCHEMA_VERSION,
                budget: hekma_engine::BUDGET_SCHEMA_VERSION,
                log: hekma_engine::LOG_SCHEMA_VERSION,
                run: hekma_engine::RUN_EVENT_SCHEMA_VERSION,
            },
            log_capture: hekma_engine::LogCaptureMode::Full.as_str(),
            features: &["calls-summary"],
        };
        let json = serde_json::to_value(&document).unwrap();
        assert_eq!(json["features"], serde_json::json!(["calls-summary"]));
        assert_eq!(json["api"], "hekma-control-api");
        assert_eq!(json["version"], "v0");
        assert_eq!(json["stability"], "unstable");
        assert_eq!(json["schema_version"], 1);
        // The HOST version is a TOP-LEVEL field — it describes this surface's
        // build, not an engine payload family (review item 12).
        assert_eq!(json["host_version"], env!("CARGO_PKG_VERSION"));
        assert!(json["engine"].get("host_version").is_none());
        // The engine family versions ride through the engine's OWN constants
        // (spot-pinned: the Fleet family is 2 — `FLEET_SCHEMA_VERSION`).
        assert_eq!(json["engine"]["fleet"], hekma_engine::FLEET_SCHEMA_VERSION);
        assert_eq!(json["engine"]["fleet"], 2);
    }

    #[test]
    fn the_status_document_carries_the_instance_status_fields_one_for_one() {
        let json = serde_json::to_value(&StatusDetail {
            instance: sample_instance(),
            restart_policy: RestartPolicy::OnFailure,
            restart_count: 2,
            failed_cause: Some("crashed: exit 1".into()),
        })
        .unwrap();
        assert_eq!(json["instance"]["name"], "probe");
        assert_eq!(json["restart_policy"], "on-failure");
        assert_eq!(json["restart_count"], 2);
        assert_eq!(json["failed_cause"], "crashed: exit 1");
        let document = StatusDocument {
            schema_version: CONTROL_API_SCHEMA_VERSION,
            status: StatusDetail {
                instance: sample_instance(),
                restart_policy: RestartPolicy::Never,
                restart_count: 0,
                failed_cause: None,
            },
            live_capture: None,
        };
        let json = serde_json::to_value(&document).unwrap();
        assert_eq!(json["schema_version"], CONTROL_API_SCHEMA_VERSION);
        assert_eq!(json["status"]["failed_cause"], serde_json::Value::Null);
        // The additive live-capture fact is omitted when not read.
        assert!(json.get("live_capture").is_none());
    }

    #[test]
    fn the_status_wire_mirrors_every_instance_status_field_exhaustively() {
        // The wire-mirror pin (review item 28): `StatusDetail` must render
        // EVERY field of `hekma_engine::InstanceStatus` — a field the engine
        // ADDS must never silently drop from the wire. The pin is the
        // exhaustive destructuring below: with NO `..` rest pattern, a new
        // engine field breaks THIS test's compile in the same review that
        // adds it, forcing the wire projection to be revisited before it can
        // ship. Each destructured field is then asserted to land in the
        // serialized document, so a DROPPED projection arm fails at runtime
        // too.
        let status = hekma_engine::InstanceStatus {
            instance: sample_instance(),
            restart_policy: RestartPolicy::OnFailure,
            restart_count: 3,
            failed_cause: Some("crashed: exit 1".into()),
        };
        // Exhaustive destructuring: compile-time exhaustiveness IS the pin.
        let hekma_engine::InstanceStatus {
            instance,
            restart_policy,
            restart_count,
            failed_cause,
        } = &status;
        let document = StatusDetail {
            instance: instance.clone(),
            restart_policy: *restart_policy,
            restart_count: *restart_count,
            failed_cause: failed_cause.clone(),
        };
        assert_eq!(document.instance.name, instance.name);
        assert_eq!(document.restart_policy, *restart_policy);
        assert_eq!(document.restart_count, *restart_count);
        assert_eq!(document.failed_cause, *failed_cause);
        let json = serde_json::to_value(&document).unwrap();
        // And every one of them is present on the wire.
        assert!(json.get("instance").is_some());
        assert!(json.get("restart_policy").is_some());
        assert!(json.get("restart_count").is_some());
        assert!(json.get("failed_cause").is_some());
    }

    #[test]
    fn the_register_body_round_trips_and_the_exactly_one_of_rule_is_enforceable() {
        let kind_only: RegisterRequest =
            serde_json::from_str(r#"{"name": "probe", "kind": "mock"}"#).unwrap();
        assert_eq!(kind_only.kind.as_deref(), Some("mock"));
        assert_eq!(kind_only.manifest, None);

        let manifest_only: RegisterRequest = serde_json::from_str(
            r#"{"name": "probe", "manifest": "/adapters/echo", "future": true}"#,
        )
        .unwrap();
        // The additive posture: an unknown field does not reject the body.
        assert!(manifest_only.kind.is_none());
        assert_eq!(manifest_only.manifest.as_deref(), Some("/adapters/echo"));

        let neither: RegisterRequest = serde_json::from_str(r#"{"name": "probe"}"#).unwrap();
        assert!(neither.kind.is_none() && neither.manifest.is_none());
        let both: RegisterRequest =
            serde_json::from_str(r#"{"name": "probe", "kind": "mock", "manifest": "/x"}"#).unwrap();
        assert!(both.kind.is_some() && both.manifest.is_some());
    }

    #[test]
    fn the_stop_body_defaults_to_the_engine_window_when_absent() {
        let empty: StopRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.window_secs, None);
        let explicit: StopRequest = serde_json::from_str(r#"{"window_secs": 5}"#).unwrap();
        assert_eq!(explicit.window_secs, Some(5));
    }

    #[test]
    fn a_stop_body_that_is_not_an_object_is_rejected() {
        assert!(serde_json::from_str::<StopRequest>(r#"{"window_secs": "soon"}"#).is_err());
        assert!(serde_json::from_str::<StopRequest>(r#"{"window_secs": -1}"#).is_err());
    }

    #[test]
    fn the_drain_body_defaults_to_the_lower_tier_when_absent() {
        // Story 18-4: `{}` / no body / `{"timeout_ms":null}` all select the
        // manifest tier (then the engine default); an explicit value rides
        // as the override.
        let empty: DrainRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.timeout_ms, None);
        let explicit: DrainRequest = serde_json::from_str(r#"{"timeout_ms": 1500}"#).unwrap();
        assert_eq!(explicit.timeout_ms, Some(1500));
        assert!(serde_json::from_str::<DrainRequest>(r#"{"timeout_ms": "soon"}"#).is_err());
        assert!(serde_json::from_str::<DrainRequest>(r#"{"timeout_ms": -1}"#).is_err());
    }

    /// A minimal registry row for the serialization pins (the wire shape is
    /// the engine's; only the wrapper's stamp is minted here).
    fn sample_instance() -> AgentInstance {
        let json = serde_json::json!({
            "name": "probe", "kind": "mock", "state": "registered",
            "agent_home": "/state/agents/probe",
            "created_at": "2026-10-19T00:00:00Z", "updated_at": "2026-10-19T00:00:00Z"
        });
        serde_json::from_value(json).expect("sample instance")
    }
}
