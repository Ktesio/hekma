//! `hekma agent register | remove | list` — thin CLI over the engine's
//! synchronous registration API (spine AD-2, CLI-first gate).
//!
//! Story 21-4 (AD-20's one data-path owner): every WRITE (`register`,
//! `remove`, `start`, `stop`, `pause`, `resume`, `drain`, `send`, `config
//! set`, `memory attach|detach`) is one Control API call to the local Service
//! Host that owns the state root — found through `control.json`, or started
//! in the background ([`super::host_client`]). Every READ (`list`, `show`,
//! `usage`, `logs`, `config get`) opens state.db READ-ONLY
//! ([`Engine::open_read_only`]) and never starts a host. The host carries the
//! engine's typed error on the wire, so each command renders the same
//! diagnostic and exit code as before through the mappers below.
//!
//! This module holds NO domain logic and constructs NO paths: the engine is
//! the sole path authority (it computes and returns the Agent Home path, which
//! we merely display). Every capability is reachable here (register, remove
//! with an explicit retain/delete disposition, the running-guard via `--force`,
//! and a list to observe results), satisfying the CLI-first gate.
//!
//! Errors: the engine returns `thiserror` [`RegistryError`]; we translate them
//! into `miette` diagnostics with remediation hints (miette lives in `hekma`
//! only — conventions). Output discipline (AD-12): command results to stdout,
//! diagnostics/notices to stderr.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use hekma_engine::{
    render_dollars, render_dollars_bare, Capability, ConfigError, ConfigLayer,
    EffectiveCapabilities, EffectiveConfig, Engine, EngineError, EstimateLabel, FleetEntry,
    FleetListing, FleetTotals, GuaranteeLevel, LifecycleState, LogLine, MemoryBackingKind, Micros,
    RegistryError, RemoveDisposition, SupportLevel, UsageView, FLEET_SCHEMA_VERSION,
};
use serde::Serialize;
use serde_json::{json, Value};

use super::host_client::{segment, CallError, HostClient};
use crate::error::{
    AgentAcpTurnInFlight, AgentCapabilityUnsupported, AgentConfig, AgentContractIncompatible,
    AgentDetachRefused, AgentDuplicateName, AgentInteractionTimedOut, AgentInteractionUnavailable,
    AgentInvalidName, AgentInvalidTransition, AgentIo, AgentLaunchFailed, AgentManifestInvalid,
    AgentManifestNotFound, AgentManifestUnreadable, AgentMemoryHotSwap, AgentMemoryKindConflict,
    AgentNoCapabilities, AgentNoMeteringSource, AgentNotFound, AgentNotRunning,
    AgentResumeUnsupported, AgentRunningRequiresForce, AgentStopUnconfirmed, AgentStore,
    AgentUnknownConfigKey, AgentUnknownKind,
};
use crate::ui;

/// The Usage CELL for one Fleet entry (story 14-3): an `acp` instance whose
/// ledger holds NO billing-grade usage renders the honest `—` gap marker
/// ([`FleetEntry::METERING_SEED_CELL`]) — per the epic-14 spec, its token/cost
/// cells show not-AVAILABLE (the tiers are known: none produced a billing
/// event), distinctly from a consumed zero. Every other entry renders the
/// cumulative token cell exactly as before. `dollar_label` follows the same
/// narrow-list/wide-show split as [`usage_cell`].
fn usage_entry_cell(entry: &FleetEntry, dollar_label: DollarLabel) -> String {
    match &entry.usage_gap {
        Some(_) => FleetEntry::METERING_SEED_CELL.to_string(),
        None => usage_cell(&entry.usage, dollar_label),
    }
}

/// The WIDE `show` Usage cell for one Fleet entry (story 14-3): a gapped acp
/// entry carries the FULL gap notice INLINE (`— (no billing-grade usage —
/// tiers attempted: …)`), the same treatment as [`cost_row_value`]'s
/// inert-dollar note. The human cell is cut at the table width
/// (`ui::TableColumn::flexible`), and the notice is longer than the widest table
/// (132 columns), so it always ends in `…`: both tiers attempted show only from
/// roughly 121–128 columns, depending on the tier values (at 80 it reads
/// `tiers attempted: o…`), and human `show` emits no stderr gap note (`list`
/// does). The whole notice is `show --json`'s `usage_gap.notice`. Everyone else
/// gets [`usage_cell_show`].
fn usage_entry_cell_show(entry: &FleetEntry) -> String {
    match &entry.usage_gap {
        Some(gap) => format!("{} ({})", FleetEntry::METERING_SEED_CELL, gap.notice),
        None => usage_cell_show(&entry.usage),
    }
}

/// Story 21-4: the stderr note for a row a read shows differently from its
/// record — a `running`/`paused` row whose process is gone reads `failed`
/// (reads write nothing; the next write records it). `None` for every other
/// row.
fn recorded_state_note(entry: &FleetEntry) -> Option<String> {
    entry.recorded_state.map(|recorded| {
        format!(
            "{}: its process is gone, so it is shown as {} although the record still says \
             {recorded} (reads write nothing; the next hekma write records it). Start it \
             again with: hekma agent start {}",
            entry.name.as_str(),
            entry.state,
            entry.name.as_str(),
        )
    })
}

/// The FR-21 "kept on pause by upgrade" note (story 21-3): the instance's
/// effective Breach Action is `pause` because the upgrade wrote it, and it
/// stays until a Breach Action is set explicitly. `None` for every other
/// row.
fn breach_default_note(entry: &FleetEntry) -> Option<&'static str> {
    entry
        .breach_default_upgraded
        .then_some("kept on pause by upgrade (set a Breach Action to change it)")
}

/// The stderr gap NOTE for one gapped entry (story 14-3, AI-18 — the narrow
/// `list` cell truncates to the bare `—`, so the full tier breakdown rides
/// the stderr note channel, AD-12). Composed from the engine's structured
/// notice; the CLI adds only the instance-name prefix.
fn usage_gap_note(entry: &FleetEntry) -> String {
    match &entry.usage_gap {
        Some(gap) => format!("{}: {}", entry.name.as_str(), gap.notice),
        None => String::new(),
    }
}

/// The `show` "ACP context usage" row value (story 14-3, T1): the
/// agent-reported CONTEXT figure in its OWN row — never inside the billing
/// Usage/Cost rows — labeled context-grain and agent-reported, with the
/// optional agent-reported cost verbatim (NOT routed through the currency
/// module: it is the agent's own claim, not an engine-derived estimate, so
/// no `$` figure of ours is involved). The honest absence when nothing has
/// been reported this session.
fn acp_context_cell(entry: &FleetEntry) -> String {
    match &entry.acp_context_usage {
        Some(usage) => {
            let used = usage
                .used
                .map(|u| u.to_string())
                .unwrap_or_else(|| "unknown".to_string());
            let size = usage
                .size
                .map(|s| s.to_string())
                .unwrap_or_else(|| "unknown".to_string());
            let cost = match &usage.cost {
                Some(cost) => format!(
                    " · agent-reported cost {} {} (context-grain, NOT billed)",
                    cost.amount, cost.currency
                ),
                None => String::new(),
            };
            format!("used {used} of {size} context tokens (agent-reported){cost}")
        }
        None => format!(
            "{} (no usage_update reported this session)",
            FleetEntry::METERING_SEED_CELL
        ),
    }
}

/// Retain/delete choice as parsed from the CLI flags.
///
/// `[ASSUMPTION]` when neither `--delete` nor `--retain` is given we default to
/// **retain** — the safer choice, since it never destroys data silently. The
/// two flags are mutually exclusive at the clap layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispositionArg {
    /// Neither flag given → default to retain.
    Unspecified,
    /// `--retain`.
    Retain,
    /// `--delete`.
    Delete,
}

impl DispositionArg {
    /// Resolve clap booleans into a [`DispositionArg`].
    ///
    /// clap marks `--delete` and `--retain` mutually exclusive
    /// (`conflicts_with`), so both-true cannot happen through the CLI. As
    /// defense-in-depth we still fail **closed** to `Retain` if both are
    /// somehow set — retain is the safe default and must never lose to delete
    /// on an ambiguous input (it would silently destroy data).
    pub fn from_flags(delete: bool, retain: bool) -> Self {
        match (delete, retain) {
            // Both set (should be unreachable via clap): fail closed to Retain.
            (true, true) => DispositionArg::Retain,
            (true, false) => DispositionArg::Delete,
            (false, true) => DispositionArg::Retain,
            (false, false) => DispositionArg::Unspecified,
        }
    }

    /// Map to the engine's [`RemoveDisposition`], defaulting Unspecified to
    /// Retain (the safe default).
    fn resolve(self) -> RemoveDisposition {
        match self {
            DispositionArg::Delete => RemoveDisposition::Delete,
            DispositionArg::Retain | DispositionArg::Unspecified => RemoveDisposition::Retain,
        }
    }
}

/// How the operator selected the adapter on the command line.
///
/// `--kind` and `--manifest` are mutually exclusive at the clap layer, and at
/// least one is required; this enum resolves the parsed flags into the engine's
/// [`hekma_engine::AdapterRef`]. `[ASSUMPTION]` on the mutually-exclusive-required shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterArg {
    /// `--kind <kind>` — a native builtin adapter by kind.
    Kind(String),
    /// `--manifest <path>` — a manifest adapter loaded from a dir or file.
    Manifest(String),
}

impl AdapterArg {
    /// Resolve clap's `Option`s into an [`AdapterArg`].
    ///
    /// clap enforces "exactly one of --kind/--manifest, or --command"; as
    /// defense-in-depth we prefer `--kind` if both somehow arrive and error if
    /// none does. `--command` alone means the `acp` kind, the only one that
    /// takes a command.
    pub fn from_flags(
        kind: Option<String>,
        manifest: Option<String>,
        command: Option<&str>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        match (kind, manifest, command) {
            (Some(k), _, _) => Ok(AdapterArg::Kind(k)),
            (None, Some(m), _) => Ok(AdapterArg::Manifest(m)),
            (None, None, Some(_)) => Ok(AdapterArg::Kind(ACP_KIND.to_string())),
            (None, None, None) => Err(AgentInvalidName {
                message: "one of --kind <kind>, --command <executable> or --manifest <path> is \
                          required"
                    .to_string(),
                ..Default::default()
            }
            .into()),
        }
    }

    /// Translate into the engine's [`hekma_engine::AdapterRef`] (the in-process form; the
    /// routed register sends the same choice as the Control API body).
    #[cfg(test)]
    fn to_ref(&self) -> hekma_engine::AdapterRef {
        match self {
            AdapterArg::Kind(k) => hekma_engine::AdapterRef::Native(k.clone()),
            AdapterArg::Manifest(p) => {
                hekma_engine::AdapterRef::Manifest(std::path::PathBuf::from(p))
            }
        }
    }
}

/// The kind `--command` and `--args` belong to.
const ACP_KIND: &str = "acp";

/// Split one `--set KEY=VALUE` at its first `=`; the value is kept as typed.
pub fn parse_setting(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((key, value)) if !key.trim().is_empty() => {
            Ok((key.trim().to_string(), value.to_string()))
        }
        _ => Err("expected KEY=VALUE, for example budget.tokens.cumulative=500000".to_string()),
    }
}

/// The config entries a registration writes: `--command` and `--args` as the
/// `acp` launch keys, then each `--set` in order. Refuses a command on another
/// kind (nothing would read it), an empty command and a key given twice.
fn registration_config(
    adapter: &AdapterArg,
    command: Option<&str>,
    args: Option<&str>,
    settings: &[(String, String)],
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let usage = |message: String| -> Box<dyn std::error::Error> {
        crate::error::AgentRegisterInvalid {
            message,
            ..Default::default()
        }
        .into()
    };
    let mut entries = Vec::new();
    if let Some(command) = command {
        if let AdapterArg::Kind(kind) = adapter {
            if kind != ACP_KIND {
                return Err(usage(format!(
                    "--command is for the acp kind; the '{kind}' kind does not read it. Leave \
                     --kind out, or pass --kind acp."
                )));
            }
        }
        if command.trim().is_empty() {
            return Err(usage(
                "--command is empty; name the agent's executable (hekma agent kinds lists the \
                 known ones)."
                    .to_string(),
            ));
        }
        entries.push(("acp.command".to_string(), command.to_string()));
    }
    if let Some(args) = args {
        entries.push(("acp.args".to_string(), args.to_string()));
    }
    for (key, value) in settings {
        if entries.iter().any(|(seen, _)| seen == key) {
            return Err(usage(format!(
                "The config key '{key}' is given twice; give each key once."
            )));
        }
        // Checked here as well as in the engine: an older host takes the
        // entries one by one and would let the later one replace the other.
        let inside = |outer: &str, inner: &str| {
            inner
                .strip_prefix(outer)
                .is_some_and(|rest| rest.starts_with('.'))
        };
        if let Some((seen, _)) = entries
            .iter()
            .find(|(seen, _)| inside(seen, key) || inside(key, seen))
        {
            return Err(usage(format!(
                "The config keys '{seen}' and '{key}' cannot both hold a value: one is inside \
                 the other."
            )));
        }
        entries.push((key.clone(), value.clone()));
    }
    Ok(entries)
}

/// Write a registration's config through a host too old to take it with the
/// registration (its answer carries no `config_warnings`): one
/// `config set` per entry, and the registration is undone if one is refused,
/// so the command still either works whole or registers nothing. `had_home`:
/// the Agent Home was there before this command (an earlier removal kept it),
/// so undoing keeps it too.
fn configure_on_older_host(
    name: &str,
    entries: &[(String, String)],
    had_home: bool,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut warnings = Vec::new();
    for (key, value) in entries {
        let written = route(
            "PUT",
            &format!("/v0/instances/{}/config", segment(name)),
            Some(json!({ "key": key, "value": value })),
        );
        match written {
            Ok(routed) => warnings.extend(strings_at(routed.value.as_ref(), "warnings")),
            Err(err) => {
                let (disposition, flag) = if had_home {
                    ("retain", "")
                } else {
                    ("delete", " --delete")
                };
                let undone = route(
                    "DELETE",
                    &format!("/v0/instances/{}?disposition={disposition}", segment(name)),
                    None,
                );
                if undone.is_err() {
                    ui::warning(format!(
                        "'{name}' was registered but not configured, and undoing that failed; \
                         remove it with: hekma agent remove {name}{flag}"
                    ));
                }
                return Err(err.into_diagnostic());
            }
        }
    }
    Ok(warnings)
}

/// Whether an Agent Home of this name is on disk already. A name that is not
/// legal has none.
fn home_exists(name: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let paths = hekma_engine::Registry::resolve_state_paths(None).map_err(map_error)?;
    Ok(hekma_engine::InstanceName::new(name).is_ok_and(|name| paths.agent_home(&name).exists()))
}

/// The strings of the array at `key` of a response document.
fn strings_at(document: Option<&Value>, key: &str) -> Vec<String> {
    document
        .and_then(|document| document[key].as_array())
        .into_iter()
        .flatten()
        .filter_map(|text| text.as_str().map(str::to_string))
        .collect()
}

/// `hekma agent register <name> (--kind <kind> | --command <exe> | --manifest <path>)`.
///
/// Asks the local Service Host (story 21-4) to resolve + validate the adapter
/// and register the instance, then prints the engine-computed
/// Agent Home path plus the effective (current-OS) Capability Declaration to
/// stdout. `command`, `args` and `settings` are written as the instance's
/// config in the same step. On an adapter/validation failure, nothing is
/// registered and a miette diagnostic naming the problem goes to stderr.
/// Resolve a user-given `--cwd` path against this command's current working
/// directory (normalizing `.`/`..` when the path exists) so the Service Host
/// receives an unambiguous absolute path.
fn resolve_cli_cwd(raw: &str) -> Result<String, Box<dyn std::error::Error>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Box::new(crate::error::AgentRegisterInvalid {
            message: "--cwd requires a non-empty directory path".to_string(),
            ..Default::default()
        }));
    }
    let path = std::path::PathBuf::from(trimmed);
    let abs = if path.is_absolute() {
        path
    } else {
        std::env::current_dir()?.join(path)
    };
    let normalized = std::fs::canonicalize(&abs).unwrap_or(abs);
    Ok(normalized.to_string_lossy().into_owned())
}

pub fn register(
    name: &str,
    adapter: &AdapterArg,
    command: Option<&str>,
    args: Option<&str>,
    cwd: Option<&str>,
    settings: &[(String, String)],
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut merged_settings = settings.to_vec();
    if let Some(dir) = cwd {
        if merged_settings.iter().any(|(k, _)| k == "cwd") {
            return Err(Box::new(crate::error::AgentRegisterInvalid {
                message: "Pass --cwd or --set cwd=..., not both.".to_string(),
                ..Default::default()
            }));
        }
        merged_settings.push(("cwd".to_string(), resolve_cli_cwd(dir)?));
    }
    let entries = registration_config(adapter, command, args, &merged_settings)?;
    // A relative `--manifest` resolves against THIS command's working
    // directory (the host's would be an invisible dependency): the CLI makes
    // it absolute first, and maps the absolute path back to the typed one in
    // any manifest diagnostic, so the text is the operator's own.
    let (mut body, typed_manifest) = match adapter {
        AdapterArg::Kind(kind) => (json!({ "name": name, "kind": kind }), None),
        AdapterArg::Manifest(path) => {
            let absolute = absolute_manifest(path)?;
            let shown = absolute.to_string_lossy().into_owned();
            (
                json!({ "name": name, "manifest": shown }),
                Some((shown, path.clone())),
            )
        }
    };
    if !entries.is_empty() {
        body["config"] = entries
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value }))
            .collect();
    }
    let had_home = !entries.is_empty() && home_exists(name)?;
    let routed = match route("POST", "/v0/instances", Some(body)) {
        Ok(routed) => routed,
        Err(RoutedError::Call(CallError::Registry(RegistryError::UnknownAdapterKind { kind }))) => {
            return Err(unknown_kind(name, &kind));
        }
        Err(RoutedError::Call(CallError::Registry(err))) => {
            let err = match &typed_manifest {
                Some((absolute, typed)) => relativize_manifest_error(err, absolute, typed),
                None => err,
            };
            return Err(map_error(err));
        }
        Err(err) => return Err(err.into_diagnostic()),
    };
    if !entries.is_empty() {
        let applied = routed
            .value
            .as_ref()
            .is_some_and(|document| document["config_warnings"].is_array());
        let warnings = if applied {
            strings_at(routed.value.as_ref(), "config_warnings")
        } else {
            configure_on_older_host(name, &entries, had_home)?
        };
        for warning in warnings {
            ui::warning(warning);
        }
    }
    if let Some((executable, rest)) = command
        .filter(|command| args.is_none() && !std::path::Path::new(command).exists())
        .and_then(|command| command.trim().split_once(char::is_whitespace))
    {
        ui::warning(format!(
            "'{executable} {rest}' is taken as the name of one executable. If '{rest}' is its \
             arguments, set both: hekma agent config set {name} acp.command {executable}, then \
             hekma agent config set {name} acp.args \"{rest}\".",
            rest = rest.trim()
        ));
    }
    if let Some(agent) = command.and_then(super::kinds::needs_an_adapter) {
        ui::warning(format!(
            "{} does not speak ACP itself, so this agent will not start unless '{}' is an \
             adapter of your own. Its known adapter is '{}' (third-party).",
            agent.name,
            command.unwrap_or_default(),
            agent.command
        ));
    }
    // The `201` read-back (the Fleet row); in the rare race where the
    // instance was removed between the commit and the read-back the body is
    // empty — read the row locally then.
    let entry = match routed.instance() {
        Some(entry) => entry,
        None => open_read_only_engine()?
            .blocking()
            .fleet_entry(name)
            .map_err(map_error)?,
    };
    if json {
        return print_verb_document(&RegisterDocument {
            schema_version: VERB_DOCUMENT_SCHEMA_VERSION,
            verb: "register",
            name: entry.name.as_str(),
            instance: &entry,
            host_pid: routed.host_pid,
        });
    }
    ui::success(format!(
        "Registered Agent Instance {} ({})",
        ui::skill_name(entry.name.as_str()),
        entry.kind
    ));
    // Command result to stdout: the created Agent Home path.
    println!("{}", entry.agent_home);
    // The keys only: a value may be a secret passed through to the agent.
    if !entries.is_empty() {
        let keys: Vec<&str> = entries.iter().map(|(key, _)| key.as_str()).collect();
        println!("config: {}", keys.join(", "));
    }

    // Surface the effective per-OS Capability Declaration (AC1). Read it
    // back from the just-persisted snapshot so what we print is exactly
    // what `hekma agent show` will render.
    let caps = open_read_only_engine()
        .map_err(|err| err.to_string())
        .and_then(|engine| {
            engine
                .blocking()
                .effective_capabilities(entry.name.as_str())
                .map_err(|err| err.to_string())
        });
    match caps {
        Ok(caps) => render_capabilities(entry.name.as_str(), &caps),
        // A render read-back failure must not fail a successful
        // registration; note it to stderr and move on.
        Err(err) => ui::warning(format!(
            "Registered, but could not read back the Capability Declaration: {err}"
        )),
    }
    Ok(())
}

/// Make a `--manifest` path absolute against this command's working
/// directory (story 21-4: the Control API refuses a relative one — it would
/// resolve against the host's directory).
fn absolute_manifest(path: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let raw = PathBuf::from(path);
    if raw.is_absolute() {
        return Ok(raw);
    }
    let cwd = std::env::current_dir().map_err(|err| AgentIo {
        message: format!(
            "Could not read the current directory to resolve the manifest path '{path}': {err}."
        ),
        ..Default::default()
    })?;
    Ok(cwd.join(raw))
}

/// Map the absolute manifest path the host saw back to the path the operator
/// typed, in a manifest diagnostic's path and detail (story 21-4 — the text
/// stays the operator's own).
fn relativize_manifest_error(err: RegistryError, absolute: &str, typed: &str) -> RegistryError {
    if absolute == typed {
        return err;
    }
    let back = |text: String| text.replace(absolute, typed);
    match err {
        RegistryError::ManifestNotFound { path } => {
            RegistryError::ManifestNotFound { path: back(path) }
        }
        RegistryError::ManifestUnreadable { path, detail } => RegistryError::ManifestUnreadable {
            path: back(path),
            detail: back(detail),
        },
        RegistryError::ManifestInvalid { path, detail } => RegistryError::ManifestInvalid {
            path: back(path),
            detail: back(detail),
        },
        RegistryError::ContractIncompatible { path, detail } => {
            RegistryError::ContractIncompatible {
                path: back(path),
                detail: back(detail),
            }
        }
        other => other,
    }
}

/// The `hekma agent show <name> --json` document (story 1-7, AD-14).
///
/// A versioned wrapper carrying the SAME [`FLEET_SCHEMA_VERSION`] as the
/// `list --json` [`FleetListing`] (so `hekma --json` speaks ONE schema, AD-14) plus
/// the single instance's [`FleetEntry`]. Presentation-only — the engine owns the
/// domain types; this wraps one entry with the shared schema version for the
/// `show` surface.
#[derive(Serialize)]
struct ShowDocument {
    /// The Fleet document schema version ([`FLEET_SCHEMA_VERSION`]).
    schema_version: u32,
    /// The single instance's Fleet entry (runtime fields + honest metering seed).
    instance: FleetEntry,
}

impl ShowDocument {
    /// Wrap one [`FleetEntry`], stamping the current [`FLEET_SCHEMA_VERSION`].
    fn new(instance: FleetEntry) -> Self {
        Self {
            schema_version: FLEET_SCHEMA_VERSION,
            instance,
        }
    }
}

/// The `hekma agent usage <name> --json` document (story 4-3, FR-22/FR-26, AD-14).
///
/// A versioned wrapper mirroring [`ShowDocument`] exactly, carrying the named
/// instance's [`UsageView`] — the SAME snapshot type already embedded at
/// `FleetEntry.usage`, NOT a parallel usage type and NOT the event-stream
/// `UsageUpdateEvent` delta (a different type, routed to subscribers by story
/// 7-2). A SINGLE document, never NDJSON: usage is a snapshot, not a stream.
///
/// `schema_version` REUSES [`FLEET_SCHEMA_VERSION`] rather than minting a
/// `usage`-specific constant, because the governing rule across the CLI is that
/// `schema_version` tracks the serialized CONTENT-TYPE FAMILY, not the command:
/// the fleet-content commands (`list`/`show`/`usage`) all ride the fleet version,
/// `config get` has its own, and `logs` uses the engine's `LOG_SCHEMA_VERSION`.
#[derive(Serialize)]
struct UsageDocument {
    /// The Fleet document schema version ([`FLEET_SCHEMA_VERSION`]).
    schema_version: u32,
    /// The Agent Instance this usage snapshot belongs to.
    instance: String,
    /// The instance's Usage Ledger snapshot (tokens by scope + derived dollars).
    usage: UsageView,
}

impl UsageDocument {
    /// Wrap one instance's [`UsageView`], stamping [`FLEET_SCHEMA_VERSION`].
    fn new(instance: String, usage: UsageView) -> Self {
        Self {
            schema_version: FLEET_SCHEMA_VERSION,
            instance,
            usage,
        }
    }
}

/// The Fleet-wide `hekma agent usage --json` document (no name — story 4-3, FR-22).
///
/// The no-name counterpart of [`UsageDocument`], carrying the engine-computed
/// [`FleetTotals`] aggregate — the SAME type already embedded at
/// `FleetListing.totals` (reused, never forked), so the Fleet-wide usage scope is
/// a first-class scriptable surface without the full `list` payload. Rides
/// [`FLEET_SCHEMA_VERSION`] for the same content-type-family reason.
#[derive(Serialize)]
struct FleetUsageDocument {
    /// The Fleet document schema version ([`FLEET_SCHEMA_VERSION`]).
    schema_version: u32,
    /// The Fleet-WIDE usage + cost aggregate over every instance.
    totals: FleetTotals,
}

impl FleetUsageDocument {
    /// Wrap the Fleet-wide [`FleetTotals`], stamping [`FLEET_SCHEMA_VERSION`].
    fn new(totals: FleetTotals) -> Self {
        Self {
            schema_version: FLEET_SCHEMA_VERSION,
            totals,
        }
    }
}

/// The memory-document schema version (story 6-6 — the deferred Epic-5 wire
/// surface, frozen at the Adapter Contract v1 freeze).
///
/// A NEW content-family constant (value `1`), minted per the CLI's documented
/// rule that `schema_version` tracks the serialized CONTENT-TYPE FAMILY, not
/// the command: the fleet-content commands (`list`/`show`/`usage`) ride
/// [`FLEET_SCHEMA_VERSION`], `config get` has [`CONFIG_GET_SCHEMA_VERSION`],
/// `logs` uses the engine's `LOG_SCHEMA_VERSION` — and the memory commands now
/// own this one. The `memory attach|detach --json` documents are a v1
/// compatibility surface (PRD §7): any key change is the ONE intentional,
/// announced edit the freeze policy allows, never silent drift.
const MEMORY_SCHEMA_VERSION: u32 = 1;

/// The `hekma agent memory attach --json` document (story 6-6, AD-14).
///
/// Carries the attached backing's full typed read: the kind and guarantee
/// level in their snake_case wire forms (`filesystem`/`native`,
/// `managed_dir_byte_durable`/`home_persistence_only` — the stable strings
/// reserved for exactly this freeze and adopted VERBATIM), the engine-computed
/// managed directory (DC-1), and the DC-10 delivery fact (`declared`: whether
/// the adapter's declared config mapping targets the reserved `memory.dir`
/// key — always `false` for a `native` backing, which delivers nothing).
#[derive(Serialize)]
struct MemoryAttachDocument {
    /// The memory-document schema version ([`MEMORY_SCHEMA_VERSION`]).
    schema_version: u32,
    /// The Agent Instance the backing was attached to.
    instance: String,
    /// The backing kind (snake_case wire form, verbatim).
    kind: String,
    /// The NFR-7 guarantee level (snake_case wire form, verbatim).
    guarantee: String,
    /// The engine-computed managed directory (created for `filesystem`; the
    /// computed location only for `native`).
    dir: String,
    /// Whether the adapter's declared config mapping targets the reserved
    /// `memory.dir` key (the DC-10 delivery fact; always `false` for `native`).
    declared: bool,
}

/// The `hekma agent memory detach --json` document (story 6-6, AD-14). The
/// detachment is metadata-only, so the document is intentionally minimal: the
/// versioned confirmation that NOTHING is attached anymore. It deliberately
/// carries NO path — `hekma` never constructs the managed-directory name itself
/// (DC-1), and after a detach the engine reports no attachment to quote.
#[derive(Serialize)]
struct MemoryDetachDocument {
    /// The memory-document schema version ([`MEMORY_SCHEMA_VERSION`]).
    schema_version: u32,
    /// The Agent Instance the backing was detached from.
    instance: String,
}

/// Serialize the attach result into the pretty `memory attach --json` document
/// (a versioned [`MemoryAttachDocument`]). Pure (no engine, no I/O) so it is
/// unit-testable in-process; the CLI just prints the returned string.
fn memory_attach_json(
    instance: String,
    kind: MemoryBackingKind,
    guarantee: GuaranteeLevel,
    dir: String,
    declared: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let document = MemoryAttachDocument {
        schema_version: MEMORY_SCHEMA_VERSION,
        instance,
        kind: kind.as_str().to_string(),
        guarantee: guarantee.as_str().to_string(),
        dir,
        declared,
    };
    serde_json::to_string_pretty(&document).map_err(|e| serialize_error("memory attachment", e))
}

/// Serialize the detach result into the pretty `memory detach --json` document
/// (a versioned [`MemoryDetachDocument`]). Pure, as above.
fn memory_detach_json(instance: String) -> Result<String, Box<dyn std::error::Error>> {
    let document = MemoryDetachDocument {
        schema_version: MEMORY_SCHEMA_VERSION,
        instance,
    };
    serde_json::to_string_pretty(&document).map_err(|e| serialize_error("memory detachment", e))
}

/// Serialize the composed [`FleetListing`] into the pretty `list --json` document (a
/// versioned wrapper carrying the rows AND the Fleet-WIDE `totals`, story 3-5). Pure
/// (no engine, no I/O) so it is unit-testable in-process; the CLI just prints the
/// returned string to stdout. The listing is composed by the caller
/// ([`FleetListing::new`], which computes the aggregate from the rows), so this stays
/// a thin serialize. A serialize failure (not reachable for these plain serde structs)
/// becomes an [`AgentIo`] diagnostic rather than a panic.
fn fleet_json(listing: &FleetListing) -> Result<String, Box<dyn std::error::Error>> {
    serde_json::to_string_pretty(listing).map_err(|e| serialize_error("Fleet", e))
}

/// Serialize one entry into the pretty `show --json` document (a versioned
/// [`ShowDocument`]). Pure, for the same reason as [`fleet_json`].
fn show_json(entry: FleetEntry) -> Result<String, Box<dyn std::error::Error>> {
    let document = ShowDocument::new(entry);
    serde_json::to_string_pretty(&document).map_err(|e| serialize_error("instance", e))
}

/// Serialize one instance's [`UsageView`] into the pretty `usage <name> --json`
/// document (a versioned [`UsageDocument`]). Pure, for the same reason as
/// [`fleet_json`] — a SINGLE document (usage is a snapshot, not a stream).
fn usage_json(instance: String, usage: UsageView) -> Result<String, Box<dyn std::error::Error>> {
    let document = UsageDocument::new(instance, usage);
    serde_json::to_string_pretty(&document).map_err(|e| serialize_error("usage", e))
}

/// Serialize the Fleet-wide [`FleetTotals`] into the pretty `usage --json`
/// document (a versioned [`FleetUsageDocument`]). Pure, as above.
fn fleet_usage_json(totals: FleetTotals) -> Result<String, Box<dyn std::error::Error>> {
    let document = FleetUsageDocument::new(totals);
    serde_json::to_string_pretty(&document).map_err(|e| serialize_error("Fleet usage", e))
}

/// Reject a MALFORMED Agent Instance name before a command that resolves the
/// instance by scanning the Fleet ever looks it up (fix pass, M2).
///
/// Most `hekma` commands (`logs`, `stop`, `pause`, the human `show`, …) pass the raw
/// name into an engine call that validates it internally — `InstanceName::new`
/// inside `Supervisor::read_agent_log` / `Registry::effective_capabilities` — so a
/// name like `"Bad Name"` surfaces as [`RegistryError::InvalidName`] → exit `2`
/// (usage). `show --json` and `usage <name>`, however, resolve the instance with a
/// linear `find` over `fleet()` and then SYNTHESIZE [`RegistryError::NotFound`],
/// which reported the same malformed input as exit `3`. Validating here — through
/// the engine's PUBLIC [`hekma_engine::InstanceName`] newtype, the SAME rule the
/// engine applies internally, so `hekma` re-derives nothing (AD-2) — makes the code
/// uniformly `2` for every command.
fn validate_instance_name(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    hekma_engine::InstanceName::new(name)
        .map(|_| ())
        .map_err(|reason| {
            map_error(RegistryError::InvalidName {
                name: name.to_string(),
                reason,
            })
        })
}

/// Wrap a `serde_json` serialization failure into an [`AgentIo`] diagnostic. Not
/// reachable for the plain serde structs `--json` emits (serialization of a
/// derive-only struct cannot fail), so this is defense-in-depth, never a panic.
fn serialize_error(what: &str, err: serde_json::Error) -> Box<dyn std::error::Error> {
    AgentIo {
        message: format!("Failed to serialize the {what}: {err}"),
        ..Default::default()
    }
    .into()
}

/// `hekma agent show <name> [--json]` — render an instance's effective Capability
/// Declaration (AC1 "visible for the instance") plus its runtime status (story
/// 1-6, AC9): the current Lifecycle State, the active Restart Policy, the restart
/// count, the REAL story-3-1 Usage token totals + the REAL story-3-2 Token Budget
/// (ceilings + remaining + Breach Action, or `—`/`null` when un-budgeted), and —
/// for a `failed` instance — the failed cause.
///
/// `--json` mode (story 1-7) writes a single versioned document to STDOUT and
/// nothing else there: `{ schema_version, instance: <FleetEntry> }` — the SAME
/// [`FleetEntry`] shape `list --json` emits (RUNTIME fields only; the effective
/// Capability Declaration stays a human-`show` concern — decision recorded in the
/// Dev Agent Record). Output discipline (AD-12): result → stdout; the Epic-3
/// metering note + any read-back diagnostic → stderr.
pub fn show(name: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let facade = engine.blocking();

    if json {
        // Fix pass (M2): VALIDATE the name before the Fleet lookup, so a
        // MALFORMED name is a usage error (exit 2) rather than being reported as
        // "not found" (exit 3) merely because no Fleet row could ever match it.
        // Without this, `show --json` and the human `show` — which validates
        // inside `effective_capabilities` — disagreed on the same input.
        validate_instance_name(name)?;
        // AI-15: the SINGLE-INSTANCE registry lookup (`Engine::fleet_entry`) —
        // an O(1) keyed lookup whose errors surface directly, instead of reading
        // the whole Fleet and scanning it here (which also inherited a full
        // Fleet read's degradations just to find one row). The entry is still
        // composed by the same `fleet_entry_for` the list rows use, so the
        // `show` object remains byte-identical to that instance's `list` row; a
        // missing name surfaces the engine's own `RegistryError::NotFound` —
        // the SAME uniform not-found diagnostic (to stderr) the old path
        // synthesized.
        let mut entry = facade.fleet_entry(name).map_err(map_error)?;
        overlay_live_acp_context_usage(&mut entry);
        let gone_note = recorded_state_note(&entry);
        let upgraded_note = breach_default_note(&entry);
        let json = show_json(entry)?;
        println!("{json}");
        if let Some(note) = upgraded_note {
            // stderr beside the pure-JSON stdout (AD-12): the row's
            // `breach_default_upgraded` field carries it for machines.
            ui::note(note);
        }
        if let Some(note) = gone_note {
            ui::note(note);
        }
        // Nothing else follows the document (plan PR 2.6): the metering
        // boundary is `--help` and docs text now.
        return Ok(());
    }

    let caps = facade.effective_capabilities(name).map_err(map_error)?;
    // Runtime status (story 1-6, AC9): state + policy + restart count + failed
    // cause + the usage totals + Metering Source. A status read-back failure must
    // not fail `show`: the card still prints what is known (the capabilities)
    // and a warning says what is not. The usage/metering rows come from the Fleet
    // entry (the same read `list` uses), so `show` and `list` agree exactly.
    let look = ui::Look::stdout();
    match facade.instance_status(name) {
        Ok(status) => {
            let mut entry = facade
                .fleet()
                .ok()
                .and_then(|f| f.into_iter().find(|e| e.name.as_str() == name));
            if let Some(ref mut e) = entry {
                overlay_live_acp_context_usage(e);
            }
            show_card(look, name, &caps, Some(&status), entry.as_ref()).print();
            if let Some(note) = entry.as_ref().and_then(breach_default_note) {
                ui::note(note);
            }
            if let Some(note) = entry.as_ref().and_then(recorded_state_note) {
                ui::note(note);
            }
            // No metering note: the card's COST row already says when
            // dollars are off (plan PR 2.6).
        }
        Err(err) => {
            show_card(look, name, &caps, None, None).print();
            ui::warning(format!("Could not read runtime status for '{name}': {err}"));
        }
    }
    Ok(())
}

/// The `agent show` card (plan PR 2.5a): the instance and its state, its
/// runtime fields, the limits block `budget show` shares (USED / LIMIT, the
/// meter, LEFT), its usage and its capabilities.
///
/// `status` is `None` when the status read failed, and `entry` when the
/// Fleet read degraded: the card then shows what it has, and the usage and
/// budget rows fall back to the honest `—`. Every dollar goes through the
/// currency module: the usage value carries its `(estimated)` label inline,
/// and the limits block's figures sit under its `est. $` header.
fn show_card(
    look: ui::Look,
    name: &str,
    caps: &EffectiveCapabilities,
    status: Option<&hekma_engine::InstanceStatus>,
    entry: Option<&FleetEntry>,
) -> ui::card::Card {
    let dash = || FleetEntry::METERING_SEED_CELL.to_string();
    let state = status.map(|status| status.instance.state.as_str());
    let mut card = ui::card::Card::new(ui::card::heading(look, name, state));
    let mut fields: Vec<(String, String)> = Vec::new();
    if let Some(entry) = entry {
        fields.push(("KIND".into(), entry.kind.clone()));
    }
    // Story 15-2 (Fibery 176): the supervision indicator — `detached` (survives
    // engine exits) or `session` (dies with the engine session), or the honest
    // `—` when no live spawn record exists.
    if status.is_some() {
        fields.push((
            "SUPERVISION".into(),
            entry
                .and_then(|e| e.supervision)
                .map(|s| s.as_str().to_string())
                .unwrap_or_else(dash),
        ));
    }
    if let Some(status) = status {
        fields.push((
            "RESTARTS".into(),
            format!(
                "{} {} restart policy {}",
                status.restart_count,
                look.glyphs.dot(),
                status.restart_policy.as_str()
            ),
        ));
    }
    if status.is_some() {
        // The active Metering Source (AC-C).
        fields.push((
            "METERING".into(),
            entry
                .map(|e| e.metering_source.clone())
                .unwrap_or_else(|| "unknown".to_string()),
        ));
    }
    if let Some(entry) = entry {
        fields.push(("AGENT HOME".into(), entry.agent_home.clone()));
    }
    // For a failed instance, the last-known cause (the crash / crash-loop
    // detail), so the operator sees WHY it failed (AC9).
    if let Some(status) = status {
        if status.instance.state == LifecycleState::Failed {
            if let Some(cause) = &status.failed_cause {
                fields.push(("FAILED CAUSE".into(), cause.clone()));
            }
        }
    }
    card = card.fields(fields);
    if status.is_some() {
        card = match entry.and_then(|e| e.budget.as_ref().map(|budget| (e, budget))) {
            Some((entry, budget)) => {
                let rows: Vec<super::limits::LimitRow> = budget
                    .limit_uses_with(&hekma_engine::ScopeUsage::from(&entry.usage))
                    .into_iter()
                    .map(|limit| super::limits::LimitRow {
                        limit,
                        source: None,
                    })
                    .collect();
                let (columns, cells) = super::limits::limits_table(look, &rows);
                let mut card = if cells.is_empty() {
                    card
                } else {
                    card.grid(columns, cells)
                };
                let mut after = vec![(
                    "ON BREACH".into(),
                    super::limits::on_breach_text(budget.breach_action.as_str(), None),
                )];
                if !budget.policies.is_empty() {
                    after.push((
                        "LIMITS FROM".into(),
                        format!("policy {}", budget.policies.join(", ")),
                    ));
                }
                card = card.fields(after);
                card
            }
            None => card.fields(vec![("BUDGET".into(), dash())]),
        };
    }
    let mut tail: Vec<(String, String)> = Vec::new();
    if status.is_some() {
        // Usage is REAL (story 3-1): the cumulative totals, the current Run's
        // when it has any, and the labelled derived cost when a Rate prices
        // them. Story 14-3: a gapped acp instance shows the honest `—` and
        // its full tier notice, wrapped, never cut.
        tail.push((
            "USAGE".into(),
            entry.map(usage_entry_cell_show).unwrap_or_else(dash),
        ));
        // Cost (story 3-3): the labelled derived cumulative cost through the
        // currency module, or the honest inert note when no Rate is configured
        // (AC-B: dollar features are inert and SAY SO).
        tail.push((
            "COST".into(),
            cost_row_value(
                entry.and_then(|e| e.usage.cumulative_dollars.zip(e.usage.estimate_label)),
            ),
        ));
    }
    // Story 14-3 (T1): the ACP context-usage row — for an `acp` instance only,
    // the agent-reported CONTEXT figure in its own row, never inside the
    // billing usage above.
    if let Some(acp_entry) = entry.filter(|e| e.kind == "acp") {
        tail.push(("ACP CONTEXT".into(), acp_context_cell(acp_entry)));
    }
    tail.push((
        format!("CAPABILITIES ({})", caps.os),
        capabilities_text(look, caps),
    ));
    card.fields(tail)
}

/// The capabilities on one line, each level in its colour
/// (`pause: guaranteed · interaction: unsupported`), or `none declared`.
fn capabilities_text(look: ui::Look, caps: &EffectiveCapabilities) -> String {
    if caps.is_empty() {
        return "none declared".to_string();
    }
    caps.entries
        .iter()
        .map(|(capability, level)| {
            format!(
                "{}: {}",
                capability.as_str(),
                ui::status::status_label_on(look, level.as_str())
            )
        })
        .collect::<Vec<_>>()
        .join(&format!(" {} ", look.glyphs.dot()))
}

/// Render the effective (current-OS) Capability Declaration as a small table.
///
/// Command output → stdout (AD-12), reusing `ui/`. Each row is a capability
/// and its support level on the current OS.
fn render_capabilities(name: &str, caps: &EffectiveCapabilities) {
    let title = format!("Capabilities for {name} (OS: {})", caps.os);
    if caps.is_empty() {
        ui::info(format!("{title}: none declared"));
        return;
    }
    let columns = [
        ui::TableColumn::new("Capability", 12, 24),
        ui::TableColumn::new("Support (current OS)", 14, 20),
    ];
    let rows: Vec<Vec<ui::TableCell>> = caps
        .entries
        .iter()
        .map(|(capability, level)| {
            vec![
                ui::TableCell::skill(capability.as_str()),
                ui::TableCell::status(level.as_str()),
            ]
        })
        .collect();
    ui::print_table(&title, &columns, &rows);
}

/// `hekma agent remove <name> [--delete|--retain] [--force]`.
pub fn remove(
    name: &str,
    disposition: DispositionArg,
    force: bool,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    // `--force` is only meaningful for a running instance. If the caller did
    // not choose a disposition we default to retain (safe — never destroys data
    // silently); see DispositionArg docs.
    validate_instance_name(name)?;
    let resolved = disposition.resolve();
    let wire = match resolved {
        RemoveDisposition::Delete => "delete",
        RemoveDisposition::Retain => "retain",
    };
    let routed = route(
        "DELETE",
        &format!(
            "/v0/instances/{}?disposition={wire}&force={force}",
            segment(name)
        ),
        None,
    )
    .map_err(RoutedError::into_diagnostic)?;
    if json {
        return print_verb_document(&RemoveDocument {
            schema_version: VERB_DOCUMENT_SCHEMA_VERSION,
            verb: "remove",
            name,
            disposition: wire,
            host_pid: routed.host_pid,
        });
    }
    let verb = match resolved {
        RemoveDisposition::Delete => "removed (Agent Home deleted)",
        RemoveDisposition::Retain => "removed (Agent Home retained)",
    };
    ui::success(format!("Agent Instance {} {}", ui::skill_name(name), verb));
    Ok(())
}

/// The metering boundary in full (stories 3-1/3-2/3-3): `usage`/`budget` are
/// REAL token counts, and — WHEN a Rate is configured — the DERIVED dollar
/// cost, Cost Cap and remaining, every dollar figure LABELED an estimate
/// (AD-8/FR-23); with no Rate, dollar features are honestly INERT (AC-B).
/// It used to ride stderr after every `list`, `show` and `usage`; it now
/// lives in `agent list --help` and the docs, and the commands print
/// [`NO_RATE_NOTE`] only when it applies (plan PR 2.6).
pub(crate) const METERING_HELP: &str =
    "Usage and budget are real TOKEN counts from the Usage Ledger (a budget of '—' means no \
     budget is configured). Dollar figures appear only when a Rate is configured \
     (cost.rate.input and cost.rate.output, optionally cost.rate.cached), and every one is \
     an estimate: a column header says `est. $`, a cell says `(estimated)`. With no Rate, \
     dollar features are inert.";

/// The one conditional stderr note (AD-12) that replaced the long metering
/// note: printed by a human `list` or `usage` only when no figure it shows
/// is priced, so dollars are off (`show`'s COST row says so itself). With a Rate, the `est. $`
/// headers already say what the dollars are. Never printed after `--json`.
const NO_RATE_NOTE: &str =
    "dollars are off: no Rate configured (cost.rate.input / cost.rate.output)";

/// The guidance printed when the Fleet is EMPTY — shared by `list` and the
/// Fleet-wide `usage` (fix pass, L3) so both surfaces say the same thing rather
/// than `usage` silently reporting all-zero totals that look like real, consumed
/// nothing. `list` prints it to stdout in human mode (`ui::info`) and to stderr
/// under `--json`; `usage` routes it to stderr in BOTH modes (AD-12).
const EMPTY_FLEET_HINT: &str =
    "No Agent Instances registered yet. Register one with: hekma agent register <name> --kind <kind>";

/// The `hekma agent list` Budget column HEADER (story 3-3, FR-23/AD-8).
///
/// Honestly names BOTH dimensions the column now shows — a token budget AND an
/// ESTIMATED dollar Cost Cap — and carries the estimate qualifier ("est. $") in the
/// HEADER. The narrow Budget cell truncates with `…`; because the estimate label
/// lives here in the header (never in the truncatable cell), truncation can NEVER
/// strip the mandated estimate qualifier off a real dollar figure and leave a bare,
/// unlabeled dollar. Replaces the stale "Budget (tokens)" header, which mislabeled a
/// column that now also renders a dollar cap. (The `show` human view + `--json` are
/// fully labeled already; this is the `list`-surface fix.)
const BUDGET_LIST_HEADER: &str = "BUDGET (tok, est. $)";

/// The `hekma agent list` Usage column HEADER (story 11-4, AI-45 — the Usage-side
/// twin of [`BUDGET_LIST_HEADER`]).
///
/// With a Rate configured the Usage column renders a derived dollar cost next to
/// the token totals — an ESTIMATE. The narrow Usage column truncates with `…`, so
/// exactly like the Budget column the estimate qualifier ("est. $") lives HERE in
/// the header (never in the truncatable cell): truncation can NEVER strip the
/// mandated estimate qualifier off a real dollar figure and leave a bare,
/// unlabeled dollar. The cell renders the dollar BARE ([`DollarLabel::InHeader`]);
/// the wide `show` cell keeps its inline label ([`usage_cell_show`]).
const USAGE_LIST_HEADER: &str = "USAGE (tok, est. $)";

/// Render a [`UsageView`]'s CUMULATIVE totals as a compact human cell (story 3-1
/// tokens + story 3-3 dollars), e.g. `in 120 / out 340` or, with a Rate,
/// `in 120 / out 340 · $0.30 (estimated)`. The dollar figure is rendered THROUGH
/// the single currency module (AD-8) and appears ONLY when a Rate is configured
/// (`cumulative_dollars`/`estimate_label` present); with no Rate the cell is
/// tokens-only (honest inert dollar view — AC-B). Kept here so `list` and `show`
/// render the cumulative scope identically. The narrow `list` column shows
/// the CUMULATIVE scope only; the wide `show` Value column additionally surfaces the
/// current-Run scope via [`usage_cell_show`] (AC8 — tokens by BOTH scopes are legible
/// where the column can hold them; `--json` carries both on every surface).
///
/// `dollar_label` chooses WHERE the estimate qualifier lives — the same
/// parameterization [`budget_cell`] carries (story 11-4, AI-45: the `list` Usage
/// column is narrow and TRUNCATES, so it renders the dollar BARE with the
/// qualifier in the column header — [`USAGE_LIST_HEADER`] — FR-23), while the
/// wide `show` cell keeps the label INLINE. The CELL itself therefore never
/// carries a strippable label; the HEADER carries the qualifier and keeps it
/// for every width that can still render the header (the column's min_width
/// equals the header length). Examples: Inline → `in 120 / out 340 · $0.30
/// (estimated)`; InHeader → `in 120 / out 340 · $0.30`.
fn usage_cell(usage: &UsageView, dollar_label: DollarLabel) -> String {
    let tokens = format!(
        "in {} / out {}{}",
        usage.cumulative_input_tokens,
        usage.cumulative_output_tokens,
        cached_suffix(usage.cumulative_cached_tokens)
    );
    match (usage.cumulative_dollars, usage.estimate_label) {
        (Some(dollars), label) => {
            // The dollar renders ONE way or the other — a Some-dollars-with-
            // no-label state (possible only in a hand-built entry: the engine
            // derives the label from the same Rate that prices the dollars)
            // falls back to the INLINE-labeled form rather than silently
            // dropping a real dollar figure (surfaced-not-silent).
            let dollar = match (label, dollar_label) {
                (Some(_label), DollarLabel::InHeader) => render_dollars_bare(dollars),
                // The default label is Estimated (v1's only produced kind), so
                // the no-label fallback renders the honest inline estimate.
                _ => render_dollars(dollars, label.unwrap_or_default()),
            };
            format!("{tokens} · {dollar}")
        }
        // No Rate ⇒ tokens only (dollar view honestly inert — AC-B).
        (None, _) => tokens,
    }
}

/// The `show` "Usage (tokens)" cell (story 3-5, AC8 — tokens BY SCOPE on the wide
/// detail surface). Renders the CUMULATIVE scope (via [`usage_cell`], including the
/// LABELED dollar cost when a Rate exists, labeled inline — [`DollarLabel::Inline`])
/// AND — when the instance has a current Run with usage — the CURRENT-RUN token
/// scope. The flexible `show` Value column renders the whole cell only where the
/// table has room for its row; on a narrower terminal (80 columns is the piped
/// default) the cell is cut at the width, which can drop current-run figures or
/// land inside the dollar label. `show --json` (the `FleetEntry`) carries all four
/// token fields and every labeled figure whole. A non-running /
/// zero-current-run instance shows only the cumulative scope (the current-Run
/// scope is an honest absence, not a fabricated `run: in 0 / out 0`).
fn usage_cell_show(usage: &UsageView) -> String {
    let cumulative = usage_cell(usage, DollarLabel::Inline);
    let run_total = usage
        .current_run_input_tokens
        .saturating_add(usage.current_run_output_tokens);
    if run_total > 0 {
        format!(
            "cumulative {cumulative}; this run: in {} / out {}{}",
            usage.current_run_input_tokens,
            usage.current_run_output_tokens,
            cached_suffix(usage.current_run_cached_tokens)
        )
    } else {
        cumulative
    }
}

/// The optional ` / cached N` suffix for a token cell (story 14-6, D8) — the
/// cached-token SUBSET of the cell's input figure under the INPUT-INCLUSIVE
/// invariant. Rendered ONLY when the subset is KNOWN and non-zero: a known-zero
/// stays off the cell (compact), and an UNKNOWN subset — a pre-v7 ledger row —
/// stays off too, the honest absence (`—` on the wide `show` cell would overstate
/// the row; omitting says less, never a fabricated `cached 0`).
fn cached_suffix(cached: Option<u64>) -> String {
    match cached {
        Some(n) if n > 0 => format!(" / cached {n}"),
        _ => String::new(),
    }
}

/// Where the estimate qualifier (`(estimated)`) for a rendered dollar figure lives
/// on a given surface (FR-23/AD-8 — every rendered dollar MUST stay labeled).
///
/// The `show` "Value" column carries the label INLINE in the cell
/// (`… $0.20/$0.50 (estimated) …`). It is flexible: the whole cell renders only
/// where the table has room for its row; on a narrower terminal (80 columns is the
/// piped default) the cell is cut at the width, and the cut can land inside a
/// dollar label — `show --json` carries every labeled figure whole. The `list`
/// "Budget" column is NARROW and TRUNCATES with `…`, which could CHOP an inline
/// `(estimated)` off a real dollar figure and leave a bare, unlabeled dollar (the
/// FR-23 violation this fixes). So on `list` the qualifier lives in the COLUMN
/// HEADER ([`BUDGET_LIST_HEADER`]) and the cell renders the dollar value BARE — the
/// label can never be truncated because it is not in the cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DollarLabel {
    /// Append `(estimated)` inline in the cell (the wide `show` Value column).
    Inline,
    /// Omit the inline label; the qualifier lives in the column HEADER (the narrow,
    /// truncatable `list` Budget column).
    InHeader,
}

/// The `show` "Cost (estimated)" row value (story 3-3, AC-B): the DERIVED
/// cumulative dollar cost rendered THROUGH the single currency module + labeled
/// (AD-8) when a Rate is configured, or the honest INERT note when no Rate exists
/// (dollar features inert and SAY SO — never a fabricated `$0.00`). `dollars` is
/// `Some((cost, label))` iff a Rate is configured.
fn cost_row_value(dollars: Option<(Micros, EstimateLabel)>) -> String {
    match dollars {
        Some((cost, label)) => render_dollars(cost, label),
        None => format!(
            "{} (no Rate configured — dollar features inert)",
            FleetEntry::METERING_SEED_CELL
        ),
    }
}

/// Render the Fleet-WIDE total footer for the human `hekma agent list` (story 3-5,
/// AC-A/AC-B/AC5/AC7 — FR-22/FR-23). Summarizes the [`FleetTotals`] the engine
/// composed over the rows: total input/output tokens (always present — zero-not-
/// absent), and the total derived dollars THROUGH the single currency module
/// (AD-8), carrying the honesty of the aggregate:
///
/// * A COMPLETE dollar total (every metered instance priced): `≈ $X.XX (estimated)`.
/// * A PARTIAL total (a metered instance has no Rate): `≈ $X.XX (estimated; N
///   instances unpriced)` — the honest lower-bound note (AC5, SM-C3), NAMING how many
///   metered-but-unpriced rows the dollar sum omits so the reader knows the total's
///   basis (AC7). `N` is [`FleetTotals::unpriced_count`], computed by the engine
///   `domain` aggregate (`hekma` only renders it, with the singular "1 instance unpriced").
/// * NO instance has a Rate: the token total + an honest `—` dollar marker (AC4/AC5),
///   NEVER a fabricated `$0.00`.
///
/// The `≈` marks the figure a labeled estimate; the dollar DIGITS come ONLY from the
/// currency module ([`render_dollars_bare`]) and the estimate label is composed by
/// this caller — the narrow-column pattern 3-3 established (the label survives, FR-23,
/// and the `$` originates in the one module so the AD-8 grep-lint stays green; the CLI
/// never formats a `$` string itself). Pure (no engine, no I/O) so it is unit-testable
/// in-process; `list` prints the returned line to stdout as command output (AD-12).
fn fleet_total_footer(totals: &FleetTotals) -> String {
    let tokens = format!(
        "in {} / out {}{}",
        totals.total_input_tokens,
        totals.total_output_tokens,
        cached_suffix(totals.total_cached_tokens)
    );
    // The count of metered-but-unpriced rows that make the dollar total a lower bound
    // is carried on `totals.unpriced_count` (the engine `domain` computed it alongside
    // the sum — AD-2); the footer only NAMES it (AC5/AC7) on the partial path below.
    let dollars = match (totals.total_dollars, totals.estimate_label) {
        // A priced total: the bare dollar value through the ONE currency module, then
        // the estimate label (+ the honest lower-bound note when partial). `≈` marks it
        // an aggregate estimate. The label is ALWAYS present (FR-23 — no unlabeled
        // dollar); on a partial total it is folded together with the unpriced count.
        (Some(cost), Some(label)) => {
            let bare = render_dollars_bare(cost);
            if totals.dollars_partial {
                // A lower bound — say so, and NAME how many rows are unpriced (AC5/AC7):
                // "1 instance unpriced" / "N instances unpriced" (correct singular).
                let n = totals.unpriced_count;
                let unit = if n == 1 { "instance" } else { "instances" };
                format!("≈ {bare} ({label}; {n} {unit} unpriced)")
            } else {
                format!("≈ {bare} ({label})")
            }
        }
        // NO Rate anywhere ⇒ the dollar total is honestly absent (never $0.00).
        _ => format!(
            "{} (no Rate configured — dollars not derived)",
            FleetEntry::METERING_SEED_CELL
        ),
    };
    format!("Fleet total: {tokens} · {dollars}")
}

/// `hekma agent list [--json]` — render the Fleet (FR-4).
///
/// Human mode prints a table: Name, Kind, State, Restarts (story 1-6), the REAL
/// story-3-2 Token Budget column (ceilings + remaining + Breach Action, or `—`
/// when un-budgeted) + the REAL story-3-1 Usage token totals, and the Agent Home;
/// one stderr note explains the
/// metering boundary (AD-12: result → stdout, note → stderr). `--json` mode writes a single versioned
/// [`FleetListing`] document to STDOUT and nothing else there (AD-14: `hekma --json`
/// serializes the same struct the Host event stream will publish). Freshness
/// (≤2s, AC6) is structural: each invocation opens the engine and reads live
/// persisted state via [`hekma_engine::Engine::fleet`] — there is no cache, so
/// any committed transition is reflected on the next listing (a single DB read).
pub fn list(json: bool, wide: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let facade = engine.blocking();
    let mut entries = facade.fleet().map_err(map_error)?;
    overlay_live_fleet_acp_context_usage(&mut entries);
    // Compose the versioned document ONCE (story 1-7 + 3-5): it carries the rows AND
    // the Fleet-WIDE `totals`, computed PURELY from those rows by the engine `domain`
    // (`FleetListing::new` → `FleetTotals::from_entries`). Both the `--json` document
    // and the human footer read the SAME computed aggregate — one read pass, no second
    // ledger query, `hekma` never sums the ledger itself (AD-2).
    let listing = FleetListing::new(entries);

    if json {
        // AC5/AC9: the whole result is ONE JSON document to stdout (an empty Fleet
        // is a valid empty `instances` array + an all-zero/absent-dollars `totals`).
        // Any guidance/notes go to stderr so stdout is always parseable JSON.
        let empty = listing.instances.is_empty();
        let document = fleet_json(&listing)?;
        println!("{document}");
        for note in listing.instances.iter().filter_map(breach_default_note) {
            ui::note(note);
        }
        for note in listing.instances.iter().filter_map(recorded_state_note) {
            ui::note(note);
        }
        if empty {
            ui::note(EMPTY_FLEET_HINT);
        }
        // Nothing else follows the document (plan PR 2.6).
        return Ok(());
    }

    if listing.instances.is_empty() {
        ui::info(EMPTY_FLEET_HINT);
        return Ok(());
    }
    let mut entries: Vec<&FleetEntry> = listing.instances.iter().collect();
    // Attention first (plan PR 2.4a): failed, paused, running, in transition,
    // stopped, registered, then by name.
    entries.sort_by(|a, b| {
        (attention_rank(a.state), a.name.as_str()).cmp(&(attention_rank(b.state), b.name.as_str()))
    });
    let look = ui::Look::stdout();
    let rows: Vec<Vec<ui::TableCell>> =
        entries.iter().map(|entry| fleet_row(look, entry)).collect();
    let columns = fleet_columns();
    ui::Table {
        title: "Fleet",
        counts: fleet_counts(&listing.instances, look.glyphs.dot()),
        columns: &columns,
        rows: &rows,
        wide,
    }
    .print();
    // Story 3-5 (AC-A/AC-B): the Fleet-WIDE total footer — total tokens + the labeled
    // total dollars THROUGH the single currency module (AD-8), an honest lower-bound
    // note when partial, and a `—` (never $0.00) when no instance is Rate'd. It is
    // command output (a summary of the table above it), so it rides STDOUT (AD-12).
    println!(
        "{}",
        ui::Look::stdout()
            .glyphs
            .fold(&fleet_total_footer(&listing.totals))
    );
    // Story 14-3 (AI-18): the gapped acp instances' usage-gap notes ride STDERR —
    // the Usage cell can only show the `—` token, so the tier breakdown
    // (observed / sentinel / context state) is surfaced here, one note per gap,
    // through the established note channel (AD-12).
    for entry in entries.iter().filter(|e| e.usage_gap.is_some()) {
        ui::note(usage_gap_note(entry));
    }
    for note in entries
        .iter()
        .filter_map(|entry| recorded_state_note(entry))
    {
        ui::note(note);
    }
    if listing.totals.total_dollars.is_none() {
        ui::note(NO_RATE_NOTE);
    }
    Ok(())
}

/// Where a Lifecycle State sorts in the Fleet table: the ones that need
/// you first (plan PR 2.4a).
fn attention_rank(state: LifecycleState) -> u8 {
    match state {
        LifecycleState::Failed => 0,
        LifecycleState::Paused => 1,
        LifecycleState::Running => 2,
        LifecycleState::Starting | LifecycleState::Stopping => 3,
        LifecycleState::Stopped => 4,
        LifecycleState::Registered => 5,
    }
}

/// The Fleet title's counts: `3 agents · 1 running · 2 registered`, each
/// state present in attention order.
fn fleet_counts(entries: &[FleetEntry], dot: &str) -> String {
    let total = entries.len();
    let mut parts = vec![format!(
        "{total} agent{}",
        if total == 1 { "" } else { "s" }
    )];
    let mut states: Vec<LifecycleState> = entries.iter().map(|entry| entry.state).collect();
    states.sort_by_key(|state| attention_rank(*state));
    states.dedup();
    for state in states {
        let count = entries.iter().filter(|entry| entry.state == state).count();
        parts.push(format!("{count} {}", state.as_str()));
    }
    parts.join(&format!(" {dot} "))
}

/// The Fleet table's columns, most important first by priority (plan PR
/// 2.4a): NAME and STATE are essential, then BUDGET, USAGE, RESTARTS,
/// KIND and SUPERVISION drop in reverse order on a narrow terminal, and
/// AGENT HOME shows only under `--wide` (and on `agent show`).
///
/// Both money-bearing headers carry their "est. $" qualifier in the HEADER, not
/// the cell: the Budget column via [`BUDGET_LIST_HEADER`], the Usage column via
/// [`USAGE_LIST_HEADER`] (AI-45 — the same FR-23 treatment). A header is never
/// cut and a column is shown whole or not at all, so the qualifier is always
/// above any dollar figure the table shows. The cells therefore render the
/// dollar value BARE (DollarLabel::InHeader).
///
/// METERING-SOURCE SPLIT (AI-43, story 11-4): the active Metering Source is
/// surfaced on `hekma agent show`, `hekma agent list --json` (the
/// `metering_source` field), and `hekma agent usage`; it is not a `list` column.
fn fleet_columns() -> [ui::TableColumn; 8] {
    [
        ui::TableColumn::new("NAME", 4, 32).priority(0),
        ui::TableColumn::new("KIND", 4, 24).priority(5).clip(),
        ui::TableColumn::new("STATE", 5, 16).priority(0),
        // Story 15-2 (Fibery 176): the supervision indicator — `detached`
        // (survives engine exits) vs `session` (dies with the engine
        // session), or the honest `—` absence when no live spawn record
        // exists (a stopped/never-started instance never implies
        // supervised).
        ui::TableColumn::new("SUPERVISION", 11, 11).priority(6),
        ui::TableColumn::new("RESTARTS", 8, 8).priority(4).right(),
        ui::TableColumn::new(BUDGET_LIST_HEADER, 17, 48).priority(2),
        ui::TableColumn::new(USAGE_LIST_HEADER, 19, 48).priority(3),
        ui::TableColumn::new("AGENT HOME", 10, 64)
            .wide_only()
            .clip(),
    ]
}

/// One Fleet row.
fn fleet_row(look: ui::Look, entry: &FleetEntry) -> Vec<ui::TableCell> {
    // Story 15-2: the supervision marker — a live record renders its compact
    // `detached`/`session` label; NO record is the honest muted `—` (never an
    // implied supervised).
    let supervision_cell = match entry.supervision {
        Some(supervision) => ui::TableCell::plain(supervision.as_str().to_string()),
        None => ui::TableCell::muted(FleetEntry::METERING_SEED_CELL.to_string()),
    };
    vec![
        ui::TableCell::skill(entry.name.as_str()),
        ui::TableCell::plain(entry.kind.clone()),
        ui::TableCell::status(entry.state.as_str()),
        supervision_cell,
        ui::TableCell::plain(entry.restart_count.to_string()),
        fleet_budget_cell(look, entry),
        // Usage is REAL (story 3-1): the cumulative token totals — plus, with a
        // Rate, the derived dollar rendered BARE (AI-45): the estimate qualifier
        // lives in the Usage column HEADER ([`USAGE_LIST_HEADER`]). Story 14-3: a
        // gapped acp instance renders the honest `—` (muted, like the absent
        // budget); the full tier notice rides the stderr note.
        if entry.usage_gap.is_some() {
            ui::TableCell::muted(usage_entry_cell(entry, DollarLabel::InHeader))
        } else {
            ui::TableCell::plain(usage_entry_cell(entry, DollarLabel::InHeader))
        },
        ui::TableCell::muted(entry.agent_home.clone()),
    ]
}

/// The Fleet row's BUDGET cell (plan PR 2.3b): the meter of the tightest
/// limit, picked by the engine against the instance's real totals (so an
/// overrun shows), what is left of it, and `+N` for the other limits; a
/// budget with an action but no ceiling shows the action; no budget is the
/// honest muted `—`. Dollars go through the currency module, bare under the
/// `est. $` header.
fn fleet_budget_cell(look: ui::Look, entry: &FleetEntry) -> ui::TableCell {
    let Some(budget) = entry.budget.as_ref() else {
        return ui::TableCell::muted(FleetEntry::METERING_SEED_CELL.to_string());
    };
    let uses = budget.limit_uses_with(&hekma_engine::ScopeUsage::from(&entry.usage));
    match super::limits::meter_cell(look, &uses) {
        Some(cell) => ui::TableCell::plain(cell),
        None => ui::TableCell::plain(format!("({})", budget.breach_action.as_str())),
    }
}

/// `hekma agent usage [<name>] [--json]` — a focused, scriptable read of the Usage
/// Ledger (story 4-3, FR-22/FR-26).
///
/// The two scopes FR-22 names, mirroring `show` (named) / `list` (Fleet-wide):
/// with `<name>` → that instance's [`UsageView`] snapshot; with NO name → the
/// Fleet-wide [`FleetTotals`] aggregate. Both are composed from the SAME facade
/// read (`fleet()` → [`FleetListing::new`]) that `list`/`show` use, so the token
/// totals equal the Usage Ledger — and each other — EXACTLY (the FR-22 honesty
/// discipline). This command re-reads nothing and sums nothing itself: the engine
/// `domain` owns the aggregate (AD-2).
///
/// `--json` writes ONE versioned document to stdout and nothing else there (a
/// [`UsageDocument`] / [`FleetUsageDocument`], both riding [`FLEET_SCHEMA_VERSION`])
/// — NOT NDJSON; that shape is `logs`-only, for its unbounded stream. The human
/// form renders a focused table whose dollar figures route through the SINGLE
/// currency module and stay labeled (AD-8/FR-23); on the wire, dollars are integer
/// micros + the label, NEVER a `$` string (AD-14). Output discipline (AD-12): the
/// result → stdout, the metering note → stderr. No secret reaches either surface
/// (AD-10 — this reads ledger counters only).
pub fn usage(name: Option<&str>, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let facade = engine.blocking();
    let entries = facade.fleet().map_err(map_error)?;

    match name {
        // Named: the instance's own UsageView snapshot — the SAME object
        // `list`/`show --json` already carry at `FleetEntry.usage`. An unknown
        // name is the uniform not-found diagnostic (stderr, exit 3), exactly as
        // `show --json` resolves a missing instance.
        Some(name) => {
            // Fix pass (M2): VALIDATE first — see `validate_instance_name`. A
            // malformed name is exit 2 here, uniform with `logs`/`stop`/`show`,
            // instead of the exit 3 the bare `find` below would otherwise yield.
            validate_instance_name(name)?;
            let entry = entries
                .into_iter()
                .find(|e| e.name.as_str() == name)
                .ok_or_else(|| {
                    map_error(RegistryError::NotFound {
                        name: name.to_string(),
                    })
                })?;
            if json {
                let document = usage_json(entry.name.as_str().to_string(), entry.usage)?;
                println!("{document}");
            } else {
                render_usage_instance(&entry);
                if entry.usage.cumulative_dollars.is_none() {
                    ui::note(NO_RATE_NOTE);
                }
            }
        }
        // Fleet-wide: the engine-computed aggregate over the SAME rows `list`
        // sums, via `FleetListing::new` — so this total can never drift from the
        // one `list` shows (it is literally the same computation).
        None => {
            let listing = FleetListing::new(entries);
            // Fix pass (L3): an EMPTY Fleet gets the same honest guidance `list`
            // prints, so a Fleet-wide `usage` of all zeros is never mistaken for
            // "registered instances that consumed nothing". It rides STDERR in
            // BOTH modes (AD-12), so `--json` stdout stays a pure document.
            if listing.instances.is_empty() {
                ui::note(EMPTY_FLEET_HINT);
            }
            let totals = listing.totals;
            if json {
                let document = fleet_usage_json(totals)?;
                println!("{document}");
            } else {
                // Reuse the SAME honest footer `list` prints (labeled dollars via
                // the one currency module, an explicit lower-bound note when the
                // total is partial, `—` rather than a fabricated $0.00).
                println!(
                    "{}",
                    ui::Look::stdout().glyphs.fold(&fleet_total_footer(&totals))
                );
                if totals.total_dollars.is_none() && !listing.instances.is_empty() {
                    ui::note(NO_RATE_NOTE);
                }
            }
        }
    }
    Ok(())
}

/// Render one instance's [`UsageView`] as the focused human `usage` table (story
/// 4-3): tokens by BOTH scopes (cumulative + current-run), the DERIVED dollar cost
/// per scope, and the active Metering Source.
///
/// Every dollar figure routes through the SINGLE currency module via the shared
/// [`cost_row_value`] (AD-8) and therefore always carries its
/// `estimated`/`reconciled` label (FR-23); with no Rate configured it renders the
/// honest inert note instead of a fabricated `$0.00` (AC-B). As in `show`, the
/// label rides INLINE in the cell: the flexible `Value` column renders the whole
/// cell only where the table has room for its row, a narrower terminal cuts it at
/// the width (possibly inside a label), and `usage --json` carries every figure
/// whole. Result → stdout (AD-12).
fn render_usage_instance(entry: &FleetEntry) {
    let usage = &entry.usage;
    let title = format!("Usage for {}", entry.name.as_str());
    let columns = [
        ui::TableColumn::new("Field", 14, 22),
        ui::TableColumn::flexible("Value", 14),
    ];
    let rows = vec![
        vec![
            ui::TableCell::plain("Cumulative tokens"),
            ui::TableCell::plain(format!(
                "in {} / out {}{}",
                usage.cumulative_input_tokens,
                usage.cumulative_output_tokens,
                cached_suffix(usage.cumulative_cached_tokens)
            )),
        ],
        vec![
            ui::TableCell::plain("Cumulative cost"),
            ui::TableCell::plain(cost_row_value(
                usage.cumulative_dollars.zip(usage.estimate_label),
            )),
        ],
        vec![
            ui::TableCell::plain("Current-run tokens"),
            ui::TableCell::plain(format!(
                "in {} / out {}{}",
                usage.current_run_input_tokens,
                usage.current_run_output_tokens,
                cached_suffix(usage.current_run_cached_tokens)
            )),
        ],
        vec![
            ui::TableCell::plain("Current-run cost"),
            ui::TableCell::plain(cost_row_value(
                usage.current_run_dollars.zip(usage.estimate_label),
            )),
        ],
        vec![
            ui::TableCell::plain("Metering source"),
            ui::TableCell::plain(entry.metering_source.clone()),
        ],
    ];
    ui::print_table(&title, &columns, &rows);
}

/// `hekma agent start <name> [--detach]` — start a registered Agent Instance
/// (AC1/AC2).
///
/// Asks the local Service Host to start the instance and prints the
/// new Lifecycle State (`running`) to stdout on success. On a launch failure the
/// instance lands in `failed`, and a miette diagnostic preserving the adapter's
/// diagnostic goes to stderr (AC2). Output discipline (AD-12): result → stdout,
/// diagnostics/notices → stderr.
///
/// SUPERVISION (story 21-4, AD-20): the start runs under the local Service
/// Host that owns the state root (found, or auto-started in the background),
/// so the agent OUTLIVES this command and its terminal and stays supervised —
/// crash detection, budget enforcement and event delivery continue — until
/// `hekma agent stop` (or the host's own drain). The stderr notice names the
/// host's pid and the stop command.
///
/// DETACHED START (`--detach`, story 12-1): the child's handle is disarmed at
/// spawn, so the agent also survives the HOST's crash or kill (a normal host
/// stop drains it unless its Shim is released in Handoff Mode, and an in-place
/// upgrade stops it unless it runs in its own Shim); while the host runs it
/// is supervised, and a later host re-adopts it. An `engine-observed`
/// instance is still refused before any side effect (its metering listener
/// lives in the host and a host exit would strand it —
/// [`EngineError::DetachRefused`] → `AgentDetachRefused`).
/// OPEN APP (`--open`): runs pre-flight checks (supported agent and interactive
/// terminal) before calling `/start`, then launches the agent's own interactive
/// app (`opencode --standalone --session <id> <agent_home>`) with model calls
/// still routed through Hekma's metering proxy (and a short-lived child Run Key
/// under key custody, closed on exit). When the app exits, the supervised agent
/// stays running under the Service Host.
pub fn start(
    name: &str,
    detach: bool,
    follow: bool,
    open: bool,
    cwd: Option<&str>,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    if open {
        super::open::preflight(name)?;
    }
    let prior = state_before(name);
    if let Some(dir) = cwd {
        // Avoid mutating persisted config when the instance is already active
        // (let `/start` return its standard invalid-transition refusal).
        if !matches!(
            prior,
            Some(LifecycleState::Running | LifecycleState::Paused | LifecycleState::Starting)
        ) {
            let resolved = resolve_cli_cwd(dir)?;
            route(
                "PUT",
                &format!("/v0/instances/{}/config", segment(name)),
                Some(json!({ "key": "cwd", "value": resolved })),
            )
            .map_err(RoutedError::into_diagnostic)?;
        }
    }
    let body = detach.then(|| json!({ "detach": true }));
    let waiting = waiting_line(json, format!("starting {name}"), None);
    let routed = route(
        "POST",
        &format!("/v0/instances/{}/start", segment(name)),
        body,
    );
    drop(waiting);
    let routed = routed.map_err(RoutedError::into_diagnostic)?;
    let entry = routed.instance_or_err(name)?;
    if json {
        print_verb_document(&StartDocument {
            schema_version: VERB_DOCUMENT_SCHEMA_VERSION,
            verb: "start",
            name: entry.name.as_str(),
            prior_state: prior,
            instance: &entry,
            host_pid: routed.host_pid,
            detached: detach,
        })?;
    } else {
        let supervision = entry
            .supervision
            .map(|supervision| supervision.as_str().to_string())
            .unwrap_or_default();
        ui::success_line(ui::verb::transition_line(
            ui::Look::stdout(),
            entry.name.as_str(),
            "started",
            prior.as_ref().map(LifecycleState::as_str),
            entry.state.as_str(),
            &[supervision, format!("host pid {}", routed.host_pid)],
        ));
        // Command result to stdout: the new Lifecycle State. Kept for one
        // more release (D7): `--json` carries it now, and the bare word goes
        // in the next minor.
        println!("{}", entry.state);
    }
    if detach {
        // Story 12-1, reworded by 21-4 — the detached notice to STDERR
        // (AD-12): the handle is disarmed, so the agent survives the host's
        // crash or kill; a normal host stop drains it like any other agent
        // unless its Shim releases it (Handoff Mode on). Supervised while
        // the host runs.
        ui::note(format!(
            "detached: the agent's process is not tied to the local Service Host (pid {pid}) \
             and keeps running if that host crashes or is killed. A normal host stop \
             (SIGTERM, SIGINT) stops it like any other agent, unless it runs in its own Shim \
             with Handoff Mode on; an in-place upgrade (hekma serve --upgrade, hekma \
             self-update) stops it unless it runs in its own Shim. While the host runs it is supervised; after a crash the next hekma command's \
             host re-adopts it, and until then there is no crash detection, no budget \
             enforcement and no usage/event delivery. Stop it with: hekma agent stop {name}",
            pid = routed.host_pid,
        ));
    } else if !json && !open {
        // Story 21-4 — the agent runs under the host and outlives this
        // command (AD-12: notices → stderr, never stdout). Under `--open`,
        // `open_after_start` prints this reminder once after the app exits.
        ui::note(format!(
            "the agent runs under the local Service Host (pid {pid}) and keeps running after \
             this command exits; stop it with: hekma agent stop {name}",
            pid = routed.host_pid,
        ));
    }
    if follow {
        return logs(name, LogsArgs::follow());
    }
    if open {
        return super::open::open_after_start(name, &entry, routed.value.as_ref(), routed.host_pid);
    }
    if !json {
        ui::next_hint(&format!("hekma agent logs {name} --follow"));
    }
    Ok(())
}

/// The schema version of the `--json` documents `agent start`, `register`,
/// `remove` and `send` print (D12). A frozen v1 surface: keys are only ever
/// added.
pub(crate) const VERB_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// `agent start --json` (schema v1).
#[derive(Serialize)]
struct StartDocument<'a> {
    schema_version: u32,
    verb: &'static str,
    name: &'a str,
    /// The state before the start, `null` when it could not be read.
    prior_state: Option<LifecycleState>,
    /// The host's read-back of the agent, as one `agent list --json` row.
    instance: &'a FleetEntry,
    host_pid: u32,
    detached: bool,
}

/// `agent register --json` (schema v1).
#[derive(Serialize)]
struct RegisterDocument<'a> {
    schema_version: u32,
    verb: &'static str,
    name: &'a str,
    instance: &'a FleetEntry,
    host_pid: u32,
}

/// `agent remove --json` (schema v1).
#[derive(Serialize)]
struct RemoveDocument<'a> {
    schema_version: u32,
    verb: &'static str,
    name: &'a str,
    /// `retain` or `delete`: what became of the Agent Home.
    disposition: &'a str,
    host_pid: u32,
}

/// `agent send --json` (schema v1).
#[derive(Serialize)]
struct SendDocument<'a> {
    schema_version: u32,
    verb: &'static str,
    name: &'a str,
    host_pid: u32,
}

/// Print one verb's `--json` document (pretty, one document on stdout).
fn print_verb_document(document: &impl Serialize) -> Result<(), Box<dyn std::error::Error>> {
    let text = serde_json::to_string_pretty(document).map_err(|e| serialize_error("result", e))?;
    println!("{text}");
    Ok(())
}

/// An agent's Lifecycle State before a verb acts on it, for the verb line's
/// `<before> → <after>`. A read-only read that never starts a host; when it
/// cannot be read (no state yet, an older schema) the line shows only the
/// state after, never a guessed one.
fn state_before(name: &str) -> Option<LifecycleState> {
    let engine = Engine::open_read_only(None).ok()?;
    let entry = engine.blocking().fleet_entry(name).ok()?;
    Some(entry.state)
}

/// The waiting line for a verb that may take a while (`ui::ticker`); none
/// under `--json`.
fn waiting_line(json: bool, doing: String, bound: Option<u64>) -> ui::ticker::Ticker {
    if json {
        ui::ticker::Ticker::idle()
    } else {
        ui::ticker::Ticker::start(doing, bound)
    }
}

/// The Service Host's stop-window bounds (the Control API's `window_secs`
/// range — the same bounds as `hekma serve --stop-window`).
const STOP_WINDOW_MIN_SECS: u64 = hekma_host::MIN_STOP_WINDOW_SECS;
const STOP_WINDOW_MAX_SECS: u64 = hekma_host::MAX_STOP_WINDOW_SECS;

/// `--timeout <secs>` as the Service Host serves it: within
/// 1..=86400 s (a zero window would be an instant kill, a longer one a
/// lifetime), a value outside served at the nearest bound — and said so
/// (AI-18). Every stop path (an agent, a run id, a Selector) uses it.
pub(crate) fn served_stop_window(secs: u64) -> u64 {
    let served = secs.clamp(STOP_WINDOW_MIN_SECS, STOP_WINDOW_MAX_SECS);
    if served != secs {
        ui::note(format!(
            "--timeout {secs} is served as a {served}s window (the stop window is bounded to \
             {STOP_WINDOW_MIN_SECS}..={STOP_WINDOW_MAX_SECS} seconds)"
        ));
    }
    served
}

/// `hekma agent stop <name> [--timeout <secs>]` — stop a running Agent Instance
/// (AC3/AC4).
///
/// Asks the local Service Host to stop the instance with the graceful window
/// (default 30s, or `--timeout <secs>`, served within the host's bounds). Prints the final state
/// (`stopped`) to stdout, or the uniform invalid-transition diagnostic (e.g.
/// stop on `stopped`, AC4) to stderr.
pub fn stop(name: &str, timeout_secs: Option<u64>) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    let window = timeout_secs.map(served_stop_window);
    let body = window.map(|secs| json!({ "window_secs": secs }));
    let prior = state_before(name);
    let started = Instant::now();
    // The bound is shown only when this command sets the window: without
    // `--timeout` the host's own stop window applies, which this command
    // does not know, so the line counts seconds without a guessed bound.
    let waiting = waiting_line(false, format!("stopping {name}"), window);
    let routed = route(
        "POST",
        &format!("/v0/instances/{}/stop", segment(name)),
        body,
    );
    drop(waiting);
    let routed = routed.map_err(RoutedError::into_diagnostic)?;
    let entry = routed.instance_or_err(name)?;
    ui::success_line(ui::verb::transition_line(
        ui::Look::stdout(),
        entry.name.as_str(),
        "stopped",
        prior.as_ref().map(LifecycleState::as_str),
        entry.state.as_str(),
        &[ui::verb::after(started.elapsed())],
    ));
    // Command result to stdout: the final Lifecycle State (kept one more
    // release, D7).
    println!("{}", entry.state);
    Ok(())
}

/// `hekma agent pause <name>` — pause a running Agent Instance with honest, per-OS
/// semantics (AC2/AC3/AC6 — "surfaced not silent").
///
/// Asks the local Service Host to pause the instance. On success prints the new state
/// (`paused`) to stdout; then — per the AC2 honesty contract — re-reads the
/// effective Capability Declaration and, if pause is `BestEffort` on this OS,
/// emits a VISIBLE qualifier NOTE to STDERR (never a silent success; the
/// machine-readable half rides in the transition event's `pause-best-effort`
/// cause). On `unsupported` the engine fails fast and we render
/// [`AgentCapabilityUnsupported`] quoting the declaration to stderr with a
/// non-zero exit (AC3). Output discipline (AD-12): result → stdout, the
/// qualifier note/diagnostics → stderr.
pub fn pause(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    let prior = state_before(name);
    let routed = route(
        "POST",
        &format!("/v0/instances/{}/pause", segment(name)),
        None,
    )
    .map_err(RoutedError::into_diagnostic)?;
    let entry = routed.instance_or_err(name)?;
    ui::success_line(ui::verb::transition_line(
        ui::Look::stdout(),
        entry.name.as_str(),
        "paused",
        prior.as_ref().map(LifecycleState::as_str),
        entry.state.as_str(),
        &[],
    ));
    // Command result to stdout: the new Lifecycle State (kept one more
    // release, D7).
    println!("{}", entry.state);
    ui::next_hint(&format!("hekma agent resume {name}"));
    // AC2 honesty: if pause is best-effort on this OS, surface the
    // qualifier to STDERR (the human half of "surfaced not silent").
    note_if_best_effort(name, "pause");
    Ok(())
}

/// `hekma agent resume <name>` — resume a paused Agent Instance (AC2/AC6).
///
/// The symmetric counterpart of [`pause`]: prints the new state (`running`) to
/// stdout, and if pause is best-effort on this OS emits the resume qualifier note
/// to stderr.
pub fn resume(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    let prior = state_before(name);
    let routed = route(
        "POST",
        &format!("/v0/instances/{}/resume", segment(name)),
        None,
    )
    .map_err(RoutedError::into_diagnostic)?;
    let entry = routed.instance_or_err(name)?;
    ui::success_line(ui::verb::transition_line(
        ui::Look::stdout(),
        entry.name.as_str(),
        "resumed",
        prior.as_ref().map(LifecycleState::as_str),
        entry.state.as_str(),
        &[],
    ));
    // Command result to stdout: the new Lifecycle State (kept one more
    // release, D7).
    println!("{}", entry.state);
    note_if_best_effort(name, "resume");
    // A budget `pause` that could not pause the agent, or an Operator hold
    // on its own Run, still parks its calls (AI-18): the host says so.
    if let Some(why) = routed
        .value
        .as_ref()
        .and_then(|v| v["still_parked"].as_str())
    {
        ui::note(format!("'{name}' resumed, but {why}"));
    }
    Ok(())
}

/// `hekma agent drain <name> [--timeout-ms <ms>]` — the DRAIN composite
/// (story 18-4): pause the running agent via its adapter's declared
/// `[lifecycle.pause]` COMMAND (cooperative — no OS signal), wait — bounded —
/// for the declared idle signal, then stop it through the ordinary ladder.
///
/// BOTH outcomes exit `0` — the drain's last step (the stop) is unconditional,
/// so a drain that outlives its bound still stopped the agent honestly. A
/// completed drain prints the final state (`stopped`) to stdout; a TIMED-OUT
/// drain additionally emits a VISIBLE note to stderr (`ui::note`, AD-12:
/// results → stdout, notes → stderr) naming the honest `completed: false`
/// outcome the engine recorded on the instance's final transition. The bound
/// is the three-tier rule: `--timeout-ms` > the manifest's
/// `[drain].timeout_ms` > the engine default (30s).
pub fn drain(name: &str, timeout_ms: Option<u64>) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    let body = timeout_ms.map(|ms| json!({ "timeout_ms": ms }));
    let prior = state_before(name);
    let started = Instant::now();
    // No bound on the line: the drain's wait bound may come from the
    // manifest, and the stop that follows uses the host's own window, so
    // any total this command printed would be a guess.
    let waiting = waiting_line(false, format!("draining {name}"), None);
    let routed = route(
        "POST",
        &format!("/v0/instances/{}/drain", segment(name)),
        body,
    );
    drop(waiting);
    let routed = routed.map_err(RoutedError::into_diagnostic)?;
    let entry = routed.instance_or_err(name)?;
    let document = routed.value.unwrap_or(Value::Null);
    let completed = document["completed"].as_bool().unwrap_or(true);
    let waited_ms = document["waited_ms"].as_u64().unwrap_or(0);
    ui::success_line(ui::verb::transition_line(
        ui::Look::stdout(),
        entry.name.as_str(),
        "drained",
        prior.as_ref().map(LifecycleState::as_str),
        entry.state.as_str(),
        &[ui::verb::after(started.elapsed())],
    ));
    // Command result to stdout: the final Lifecycle State (kept one more
    // release, D7).
    println!("{}", entry.state);
    if !completed {
        // Timed-out honesty (surfaced, not silent — AI-18): the bound burned
        // before the declared wait completed. The instance WAS stopped
        // anyway, and the engine recorded the outcome on its final
        // transition — this note makes sure the operator sees it, never a
        // silent success.
        ui::note(format!(
            "the drain's bounded wait did NOT complete within {waited_ms}ms (timed out); the \
             instance was stopped anyway and the outcome is recorded on its final transition"
        ));
    }
    Ok(())
}

/// `hekma agent send <name> <text>` — send text input to a running Agent
/// Instance's native input channel (story 4.1, FR-24).
///
/// Asks the local Service Host to write the text to the agent's input. Unlike `pause`/`resume`,
/// `send` is not a lifecycle transition, so there is no new Lifecycle State to
/// print — on success only a confirmation goes to stdout. Failure modes,
/// mapped by [`map_engine_error`]: the instance is not `running`
/// ([`AgentNotRunning`]); interaction is `unsupported` on this OS, quoting the
/// Capability Declaration ([`AgentCapabilityUnsupported`]); or the instance is
/// running but the host holds no live stdin pipe for it, e.g. an instance the
/// host ADOPTED rather than started ([`AgentInteractionUnavailable`]). Story
/// 21-4: the send goes through the local Service Host, which holds the pipe
/// of every agent it started — so it reaches an agent a separate `start`
/// command started.
pub fn send(name: &str, text: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    let routed = route(
        "POST",
        &format!("/v0/instances/{}/send", segment(name)),
        Some(json!({ "text": text })),
    )
    .map_err(RoutedError::into_diagnostic)?;
    if json {
        return print_verb_document(&SendDocument {
            schema_version: VERB_DOCUMENT_SCHEMA_VERSION,
            verb: "send",
            name,
            host_pid: routed.host_pid,
        });
    }
    ui::success(format!(
        "Sent input to Agent Instance {}",
        ui::skill_name(name)
    ));
    Ok(())
}

/// How often `hekma agent logs --follow` polls for new output (story 4-2,
/// Assumption 7) — a reasonable default left unspecified by any source
/// document, mirroring `STOP_POLL_INTERVAL`'s existing precedent
/// (`backends/unix/mod.rs`) of a hardcoded short interval rather than a
/// configurable one.
const LOGS_FOLLOW_POLL_INTERVAL: Duration = Duration::from_millis(300);

/// How long AC-C's final drain (below) may retry after a non-`running`
/// transition is observed, before giving up and printing the exit note
/// (fix pass, M2, review of #80). `Supervisor::transition_with_log_capture`
/// writes `output.log`'s engine line SYNCHRONOUSLY now (fix pass, H1 — no
/// background writer thread/channel is involved anymore), but it does so
/// AFTER first persisting the new state to the DB (`registry.set_state`) —
/// two separate steps within the SAME call, not one atomic unit. `hekma agent
/// logs --follow` runs in a SEPARATE process from whatever transitions the
/// instance (e.g. a concurrent `hekma agent stop`), so it can observe the NEW
/// state via `instance_status` (step one) a moment before that OTHER
/// process has finished the engine-line write (step two) — a real,
/// cross-process race, distinct from (and independent of) the reader/tailer
/// mechanics. Retrying briefly here closes the common shape of the race —
/// a line landing before ANY content does (quiet polls keep retrying) or
/// while output is still flowing (content extends the drain). What it does
/// NOT guarantee: a line landing only after the settling quiet poll is
/// the rule's named residual — see [`final_drain_settles`]. Mirrors
/// `crates/hekma-engine/tests/logs.rs`'s
/// `follow_drains_and_exits_cleanly_on_stop`'s own accommodation for this
/// exact race (there, a 3s bound); kept short here since the remaining gap
/// between the two steps is normally sub-millisecond.
const FOLLOW_FINAL_DRAIN_BOUND: Duration = Duration::from_secs(2);

/// How often the final-drain retry (above) re-polls while waiting.
const FOLLOW_FINAL_DRAIN_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// Test-only observability for the final drain (above): when set to a
/// non-empty value, entering the drain prints one marker line
/// ([`LOGS_FOLLOW_DRAIN_MARKER`]) to stderr. Integration tests that must
/// create on-disk content STRICTLY after every steady-state read — so the
/// session's first non-empty raw read provably happens inside the drain's
/// retry loop — synchronize on that observed marker instead of on any
/// poll-interval margin (a parent descheduled past the interval would
/// otherwise race its own content into the wrong arm). Nothing is emitted
/// when the knob is unset, so ordinary runs stay byte-identical.
///
/// Compiled ONLY into debug/dev builds (`cfg(debug_assertions)`, round 5 of
/// #404): integration tests spawn the dev-profile binary
/// (`CARGO_BIN_EXE_hekma`), so they keep the sync hook, while RELEASE
/// binaries carry no `HEKMA_TEST_*` read at all — this is otherwise the
/// only test knob production code reads, and a released binary must not
/// grow an undocumented stderr line just because some environment happens
/// to export the variable (a CI job or shell copying a test env file would
/// get `logs-follow: final drain entered` from every follow that drains).
#[cfg(debug_assertions)]
const LOGS_FOLLOW_DRAIN_MARKER_ENV: &str = "HEKMA_TEST_LOGS_FOLLOW_DRAIN_MARKER";

/// The marker line printed at drain entry under
/// [`LOGS_FOLLOW_DRAIN_MARKER_ENV`].
#[cfg(debug_assertions)]
const LOGS_FOLLOW_DRAIN_MARKER: &str = "logs-follow: final drain entered";

/// Emit the test-only drain-entry marker when
/// [`LOGS_FOLLOW_DRAIN_MARKER_ENV`] is set (see its docs for the sync
/// contract). Debug/dev builds only.
#[cfg(debug_assertions)]
fn emit_logs_follow_drain_marker() {
    if std::env::var_os(LOGS_FOLLOW_DRAIN_MARKER_ENV).is_some_and(|v| !v.is_empty()) {
        eprintln!("{LOGS_FOLLOW_DRAIN_MARKER}");
    }
}

/// Release-build twin of [`emit_logs_follow_drain_marker`]: the marker and
/// its knob are debug-only, so a release binary has nothing to emit — the
/// call site stays unconditional and branch-free.
#[cfg(not(debug_assertions))]
fn emit_logs_follow_drain_marker() {}

/// (round 5 of #404, pure + unit-pinned) When a final-drain poll SETTLES
/// the drain: only a QUIET poll — both streams empty — and only AFTER the
/// drain has already seen content. Quiet-before-content keeps retrying
/// (the in-flight engine line has not landed yet — the entire reason the
/// drain exists), and a poll that FOUND content never settles it, first or
/// otherwise: the late engine-line write can land right AFTER an attributed
/// agent-out line already in the file, so content EXTENDS the drain
/// instead of ending it. Extracted so the settle rule is pinnable without
/// a timed harness — every earlier break shape here missed one half of the
/// contract (first-empty re-exposed the cross-process race; first-content
/// still missed an engine line landing just after agent output).
///
/// The rule's own residual (named in review round 6 of #404, so no reader
/// over-reads the guarantee): a line that lands only AFTER the settling
/// quiet poll — more than one poll interval after the last other content,
/// with quiet in between — is missed. Waiting for an explicit
/// `LogStream::Engine` line instead of settling would close that, but it
/// holds EVERY drain to the bound, including follows that can never see
/// an engine line (raw-fallback captures and unclean deaths write none),
/// so quiet-after-content is the chosen trade; [`FOLLOW_FINAL_DRAIN_BOUND`]
/// caps the whole wait either way.
fn final_drain_settles(seen_content: bool, poll_is_quiet: bool) -> bool {
    poll_is_quiet && seen_content
}

/// The once-per-session qualifier for the RAW `agent.log` fallback lines
/// (story 15-2, AI-18): between commands a detached instance's stdout lands
/// only in the raw, un-attributed capture, so `logs --follow` in a new
/// command streams those lines as an honest passthrough. The label rides
/// stderr (AD-12) and is printed ONCE per session — the first time a raw
/// line appears, never per poll.
const RAW_FALLBACK_QUALIFIER: &str = "lines that follow may be un-attributed raw \
     passthrough from agent.log: they were captured without a live engine tailer, so their \
     timestamps are when this command read them, not when the agent wrote them";

/// The bounded backlog window for `logs --follow`'s raw prime: at most this
/// many COMPLETE lines of the between-commands gap stream at follow start
/// (the lines a live tailer never attributed, written before the follow
/// command began). Tunable via [`LOGS_BACKLOG_LINES_ENV`] — deliberately an
/// env and not a flag, so the shipped CLI surface stays unchanged while
/// pathological cases (a huge gap, a tiny terminal) stay tunable.
const LOGS_BACKLOG_LINES_DEFAULT: u64 = 200;

/// The env var overriding [`LOGS_BACKLOG_LINES_DEFAULT`]. A value that is
/// absent falls back silently; a value that is present but not a positive
/// integer falls back to the default WITH a stderr note naming the bad
/// value — never a crash, never a silent 0.
const LOGS_BACKLOG_LINES_ENV: &str = "HEKMA_LOGS_BACKLOG_LINES";

/// Resolve the effective backlog window from the raw env value (pure — the
/// env read and the stderr note live in [`backlog_lines_from_env`], so this
/// is unit-testable): `None` (unset) → the default, silently; a positive
/// integer → itself; anything else (non-numeric, zero, negative, empty) →
/// the default PLUS the note to surface, quoting the offending value.
fn resolve_backlog_lines(raw: Option<&str>) -> (u64, Option<String>) {
    match raw {
        None => (LOGS_BACKLOG_LINES_DEFAULT, None),
        Some(raw) => match raw.trim().parse::<u64>() {
            Ok(n) if n > 0 => (n, None),
            _ => (
                LOGS_BACKLOG_LINES_DEFAULT,
                Some(format!(
                    "invalid {LOGS_BACKLOG_LINES_ENV} value {raw:?} (expected a positive \
                     integer); using the default of {LOGS_BACKLOG_LINES_DEFAULT}"
                )),
            ),
        },
    }
}

/// Read [`LOGS_BACKLOG_LINES_ENV`] and resolve the window, surfacing the
/// fallback note (stderr, AD-12) when the value is garbage. Follow-path
/// only: the one-shot `logs` never reads or notes this env.
fn backlog_lines_from_env() -> u64 {
    let (lines, note) =
        resolve_backlog_lines(std::env::var(LOGS_BACKLOG_LINES_ENV).ok().as_deref());
    if let Some(note) = note {
        ui::note(note);
    }
    lines
}

/// The once-per-session raw-fallback qualifier, extended with the bounded
/// window's skipped-beyond honesty: when the between-commands gap exceeded
/// the window, the qualifier NAMES how many earlier complete lines the
/// bound skipped (never a silent truncation). `skipped_beyond == 0` → the
/// base qualifier byte-identical to its pre-window shape.
fn raw_fallback_qualifier(skipped_beyond: u64) -> String {
    if skipped_beyond == 0 {
        RAW_FALLBACK_QUALIFIER.to_string()
    } else {
        format!(
            "{RAW_FALLBACK_QUALIFIER}; the bounded backlog window skipped {skipped_beyond} \
             earlier complete line(s) (tunable via {LOGS_BACKLOG_LINES_ENV})"
        )
    }
}

/// `hekma agent logs <name> [--follow]` — read retained logs, optionally
/// following live output (story 4-2, FR-25, spine AD-12).
///
/// One-shot: dumps every currently-retained [`LogLine`] to stdout (this IS
/// the command's result — AD-12's "stdout of hekma is command output"
/// convention) and returns. `--follow` (AC-B/AC-C): after that initial dump
/// (mirroring `docker logs -f`'s "show existing, then keep streaming"
/// convention), loops on [`LOGS_FOLLOW_POLL_INTERVAL`] calling
/// `read_agent_log_since`, printing new lines as they arrive, and
/// periodically checking `instance_status`. On a detected rotation (the
/// engine's returned cursor snaps BELOW the one just passed in), prints one
/// honest notice rather than silently claiming completeness. On a non-
/// `running` state, performs a bounded final drain (fix pass, M2 — see
/// [`FOLLOW_FINAL_DRAIN_BOUND`]; the drain keeps polling while content
/// keeps arriving and settles on the first quiet poll after it — its
/// guarantees and named residual are stated at [`final_drain_settles`])
/// and exits cleanly with a state-appropriate note — a `paused`
/// instance is not "gone", so it gets an honest "paused" note, not an
/// error. No special Ctrl-C handling is needed: this is a read-only command
/// holding no supervising handle, so a SIGINT exit is always safe.
///
/// `--json` (story 4-3, AD-14/DC-2) emits **newline-delimited JSON**: one
/// serialized engine [`LogLine`] per stdout line (compact, not pretty), in the
/// SAME append order as the human form (never timestamp-sorted — story 4-2
/// AC-G). NDJSON — not a single wrapping document — because `--follow` is an
/// unbounded stream a wrapper could never close; each [`LogLine`] already carries
/// its own `schema_version` ([`hekma_engine::LOG_SCHEMA_VERSION`]), so per-line
/// versioning is intrinsic. The shape is identical for one-shot and `--follow`.
/// Output discipline holds in BOTH modes (DC-3): stdout stays pure NDJSON while
/// the rotation notice and the follow-exit note ride on stderr (AD-12).
///
/// Story 15-2 — the RAW fallback: while following, lines a live engine tailer
/// never attributed (a detached instance's between-commands output) stream
/// from the raw `agent.log` as real [`LogLine`]s (`agent-out` stream, the
/// read-time timestamp), with the once-per-session un-attributed qualifier on
/// stderr ([`RAW_FALLBACK_QUALIFIER`]) — stdout stays pure NDJSON in both
/// modes.
///
/// The bounded BACKLOG prime (the between-commands gap): the raw cursor no
/// longer starts at the file's current end — it starts at the last
/// [`LOGS_BACKLOG_LINES_DEFAULT`] COMPLETE lines (tunable via
/// [`LOGS_BACKLOG_LINES_ENV`]), so gap lines the agent wrote while NO engine
/// session existed stream at follow start under the same qualifier. A gap
/// larger than the window streams only its LAST N lines, and the qualifier
/// names the skipped-beyond count (never a silent truncation); a fresh
/// attributed capture (a live tailer in this session) primes nothing, so
/// that path is byte-identical to the un-primed behavior; a garbage env
/// value falls back to the default with a stderr note naming it. The
/// one-shot `logs` and the attributed read path are untouched.
///
/// A downstream consumer that STOPS READING (`hekma agent logs --json | head -5`)
/// ends the command CLEANLY with exit `0` in every mode — one-shot, `--follow`,
/// human, or JSON (fix pass, M1: see [`emit_log_lines`]). It is not an error; the
/// consumer got what it asked for, and a `--follow` loop stops rather than
/// spinning against a dead pipe.
pub fn logs(name: &str, args: LogsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let LogsArgs {
        follow,
        json,
        tail,
        stream,
        raw,
    } = args;
    let engine = open_read_only_engine()?;
    let facade = engine.blocking();
    let decode_protocol = !raw
        && !json
        && facade
            .fleet_entry(name)
            .map(|entry| matches!(entry.kind.as_str(), "acp" | "claude"))
            .unwrap_or(false);
    let mut view = LogView::new(name, json, stream, decode_protocol);

    // Fix pass (M1, review of #80): `read_agent_log` returns the byte-cursor
    // it reached ALONGSIDE its one-shot dump — this primes the follow loop's
    // cursor directly from the SAME read, with no separate
    // `read_agent_log_since(name, 0)` priming call whose own lines used to
    // be silently discarded (a T1→T2 window between the two reads during
    // which any emitted output was lost before `--follow` ever started
    // polling).
    let (lines, mut cursor) = facade.read_agent_log(name).map_err(map_engine_error)?;
    // `--stream` keeps one stream; `--tail N` keeps the last N lines of the
    // dump (of that stream). The follow that comes after is never cut.
    let lines = view.last(lines, tail);
    // Fix pass (M1): a consumer that stopped reading (`| head -5`) ends the command
    // CLEANLY (exit 0), never a `println!` panic (exit 101) — see `emit_log_lines`.
    if emit_log_lines(&lines, &mut view, &facade)? == EmitOutcome::PipeClosed || !follow {
        return Ok(());
    }
    // The bounded BACKLOG prime (the between-commands gap): instead of
    // priming the raw cursor at the file's current end, resolve the window
    // (env-tunable, garbage → default + note) and start the raw cursor at
    // the last N COMPLETE lines — gap lines written while no engine session
    // existed then stream on the loop's first poll, under the SAME un-
    // attributed qualifier (extended with the skipped-beyond count when the
    // gap exceeded the window). A live tailer in THIS session makes the
    // prime a no-op at the current end, so a fresh attributed capture stays
    // byte-identical to the un-primed behavior.
    //
    // Story 21-4: this command is READ-ONLY; the live tailer belongs to the
    // local Service Host that supervises the instance. When the host holds a
    // live capture for THIS instance (one it spawned) it attributes the raw
    // output itself, so the raw fallback is off (it would stream every line
    // twice). With no host, or for an instance the host only ADOPTED (no
    // tailer), the fallback streams as it always did.
    let raw_fallback = !host_holds_live_capture(name);
    let (mut raw_cursor, skipped_beyond) = if raw_fallback {
        let backlog_lines = backlog_lines_from_env();
        facade
            .prime_raw_backlog(name, backlog_lines)
            .map_err(map_engine_error)?
    } else {
        (0, 0)
    };
    let raw_qualifier = raw_fallback_qualifier(skipped_beyond);
    // The un-attributed qualifier is surfaced ONCE PER SESSION (never per
    // poll) — the first time a raw fallback line actually appears.
    let mut raw_qualifier_shown = false;

    loop {
        std::thread::sleep(LOGS_FOLLOW_POLL_INTERVAL);
        let (new_lines, next_cursor) = facade
            .read_agent_log_since(name, cursor)
            .map_err(map_engine_error)?;
        note_if_rotated(next_cursor, cursor, name);
        if emit_log_lines(&new_lines, &mut view, &facade)? == EmitOutcome::PipeClosed {
            return Ok(());
        }
        cursor = next_cursor;
        // The raw fallback poll — attributed lines first (above), then any
        // raw lines that arrived in the same window (the backlog prime's
        // window content included, on this first pass). The engine's
        // live-capture guard makes this a no-op while a real tailer is
        // attributing the same bytes.
        let (raw_lines, next_raw_cursor) = if raw_fallback {
            facade
                .read_raw_output_since(name, Some(raw_cursor))
                .map_err(map_engine_error)?
        } else {
            (Vec::new(), raw_cursor)
        };
        note_if_raw_shrunk(next_raw_cursor, raw_cursor, name);
        if !raw_lines.is_empty() && !raw_qualifier_shown {
            raw_qualifier_shown = true;
            ui::note(&raw_qualifier);
        }
        if emit_log_lines(&raw_lines, &mut view, &facade)? == EmitOutcome::PipeClosed {
            return Ok(());
        }
        raw_cursor = next_raw_cursor;

        let status = facade.instance_status(name).map_err(map_engine_error)?;
        if !matches!(
            status.instance.state,
            LifecycleState::Running | LifecycleState::Stopping
        ) {
            // Test-only drain-entry marker (LOGS_FOLLOW_DRAIN_MARKER_ENV):
            // the observable proof the steady-state loop has ended — the
            // status check above already ran, so no steady-state read can
            // follow — for tests that stage late content only after
            // seeing it. Inert (and silent) in ordinary runs, and compiled
            // out of release builds entirely (see the const's docs).
            emit_logs_follow_drain_marker();
            // AC-C: a BOUNDED final drain (fix pass, M2) so nothing emitted
            // right up to the transition is lost — retries briefly rather
            // than a single unretried read (see FOLLOW_FINAL_DRAIN_BOUND's
            // docs for why). Settle discipline (round 5 of #404): a poll
            // that FINDS content does NOT end the drain — the late
            // engine-line write it exists to catch can land right AFTER an
            // attributed agent-out line already in the file, so content
            // EXTENDS the drain; only a poll that comes back empty from
            // BOTH streams, AFTER content has been seen, settles it (see
            // [`final_drain_settles`]). Quiet polls before any content keep
            // retrying — that window is the retry's whole purpose.
            let final_deadline = Instant::now() + FOLLOW_FINAL_DRAIN_BOUND;
            let mut drain_saw_content = false;
            loop {
                let (more, next_cursor) = facade
                    .read_agent_log_since(name, cursor)
                    .map_err(map_engine_error)?;
                note_if_rotated(next_cursor, cursor, name);
                if emit_log_lines(&more, &mut view, &facade)? == EmitOutcome::PipeClosed {
                    return Ok(());
                }
                cursor = next_cursor;
                let (raw_more, next_raw_cursor) = if raw_fallback {
                    facade
                        .read_raw_output_since(name, Some(raw_cursor))
                        .map_err(map_engine_error)?
                } else {
                    (Vec::new(), raw_cursor)
                };
                note_if_raw_shrunk(next_raw_cursor, raw_cursor, name);
                if !raw_more.is_empty() && !raw_qualifier_shown {
                    raw_qualifier_shown = true;
                    ui::note(&raw_qualifier);
                }
                if emit_log_lines(&raw_more, &mut view, &facade)? == EmitOutcome::PipeClosed {
                    return Ok(());
                }
                raw_cursor = next_raw_cursor;
                // Settle when a QUIET poll follows content (both streams
                // empty — the writer was idle for a full poll interval)
                // or when the bound elapsed. A poll WITH content never
                // settles the drain, first or later: stopping at the
                // first non-empty poll (round 5 of #404) is exactly how
                // an engine line landing right after an agent-out line
                // got missed, and stopping at the first empty read (the
                // older inverted form) re-exposed the cross-process race
                // the retry closes. Honest limit (round 6): settling on
                // the first quiet poll after content can still miss a
                // line that lands only AFTER that quiet poll — the
                // residual documented on [`final_drain_settles`].
                drain_saw_content = drain_saw_content || !(more.is_empty() && raw_more.is_empty());
                if final_drain_settles(drain_saw_content, more.is_empty() && raw_more.is_empty())
                    || Instant::now() >= final_deadline
                {
                    break;
                }
                std::thread::sleep(FOLLOW_FINAL_DRAIN_POLL_INTERVAL);
            }
            let last = facade
                .transition_events(name)
                .ok()
                .and_then(|events| events.into_iter().last());
            match breach_of(last.as_ref(), status.instance.state) {
                Some(breach) => {
                    for line in breach_exit_lines(ui::Look::stderr(), name, &breach) {
                        eprintln!("{line}");
                    }
                }
                None => ui::note(follow_exit_note(name, status.instance.state)),
            }
            return Ok(());
        }
    }
}

/// `hekma agent logs` flags (and `agent start --follow`'s).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogsArgs {
    /// `--follow`: keep printing new lines until the agent stops or pauses.
    pub follow: bool,
    /// `--json`: one NDJSON record per line.
    pub json: bool,
    /// `--tail N`: only the last N lines of the dump.
    pub tail: Option<usize>,
    /// `--stream`: one stream only.
    pub stream: Option<LogStreamArg>,
    /// `--raw`: print raw protocol lines without ACP/Claude human decoding.
    pub raw: bool,
}

impl LogsArgs {
    /// `--follow` and nothing else (`agent start --follow`).
    pub(crate) fn follow() -> Self {
        Self {
            follow: true,
            ..Self::default()
        }
    }
}

/// A `--stream` value: the agent's stdout, its stderr, or the engine's
/// lines about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum LogStreamArg {
    /// The agent's stdout (`agent-out`).
    Out,
    /// The agent's stderr (`agent-err`).
    Err,
    /// The engine's lines about the agent (`engine`).
    Engine,
}

impl LogStreamArg {
    fn matches(self, stream: hekma_engine::LogStream) -> bool {
        use hekma_engine::LogStream;
        matches!(
            (self, stream),
            (Self::Out, LogStream::AgentOut)
                | (Self::Err, LogStream::AgentErr)
                | (Self::Engine, LogStream::Engine)
        )
    }
}

/// How one `logs` session prints: JSON or human, which stream, and which
/// engine lines are breaches.
struct LogView {
    name: String,
    json: bool,
    stream: Option<LogStreamArg>,
    decode_protocol: bool,
    /// The `(at, text)` of every engine line a budget breach wrote, read
    /// from the instance's recorded transitions (`None` until an engine line
    /// first needs it).
    breaches: Option<std::collections::HashSet<(String, String)>>,
    /// Whether the recorded transitions were read again in the batch being
    /// printed (at most once a batch, so a dump of many engine lines reads
    /// them once, not once a line).
    reread: bool,
}

impl LogView {
    fn new(name: &str, json: bool, stream: Option<LogStreamArg>, decode_protocol: bool) -> Self {
        Self {
            name: name.to_string(),
            json,
            stream,
            decode_protocol,
            breaches: None,
            reread: false,
        }
    }

    fn keeps(&self, line: &LogLine) -> bool {
        if !self.stream.is_none_or(|stream| stream.matches(line.stream)) {
            return false;
        }
        if self.decode_protocol
            && line.stream == hekma_engine::LogStream::AgentOut
            && matches!(
                super::chat::decode_agent_line(&line.text),
                super::chat::DecodedLog::Silent
            )
        {
            return false;
        }
        true
    }

    /// The lines this view keeps, the last `tail` of them when given.
    fn last(&self, lines: Vec<LogLine>, tail: Option<usize>) -> Vec<LogLine> {
        let kept: Vec<LogLine> = lines.into_iter().filter(|line| self.keeps(line)).collect();
        match tail {
            Some(tail) if tail < kept.len() => kept[kept.len() - tail..].to_vec(),
            _ => kept,
        }
    }

    /// Whether `line` is the engine line a budget breach wrote: the same
    /// timestamp and text as a recorded `BudgetExceeded` transition's line
    /// (`TransitionEvent::engine_line_text`), never a reading of the words.
    /// The recorded transitions (`read`) are read on the first engine line,
    /// and again, once a batch, when an engine line is not among the
    /// breaches known so far (a breach that happened since).
    fn is_breach(
        &mut self,
        line: &LogLine,
        read: impl FnOnce() -> Vec<hekma_engine::TransitionEvent>,
    ) -> bool {
        if line.stream != hekma_engine::LogStream::Engine {
            return false;
        }
        let key = (line.at.clone(), line.text.clone());
        if let Some(known) = &self.breaches {
            if known.contains(&key) {
                return true;
            }
            if self.reread {
                return false;
            }
        }
        self.reread = true;
        let found = breach_lines(&read());
        let breach = found.contains(&key);
        self.breaches = Some(found);
        breach
    }

    /// A new batch of lines: the transitions may be read again.
    fn next_batch(&mut self) {
        self.reread = false;
    }
}

/// The `(at, text)` of the engine line each budget breach in `events` wrote.
fn breach_lines(
    events: &[hekma_engine::TransitionEvent],
) -> std::collections::HashSet<(String, String)> {
    events
        .iter()
        .filter(|event| {
            matches!(
                event.cause,
                hekma_engine::TransitionCause::BudgetExceeded { .. }
            )
        })
        .map(|event| (event.at.clone(), event.engine_line_text()))
        .collect()
}

/// The stream's column tag: `out`, `err` or `engine`.
fn stream_tag(stream: hekma_engine::LogStream) -> &'static str {
    match stream {
        hekma_engine::LogStream::AgentOut => "out",
        hekma_engine::LogStream::AgentErr => "err",
        hekma_engine::LogStream::Engine => "engine",
    }
}

/// Render one [`LogLine`] for a person: `<at>  <stream>  <text>`, the
/// timestamp dim, the stream its own column (`out` plain, `err` amber,
/// `engine` cyan), and a breach line marked `▴` in bold red. The text is
/// the captured line, verbatim (AC-G: the caller never re-sorts). Pure — the
/// caller writes it.
fn human_log_line(look: ui::Look, line: &LogLine, breach: bool) -> String {
    use ui::palette::Role;
    let role = match line.stream {
        hekma_engine::LogStream::AgentOut => Role::Text,
        hekma_engine::LogStream::AgentErr => Role::Warn,
        hekma_engine::LogStream::Engine => Role::Handle,
    };
    let tag = format!("{:<6}", stream_tag(line.stream));
    let text = if breach {
        look.paint_bold(
            Role::Bad,
            format!(
                "{} {}",
                look.glyphs.mark(ui::marks::Mark::Anomaly),
                line.text
            ),
        )
    } else {
        line.text.clone()
    };
    format!(
        "{}  {}  {text}",
        look.paint(Role::Quiet, &line.at),
        look.paint(role, tag)
    )
}

/// A breach that parked or ended the agent, read from its last recorded
/// transition: the budget's scope and dimension (`cumulative dollars`).
struct BreachExit {
    state: LifecycleState,
    what: String,
}

/// The breach behind `state`, when the last recorded transition is the
/// budget breach that put the agent there.
fn breach_of(
    last: Option<&hekma_engine::TransitionEvent>,
    state: LifecycleState,
) -> Option<BreachExit> {
    let last = last?;
    match &last.cause {
        hekma_engine::TransitionCause::BudgetExceeded {
            scope, dimension, ..
        } if last.new_state == state => Some(BreachExit {
            state,
            what: format!("{scope} {dimension}"),
        }),
        _ => None,
    }
}

/// What `--follow` says when a budget breach paused or stopped the agent:
/// a `!` line naming the breach, then the command that undoes it.
fn breach_exit_lines(look: ui::Look, name: &str, breach: &BreachExit) -> Vec<String> {
    use ui::palette::Role;
    let (said, then, undo) = if breach.state == LifecycleState::Paused {
        (
            "paused",
            "No further output until it is resumed.",
            format!("hekma agent resume {name}"),
        )
    } else {
        (
            breach.state.as_str(),
            "No further output will arrive.",
            format!("hekma agent start {name}"),
        )
    };
    let label = if breach.state == LifecycleState::Paused {
        "resume"
    } else {
        "start"
    };
    vec![
        format!(
            "{} {name} is {said}: breach of {}. {then}",
            look.paint_bold(Role::Warn, "!"),
            breach.what
        ),
        format!(
            "  {}  {}",
            look.paint(Role::Quiet, format!("{label:<6}")),
            look.paint(Role::Handle, undo)
        ),
    ]
}

/// Whether the stdout consumer is still reading, as observed by [`emit_log_lines`]
/// (fix pass, M1).
///
/// A closed downstream pipe (`hekma agent logs --json | head -5`) is NOT an error: the
/// consumer got what it asked for. It IS, however, a reason to stop — a `--follow`
/// loop that kept polling and writing into a dead pipe would spin forever with
/// nowhere to put its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmitOutcome {
    /// Everything was written; keep going.
    Continue,
    /// The downstream consumer closed the pipe — stop cleanly (exit `0`).
    PipeClosed,
}

/// Emit a batch of [`LogLine`]s to stdout in the append order given (AC-G — never
/// re-sorted), choosing the surface by `json` (story 4-3): `true` → one compact
/// NDJSON object per line via [`log_line_json`]; `false` → the human
/// `<at>  <stream>  <text>` columns via [`human_log_line`]. Shared by the one-shot
/// dump and every `--follow` poll/drain so both modes stay byte-consistent. An
/// empty batch emits nothing (an empty log is zero stdout lines, not `[]`).
///
/// **Broken-pipe discipline (fix pass, M1).** Writes go through a held
/// [`std::io::StdoutLock`] rather than `println!`, because `println!` PANICS on a
/// write error and Rust ignores `SIGPIPE` — so `hekma agent logs --json | head -5`
/// used to abort with exit `101`, a code outside the frozen table `docs/commands.md`
/// documents. An [`std::io::ErrorKind::BrokenPipe`] is therefore reported as
/// [`EmitOutcome::PipeClosed`], which the caller turns into a clean `Ok(())` (exit
/// `0`); any OTHER write failure is still a real [`AgentIo`] diagnostic. This is
/// scoped to the log-streaming path deliberately — no process-wide `SIGPIPE`
/// disposition change, which would alter behavior for every other command.
fn emit_log_lines(
    lines: &[LogLine],
    view: &mut LogView,
    facade: &hekma_engine::Blocking<'_>,
) -> Result<EmitOutcome, Box<dyn std::error::Error>> {
    use std::io::Write;

    let look = ui::Look::stdout();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    view.next_batch();
    let name = view.name.clone();
    for line in lines {
        if !view.keeps(line) {
            continue;
        }
        let rendered = if view.json {
            log_line_json(line)?
        } else {
            let breach =
                view.is_breach(line, || facade.transition_events(&name).unwrap_or_default());
            if view.decode_protocol && line.stream == hekma_engine::LogStream::AgentOut {
                match super::chat::decode_agent_line(&line.text) {
                    super::chat::DecodedLog::Text(decoded) => {
                        let mut display = line.clone();
                        display.text = decoded;
                        human_log_line(look, &display, breach)
                    }
                    super::chat::DecodedLog::Silent => continue,
                    super::chat::DecodedLog::Passthrough => human_log_line(look, line, breach),
                }
            } else {
                human_log_line(look, line, breach)
            }
        };
        if let Err(err) = writeln!(out, "{rendered}") {
            return classify_stdout_write(err);
        }
    }
    // `Stdout` is line-buffered, so each `writeln!` above already surfaced its own
    // failure; flush anyway so a batch is never left half-visible to the consumer.
    match out.flush() {
        Ok(()) => Ok(EmitOutcome::Continue),
        Err(err) => classify_stdout_write(err),
    }
}

/// Map a stdout write failure to either a clean [`EmitOutcome::PipeClosed`] (the
/// consumer went away — `| head`, a closed terminal) or a real [`AgentIo`]
/// diagnostic (a genuine I/O failure, e.g. a full disk when stdout is a file).
fn classify_stdout_write(err: std::io::Error) -> Result<EmitOutcome, Box<dyn std::error::Error>> {
    if err.kind() == std::io::ErrorKind::BrokenPipe {
        Ok(EmitOutcome::PipeClosed)
    } else {
        Err(AgentIo {
            message: format!("Failed to write the log output to stdout: {err}"),
            ..Default::default()
        }
        .into())
    }
}

/// Serialize one [`LogLine`] to a SINGLE compact JSON line (NDJSON — story 4-3):
/// `serde_json::to_string` (never `to_string_pretty`, which would break the
/// one-object-per-line invariant). Reuses the engine's already-versioned
/// [`LogLine`] (its `schema_version` is [`hekma_engine::LOG_SCHEMA_VERSION`]) — no
/// new schema constant. Pure and unit-testable; a serialize failure (unreachable
/// for this plain serde struct) becomes an [`AgentIo`] diagnostic, never a panic.
fn log_line_json(line: &LogLine) -> Result<String, Box<dyn std::error::Error>> {
    serde_json::to_string(line).map_err(|e| serialize_error("log line", e))
}

/// If `next_cursor` snapped BELOW `prior_cursor`, a rotation happened since
/// the last poll (story 4-2, AC-D/AC-H) — print the one honest notice rather
/// than silently claim completeness. This is how the CLI detects the
/// signal `Supervisor::read_agent_log_since` returns via the plain
/// `(Vec<LogLine>, u64)` shape (no separate boolean field).
fn note_if_rotated(next_cursor: u64, prior_cursor: u64, name: &str) {
    if next_cursor < prior_cursor {
        ui::note(format!(
            "output rotated; a small window may be missing from the live tail — `hekma agent logs {name}` \
             (without --follow) re-reads everything currently retained"
        ));
    }
}

/// The RAW-fallback twin of [`note_if_rotated`] (story 15-2, review round 1):
/// a raw cursor snapping below its prior value means the RAW `agent.log`
/// SHRANK — and since that file is NEVER rotated, this is a truncation (or a
/// recreate), not a rotation. It therefore gets its OWN honest notice: the
/// attributed-rotation remediation above would lie here ("one-shot `logs`
/// re-reads everything currently retained") — the one-shot command reads the
/// ATTRIBUTED capture only, never the raw file, so whatever the truncation
/// ate from the raw capture is gone from every surface. Name exactly that.
fn note_if_raw_shrunk(next_cursor: u64, prior_cursor: u64, name: &str) {
    if next_cursor < prior_cursor {
        ui::note(format!(
            "the raw agent.log for '{name}' shrank (truncated or recreated); raw lines \
             between the truncation and this poll may be missing from the live tail — \
             the raw capture is never rotated, and the one-shot `hekma agent logs {name}` \
             does not re-read it"
        ));
    }
}

/// The honest `--follow` exit note for a non-`running` state (AC-C) — a
/// `paused` instance is not "gone" (so it gets its own wording, never an
/// error), while every other non-running state gets a generic "no further
/// output will arrive" note.
fn follow_exit_note(name: &str, state: LifecycleState) -> String {
    if state == LifecycleState::Paused {
        format!("Agent Instance '{name}' is paused; no further output until it is resumed.")
    } else {
        format!("Agent Instance '{name}' is {state}; no further output will arrive.")
    }
}

/// After a successful best-effort-eligible pause/resume, re-read the effective
/// Capability Declaration and, if pause is [`SupportLevel::BestEffort`] on the
/// current OS, print a one-line qualifier NOTE to STDERR (AD-12: notices →
/// stderr, never stdout). This is the RECOMMENDED best-effort detection (a cheap
/// extra read via the same `effective_capabilities` mechanism `hekma agent show`
/// uses — no `Engine::pause` signature change). A read-back failure is swallowed:
/// it must never turn a successful pause into a CLI error (the state already
/// changed and the machine-readable qualifier is already in the event log).
pub(crate) fn note_if_best_effort(name: &str, op: &str) {
    let Ok(engine) = open_read_only_engine() else {
        return;
    };
    let Ok(caps) = engine.blocking().effective_capabilities(name) else {
        return;
    };
    let pause_level = caps
        .entries
        .iter()
        .find(|(c, _)| *c == Capability::Pause)
        .map(|(_, level)| *level);
    if pause_level == Some(SupportLevel::BestEffort) {
        ui::note(format!(
            "{op} for '{name}' is best-effort on {os} (adapter-cooperative); \
             the process may keep running.",
            os = caps.os,
        ));
    }
}

/// `hekma agent config set <name> <key> <value>` — write one key to the Agent
/// Instance config layer (story 2-1, AC-B/AC10, AD-12).
///
/// Validated at WRITE time by the engine: a known unified key or an `agent.*`
/// pass-through key is accepted and persisted (ATOMICALLY since story 11-2 —
/// temp file + rename, so a crash mid-write cannot truncate the config) to the
/// instance `config.toml` through path authority; an unknown key OUTSIDE
/// `agent.*` is REJECTED before anything is written (the on-disk config is
/// byte-unchanged) and a miette diagnostic naming the offending key + the
/// nearest valid key goes to STDERR with a non-zero exit. On success `ui::success`
/// confirms to stdout — and any WARN-ONLY steering warnings the engine attached
/// (story 11-2, AI-33: today, a `secret:NAME` value on a FLAG-targeted key) are
/// printed to STDERR first (AD-12: results → stdout, warnings → stderr); the
/// command still exits 0 (warn-only, never a rejection). The value is stored
/// verbatim — a `secret:NAME` REFERENCE is what is persisted here (story 2-4
/// resolves + masks it at start/read, FR-14; this write neither resolves nor
/// echoes a secret).
pub fn config_set(name: &str, key: &str, value: &str) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    let routed = route(
        "PUT",
        &format!("/v0/instances/{}/config", segment(name)),
        Some(json!({ "key": key, "value": value })),
    )
    .map_err(RoutedError::into_diagnostic)?;
    // Story 11-2 (AI-33): the WARN-ONLY secret→flag steering rides the
    // engine's return value — on the wire, the acknowledgment's `warnings`.
    // stderr; exit 0.
    let warnings = routed
        .value
        .as_ref()
        .and_then(|document| document["warnings"].as_array().cloned())
        .unwrap_or_default();
    for warning in warnings {
        if let Some(text) = warning.as_str() {
            ui::warning(text);
        }
    }
    ui::success(format!(
        "Set {} = {} on Agent Instance {} (instance layer)",
        key,
        value,
        ui::skill_name(name)
    ));
    Ok(())
}

/// Whether an effective configuration holds its provider key under key
/// custody (story 22-2): `provider.api_key` names a `secret:` reference and
/// `provider.custody` is not `off`.
fn custodies_a_key(effective: &hekma_engine::EffectiveConfig) -> bool {
    let held = effective
        .value("provider.api_key")
        .and_then(|value| value.as_str())
        .is_some_and(|value| value.starts_with("secret:"));
    let opted_out = effective
        .value("provider.custody")
        .and_then(|value| value.as_str())
        == Some("off");
    held && !opted_out
}

/// `hekma agent config get <name> [<key>] [--json]` — read the EFFECTIVE (resolved)
/// config WITH per-value provenance (story 2-1 read + story 2-3 provenance,
/// AC10/AC-A/AC3/AC4, AD-12/AD-9).
///
/// With `<key>`, prints that key's effective VALUE to stdout (a not-set key is a
/// diagnostic on stderr + non-zero exit); `--json` emits that one leaf as
/// `{ key, value, source, unvalidated }`. Without a key, prints the whole
/// effective config as a Key/Value/Validated/**Source** table to stdout, or (with
/// `--json`) a single versioned document to stdout and nothing else there. Each
/// value NAMES its source layer (`engine-default` / `kind-default` / `instance` /
/// `invocation-override`), read from the [`hekma_engine::SourceLayer`] tag the
/// engine records per leaf (AD-2: `hekma` never re-derives it). Deep-resolved via the
/// engine (engine defaults < kind defaults < instance < invocation overrides); a
/// key set at the instance layer overrides the same key at a lower layer, every
/// time (FR-11). No invocation overrides are supplied here (a plain read).
///
/// Output discipline (AD-12): result → stdout; `--json` is pure JSON on stdout,
/// with any note on stderr. The 2-1/2-2 "provenance arrives in Epic 2.3" stderr
/// note is RETIRED here (Decision 3) — the "Source" column now IS the provenance,
/// so a residual deferral note would be false.
///
/// SECRETS (story 2-4, AC-C/AC11): `secret:NAME` values are MASKED by default (the
/// engine's [`hekma_engine::ResolvedValue::display`] masks them — `hekma` renders
/// whatever the engine hands it, AD-2). `--reveal` (`reveal == true`) is the SOLE
/// un-mask: it asks the engine to re-resolve the secret leaves LIVE and overlays
/// their cleartext into BOTH the human table and `--json` (Assumption 11 —
/// symmetric). A
/// reveal resolution failure is a stderr diagnostic (mapped from
/// [`ConfigError::SecretReveal`]), never a crash; `--reveal` NEVER touches the
/// snapshot/logs/events.
pub fn config_get(
    name: &str,
    key: Option<&str>,
    json: bool,
    reveal: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let blocking = engine.blocking();
    let effective = blocking
        .effective_config(name, ConfigLayer::empty())
        .map_err(map_config_error)?;

    // With --reveal, ask the ENGINE for the resolved cleartext of the secret leaves
    // (hekma never resolves secrets itself, AD-2). A live-resolution failure surfaces
    // as a stderr diagnostic (never a crash). Without --reveal, an empty overlay
    // leaves every secret masked via the engine's display().
    let revealed = if reveal {
        let revealed = blocking
            .reveal_secrets(name, ConfigLayer::empty())
            .map_err(map_config_error)?;
        // Story 22-2 (P10): a custodied provider key is revealed only after
        // the Service Host has committed a `secret_revealed` event naming
        // it — when that cannot be recorded, nothing is printed.
        if custodies_a_key(&effective) {
            let routed = route(
                "POST",
                &format!("/v0/instances/{}/config/revealed", segment(name)),
                None,
            )
            .map_err(RoutedError::into_diagnostic)?;
            // The NAMES of the held references the Service Host recorded
            // (never a value; the binding is not called `secrets` so a
            // name-based scan does not mistake it for one).
            let held_names = routed
                .value
                .as_ref()
                .and_then(|body| body.get("secrets"))
                .and_then(Value::as_array)
                .map(|names| {
                    names
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            if !held_names.is_empty() {
                ui::note(format!(
                    "revealing the custodied provider key {held_names}: a secret_revealed event \
                     was recorded"
                ));
            }
        }
        revealed
    } else {
        std::collections::BTreeMap::new()
    };

    match key {
        Some(key) => {
            // A syntactically fine key that has no effective value (unset at every
            // layer) is the honest not-found diagnostic (stderr, non-zero exit) —
            // in BOTH human and --json mode (stdout stays clean of a partial doc).
            if effective.get(key).is_none() {
                // AI-25 (story 11-4): a valueless key that IS a prefix of effective
                // leaves (`budget` when `budget.tokens.*` exist) is not simply
                // unknown — it names a config TABLE. The rejection stays honest
                // (same stderr + non-zero exit), but it now NAMES the child leaves
                // (first [`TABLE_PREFIX_MAX_CHILDREN`], then an ellipsis) so the
                // operator is steered to the right leaf in one step. Surfaced, not
                // silent: the shape mismatch is a diagnostic, not a bare "no value".
                if let Some(message) = table_prefix_diagnostic(name, key, &effective) {
                    return Err(AgentUnknownConfigKey {
                        message,
                        ..Default::default()
                    }
                    .into());
                }
                return Err(AgentUnknownConfigKey {
                    message: format!(
                        "Agent Instance '{name}' has no effective value for config key '{key}'. \
                         List the effective config with: hekma agent config get {name}"
                    ),
                    ..Default::default()
                }
                .into());
            }
            if json {
                // Emit just that one leaf as the same per-leaf object shape.
                let document = config_json(&effective, Some(key), &revealed)?;
                println!("{document}");
            } else {
                // Command result to stdout: the effective value (revealed cleartext
                // for a secret leaf under --reveal, else the masked display).
                println!("{}", leaf_display(&effective, key, &revealed));
            }
            Ok(())
        }
        None => {
            if json {
                // AC4/AD-12: the whole result is ONE JSON document to stdout.
                let document = config_json(&effective, None, &revealed)?;
                println!("{document}");
            } else {
                render_effective_config(name, &effective, &revealed);
            }
            Ok(())
        }
    }
}

/// How many effective child leaves the AI-25 table-prefix diagnostic names before
/// it elides the rest (the known key families have at most a handful of leaves; a
/// long `agent.*` subtree must not flood stderr).
const TABLE_PREFIX_MAX_CHILDREN: usize = 8;

/// The AI-25 refinement of the not-found diagnostic: when `<key>` has no value of
/// its own but IS a dotted prefix of effective leaves (`budget` →
/// `budget.tokens.per_run`, …), build a message that says so and NAMES the child
/// leaves (sorted — the engine's effective map iterates deterministically; capped
/// at [`TABLE_PREFIX_MAX_CHILDREN`] with an ellipsis). `None` when the key is not
/// a prefix either — the caller then emits the plain unknown-key diagnostic. Pure
/// (no engine, no I/O) so it is unit-testable in-process.
fn table_prefix_diagnostic(name: &str, key: &str, effective: &EffectiveConfig) -> Option<String> {
    let prefix = format!("{key}.");
    let children: Vec<&str> = effective
        .iter()
        .map(|(child, _)| child.as_str())
        .filter(|child| child.starts_with(&prefix))
        .collect();
    if children.is_empty() {
        return None;
    }
    let named: Vec<&str> = children
        .iter()
        .copied()
        .take(TABLE_PREFIX_MAX_CHILDREN)
        .collect();
    let elided = children.len() - named.len();
    let suffix = if elided > 0 {
        format!(", … (+{elided} more)")
    } else {
        String::new()
    };
    Some(format!(
        "Agent Instance '{name}' has no effective value for config key '{key}' — it is a \
         config table prefix. Its effective child leaves are: {}{suffix}. Get one of them, \
         e.g.: hekma agent config get {name} {}",
        named.join(", "),
        named[0]
    ))
}

/// The display string for one leaf, honoring a `--reveal` overlay (story 2-4). If
/// `revealed` holds this key (a secret leaf under `--reveal`), its CLEARTEXT is
/// shown; otherwise the engine's masked/plain `value_display` is used. The overlay
/// only ever contains secret leaves the engine resolved, so a non-secret key is
/// always the plain display.
fn leaf_display(
    effective: &EffectiveConfig,
    key: &str,
    revealed: &std::collections::BTreeMap<String, String>,
) -> String {
    match revealed.get(key) {
        Some(cleartext) => cleartext.clone(),
        None => effective.value_display(key).unwrap_or_default(),
    }
}

/// The `hekma agent config get --json` document (story 2-3, AC4 / AD-12).
///
/// A versioned wrapper — its own `schema_version` (this surface had NO prior
/// `--json`; recorded Decision 4) — carrying each resolved leaf as
/// `{ key, value, source, unvalidated }`: `value` is the rendered display string
/// (the ONE display path shared with the human table + the persisted snapshot, so
/// story 2-4 masks a `secret:` value at this single choke point — AC8), OVERLAID
/// with the engine-resolved cleartext for a secret leaf when `--reveal` is passed
/// (AC-C — the sole un-mask of machine-readable output); `source` is the kebab-case
/// [`hekma_engine::SourceLayer`] wire label; `unvalidated` is the story-2-2
/// pass-through marker (derived via the engine accessor, AD-2). When `only` is
/// `Some(key)` the document carries just that one leaf (the single-key
/// `config get <name> <key> --json` form).
///
/// Presentation-only: the engine owns the domain types; this wraps the rendered
/// leaves for the `config get` surface.
const CONFIG_GET_SCHEMA_VERSION: u32 = 1;

/// One leaf in the `config get --json` document (story 2-3).
#[derive(Serialize)]
struct ConfigLeaf {
    /// The dotted leaf key.
    key: String,
    /// The rendered winning value (via the single display path — AC8).
    value: String,
    /// The winning source layer's kebab-case label (AC4).
    source: String,
    /// Whether the leaf skipped known-key validation (`agent.*` — story 2-2).
    unvalidated: bool,
}

/// The versioned `config get --json` document (story 2-3, AC4).
#[derive(Serialize)]
struct ConfigDocument {
    /// The config-get document schema version ([`CONFIG_GET_SCHEMA_VERSION`]).
    schema_version: u32,
    /// The resolved leaves (all, or just the single requested key).
    entries: Vec<ConfigLeaf>,
}

/// Serialize the effective config into the pretty `config get --json` document
/// (a versioned [`ConfigDocument`]). Pure (no engine, no I/O) so it is
/// unit-testable in-process; the CLI just prints the returned string to stdout.
/// `only` selects a single leaf (the single-key form) or `None` for the whole
/// config. Every value renders via the engine's ONE display path — the resolved
/// leaf's [`hekma_engine::ResolvedValue::display`] — and every source via the
/// winning layer tag's `as_str` ([`hekma_engine::SourceLayer::as_str`]) — `hekma`
/// never re-derives either (AD-2). A serialize failure (not reachable for these
/// plain serde structs) becomes an [`AgentIo`] diagnostic, never a panic.
fn config_json(
    effective: &EffectiveConfig,
    only: Option<&str>,
    revealed: &std::collections::BTreeMap<String, String>,
) -> Result<String, Box<dyn std::error::Error>> {
    let entries: Vec<ConfigLeaf> = effective
        .iter()
        .filter(|(key, _)| only.is_none_or(|k| k == key.as_str()))
        .map(|(key, resolved)| ConfigLeaf {
            key: key.clone(),
            // The engine renders the value (the ONE display path — AC8), which
            // MASKS a secret by default, so `hekma` needs no `toml` dep and cannot leak
            // (AD-2/AD-10). `--reveal` overlays the engine-resolved cleartext for a
            // secret leaf (AC-C) — the SOLE way machine-readable output carries an
            // unmasked secret; a non-secret leaf is never in the overlay.
            value: match revealed.get(key.as_str()) {
                Some(cleartext) => cleartext.clone(),
                None => resolved.display(),
            },
            // The source layer is READ from the engine tag, never re-derived.
            source: resolved.source.as_str().to_string(),
            unvalidated: effective.is_unvalidated(key),
        })
        .collect();
    let document = ConfigDocument {
        schema_version: CONFIG_GET_SCHEMA_VERSION,
        entries,
    };
    serde_json::to_string_pretty(&document).map_err(|e| serialize_error("effective config", e))
}

/// The per-row marker (story 2-2, AC-B/AC7) shown in the `config get` table's
/// "Validated" column for a leaf that skipped known-key validation — i.e. a leaf
/// under the `agent.*` pass-through namespace. A validated (known) key shows the
/// affirmative marker. The marker is DERIVED from the pass-through prefix via the
/// engine's [`EffectiveConfig::is_unvalidated`] accessor (so `hekma` owns no config
/// internals — AD-2), NOT from a new persisted field; the full per-value source
/// layer stays Epic 2.3.
const UNVALIDATED_MARKER: &str = "unvalidated";
/// The affirmative counterpart shown for a validated (known) key.
const VALIDATED_MARKER: &str = "validated";

/// Render the whole effective config as a table (result → stdout, AD-12). VALUES,
/// the story-2-2 "Validated" marker column, and the story-2-3 **"Source"** column
/// naming each value's winning layer (FR-13). A leaf under `agent.*` is marked
/// **unvalidated** (it bypassed known-key validation, AC-B/AC7); a known key is
/// marked validated. The "Source" column shows the winning [`hekma_engine::SourceLayer`]
/// label (`engine-default` / `kind-default` / `instance` / `invocation-override`),
/// read per leaf from the engine's `source` tag (AD-2: `hekma` never re-derives it).
/// An empty effective config prints a plain info line rather than an empty table.
///
/// `revealed` (story 2-4, AC-C) overlays the engine-resolved cleartext for a secret
/// leaf under `--reveal`; without it (empty map) every `secret:` value stays masked
/// via the engine's `display()`.
fn render_effective_config(
    name: &str,
    effective: &EffectiveConfig,
    revealed: &std::collections::BTreeMap<String, String>,
) {
    let title = format!("Effective config for {name}");
    if effective.is_empty() {
        ui::info(format!("{title}: no config keys set"));
        return;
    }
    let columns = [
        ui::TableColumn::new("Key", 12, 40),
        ui::TableColumn::flexible("Value", 12),
        ui::TableColumn::new("Validated", 9, 12),
        ui::TableColumn::new("Source", 12, 20),
    ];
    let rows: Vec<Vec<ui::TableCell>> = effective
        .iter()
        .map(|(key, resolved)| {
            // The marker is derived from the `agent.*` pass-through prefix via the
            // engine accessor (AD-2: `hekma` never re-implements the boundary). A
            // pass-through leaf is "unvalidated"; a known key is "validated".
            let marker = if effective.is_unvalidated(key) {
                ui::TableCell::muted(UNVALIDATED_MARKER)
            } else {
                ui::TableCell::plain(VALIDATED_MARKER)
            };
            // The engine renders the value (no `toml::Value` in `hekma` — AD-2),
            // masking a secret by default; --reveal overlays the resolved cleartext.
            let value = match revealed.get(key.as_str()) {
                Some(cleartext) => cleartext.clone(),
                None => resolved.display(),
            };
            vec![
                ui::TableCell::skill(key.clone()),
                ui::TableCell::plain(value),
                marker,
                // The source layer is READ from the engine tag (story 2-3, FR-13);
                // `hekma` never re-derives it (AD-2).
                ui::TableCell::muted(resolved.source.as_str()),
            ]
        })
        .collect();
    ui::print_table(&title, &columns, &rows);
}

/// `hekma agent memory attach <name> --kind <kind> [--json]` — attach a Memory
/// Backing to an Agent Instance (story 5-1, FR-15, spine AD-11; `native`
/// behavior is story 5-2).
///
/// The instance name is validated FIRST (the shipped 4-3 M2 convention: a
/// malformed name is a usage error, exit `2`, uniformly), then the `--kind`
/// token against what THIS release implements (both vocabulary kinds —
/// `filesystem` since 5-1, `native` since 5-2; an unrecognized token is the
/// [`AgentUnknownKind`]-shaped usage error naming the accepted values). The
/// engine does everything else through path authority: it creates the managed
/// directory inside the Agent Home for `filesystem` (for `native` nothing is
/// created — the delegation is metadata) and persists the attachment; this
/// command only displays the path the ENGINE returned (DC-1 — `hekma` never joins
/// "memory" itself). Human mode (A-3/DC-6): a confirmation naming the
/// instance, the kind, its NFR-7 guarantee sentence, and the managed path on
/// stdout; diagnostics on stderr (AD-12).
///
/// `--json` (story 6-6: Epic 5's deferred wire surface, frozen at the contract
/// v1 freeze with the typed snake_case [`MemoryBackingKind`]/[`GuaranteeLevel`]
/// strings adopted VERBATIM) writes a single versioned
/// [`MemoryAttachDocument`] to STDOUT and nothing else there (AD-14). Only
/// THIS mode performs the extra `memory_status` read-back that fills
/// `declared` (the DC-10 delivery fact: whether the injected path will actually
/// reach the agent — `true` only for a `filesystem` backing whose adapter maps
/// `memory.dir` (the `hermes` builtin does, via `HERMES_HOME`, and so does the
/// `acp` builtin since epic 14's story 14-5 — the hermes-kind retirement
/// parity); `false` for a
/// mapping-less adapter and also for a `native` backing, where it means "no
/// delivery is offered", not "the adapter declined")
/// and `guarantee`; the human path stays byte-identical to its pre-freeze
/// behavior (one attach call, the guarantee computed locally from the kind),
/// so it can never fail where it succeeded before the wire existed.
pub fn memory_attach(name: &str, kind: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    // Validate the name BEFORE anything else so a malformed name exits 2
    // uniformly (never 3 via a lookup miss), per the test-pinned convention.
    validate_instance_name(name)?;
    let backing_kind = match kind {
        "filesystem" => MemoryBackingKind::Filesystem,
        "native" => MemoryBackingKind::Native,
        other => {
            return Err(AgentUnknownKind {
                message: format!(
                    "Unknown Memory Backing kind '{other}'. This release accepts: --kind \
                     filesystem, --kind native."
                ),
                ..Default::default()
            }
            .into())
        }
    };
    let routed = route(
        "PUT",
        &format!("/v0/instances/{}/memory", segment(name)),
        Some(json!({ "kind": backing_kind.as_str() })),
    )
    .map_err(RoutedError::into_diagnostic)?;
    // The managed directory the attach returned — computed by the engine in
    // the host (DC-1), never constructed here.
    let dir = PathBuf::from(
        routed
            .value
            .as_ref()
            .and_then(|document| document["dir"].as_str())
            .unwrap_or_default(),
    );
    if json {
        // The DC-10 delivery fact + the typed guarantee, read back from the
        // engine (hekma re-derives neither — AD-2). JSON-only: the human path
        // below must not gain an extra engine round-trip (or a new failure
        // mode) just because the wire surface exists. Right after a
        // successful attach the backing exists, so `None` is unreachable in
        // practice; it is an error, not a panic.
        // The attach was committed by the host; this read-back runs on a
        // read-only engine over the same state.db.
        let read_back =
            Engine::open_read_only(None).and_then(|engine| engine.blocking().memory_status(name));
        let status = match read_back {
            Ok(Some(status)) => status,
            Ok(None) => {
                return Err(AgentIo {
                    message: format!(
                        "Attached the Memory Backing to '{name}', but the engine reports no \
                         attachment; re-run hekma agent memory attach {name} --kind {kind} --json."
                    ),
                    ..Default::default()
                }
                .into())
            }
            // Retro #166 (finding B10): by this point the attach PERSISTED —
            // the backing REMAINS attached — so an errored read-back must say
            // so, never surface as a generic failure an operator could read
            // as "the attach failed". Name the partial state + the remediation
            // (the same-kind re-attach is an idempotent success, and
            // `memory detach` undoes it).
            Err(err) => return Err(attach_readback_failed(name, kind, &err).into()),
        };
        // A machine-consumable document must never carry U+FFFD replacement
        // characters: a managed path that is not valid UTF-8 is a NAMED error,
        // not a lossy silent rewrite.
        let dir = dir.to_str().ok_or_else(|| -> Box<dyn std::error::Error> {
            AgentIo {
                message: format!(
                    "The managed Memory Backing directory for '{name}' is not valid UTF-8 \
                     ('{}'); the --json document cannot represent it. Re-register the instance \
                     at a UTF-8 path.",
                    dir.display()
                ),
                ..Default::default()
            }
            .into()
        })?;
        let document = memory_attach_json(
            name.to_string(),
            status.kind,
            status.guarantee,
            dir.to_string(),
            status.declared,
        )?;
        println!("{document}");
        return Ok(());
    }
    ui::success(format!(
        "Attached {} Memory Backing to Agent Instance {}",
        kind,
        ui::skill_name(name)
    ));
    // NFR-7 boundary statement (DC-6): one sentence naming what is
    // guaranteed versus delegated, worded once in the engine so every
    // surface agrees.
    println!(
        "{}",
        GuaranteeLevel::for_kind(backing_kind).boundary_statement()
    );
    // Command result to stdout: the managed path, received from the
    // engine (DC-1) — never constructed here. For `native` this is the
    // COMPUTED location only (nothing was created).
    println!("{}", dir.display());
    Ok(())
}

/// Compose the `memory attach --json` read-back-failure diagnostic (retro
/// #166, finding B10). The caller only reaches here AFTER the attach
/// persisted, so the message must name the partial state — the backing
/// REMAINS attached, nothing was rolled back — plus the underlying cause and
/// both remediations, never a generic failure an operator could read as "the
/// attach failed".
fn attach_readback_failed(name: &str, kind: &str, err: &RegistryError) -> AgentIo {
    AgentIo {
        message: format!(
            "Attached the Memory Backing to '{name}', but reading the attachment back failed: \
             {err}. The attachment REMAINS attached (nothing was rolled back) — re-run \
             `hekma agent memory attach {name} --kind {kind} --json` (a same-kind re-attach is an \
             idempotent success) or undo it with `hekma agent memory detach {name}`."
        ),
        ..Default::default()
    }
}

/// `hekma agent memory detach <name> [--json]` — detach an Agent Instance's Memory
/// Backing (story 5-1). METADATA ONLY: the managed directory and its contents
/// remain on disk (operator data is never silently deleted); a later re-attach
/// re-adopts them. Same terminal-state guard as attach — no hot-swap, no force
/// escape. `--json` (story 6-6's deferred wire surface) emits a versioned
/// [`MemoryDetachDocument`] and nothing else on stdout (AD-14).
pub fn memory_detach(name: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    validate_instance_name(name)?;
    route(
        "DELETE",
        &format!("/v0/instances/{}/memory", segment(name)),
        None,
    )
    .map_err(RoutedError::into_diagnostic)?;
    if json {
        let document = memory_detach_json(name.to_string())?;
        println!("{document}");
        return Ok(());
    }
    ui::success(format!(
        "Detached the Memory Backing from Agent Instance {} (the managed directory \
         and its contents remain on disk)",
        ui::skill_name(name)
    ));
    Ok(())
}

/// Translate a [`ConfigError`] (story 2-1) into a `miette` diagnostic with a
/// remediation hint (NFR-1). The unknown-key class (AC-B) carries the offending
/// key + the nearest-key suggestion the engine computed; the shared name/store
/// classes reuse the existing agent diagnostics for a consistent surface;
/// malformed-layer names the layer + path (AC8).
fn map_config_error(err: ConfigError) -> Box<dyn std::error::Error> {
    match err {
        // AC-B: an unknown key outside `agent.*` — the engine already computed the
        // nearest valid key (or "no close match"); surface the whole message
        // (which names the key + the suggestion) with a pass-through remediation.
        ConfigError::UnknownKey { .. } => AgentUnknownConfigKey {
            message: format!(
                "{err}. Set a known unified key, or use the agent.* pass-through namespace for \
                 agent-native extras (e.g. hekma agent config set <name> agent.<key> <value>)."
            ),
            ..Default::default()
        }
        .into(),
        // Patch #3: a write that would nest a child under an existing scalar is
        // rejected (nothing persisted) — the message names the conflicting
        // ancestor; add the remediation.
        ConfigError::WriteShapeConflict { .. } => AgentConfig {
            message: format!(
                "{err}. Nothing was changed. Unset or rename the conflicting key first, then \
                 set the nested key."
            ),
            ..Default::default()
        }
        .into(),
        ConfigError::InvalidName { name, reason } => AgentInvalidName::split_why(
            format!("Invalid Agent Instance name '{name}'"),
            ": ",
            reason.to_string(),
            ". ",
            "Names must match ^[a-z0-9][a-z0-9_-]*$ (lowercase letters, digits, '_' or '-', \
             not starting with '_' or '-').",
        )
        .into(),
        ConfigError::NotFound { name } => AgentNotFound::split(
            format!("No Agent Instance named '{name}' is registered"),
            ". ",
            "List the Fleet with: hekma agent list",
        )
        .about(name)
        .into(),
        ConfigError::MalformedLayer {
            layer,
            path,
            detail,
        } => AgentConfig {
            message: format!(
                "The {layer} config layer at '{path}' could not be read/parsed: {detail}. \
                 Fix the TOML (or restore the file) and try again."
            ),
            ..Default::default()
        }
        .into(),
        ConfigError::Store { name, detail } => AgentStore {
            message: format!(
                "State store error for Agent Instance '{name}': {detail}. The state database may \
                 be inaccessible."
            ),
            ..Default::default()
        }
        .into(),
        // Story 2-4 (AC-C/AC11): `--reveal` re-resolved a secret and it failed
        // (unset env var, ill-permissioned/absent secrets file). A read-surface
        // DIAGNOSTIC (stderr, non-zero exit) — the detail names the NAME + the
        // resolvers tried + a remediation, never a value.
        ConfigError::SecretReveal { detail } => AgentConfig {
            message: format!(
                "{detail}. Set the environment variable, or add it to the engine secrets file \
                 (chmod 600), then try --reveal again."
            ),
            ..Default::default()
        }
        .into(),
        // Story 3-2 (AC-C): a KNOWN budget key with a malformed VALUE — a
        // `budget.tokens.*` that is not a whole number, or a `budget.breach_action`
        // that is not pause/stop/warn/block (or `block` on an instance without a
        // metering listener). Rejected before any persistence (nothing
        // changed); the message names the key + value + the accepted form.
        ConfigError::InvalidValue { .. } => AgentConfig {
            message: format!("{err}. Nothing was changed. Fix the value and try again."),
            ..Default::default()
        }
        .into(),
    }
}

/// `governance-vectors` (story 19-1, AD-7/FR-44): print the governance
/// conformance vectors — the versioned, SHA-256-checksummed decision artifact
/// a non-Rust Host pins to prove its external guard matches the engine's
/// budget/cost rules. `--json` prints the EMBEDDED artifact bytes VERBATIM
/// (byte-for-byte the released `vectors-v1.json`, the checksum pin target);
/// the human path prints a summary read from those same embedded bytes.
pub fn governance_vectors(json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let embedded = hekma_engine::governance_vectors_json();
    if json {
        // No added newline: the canonical document already ends with exactly
        // one, so stdout IS the pin target (a `sha256sum` of this output
        // matches the published `.sha256`).
        return write_stdout_exactly(embedded);
    }
    let summary =
        governance_vectors_summary(embedded, &hekma_engine::governance_vectors_checksum())?;
    write_stdout_exactly(&summary)
}

/// Write the exact bytes to stdout with the broken-pipe discipline (the
/// `emit_log_lines` shape, 19-1 review round 1): `print!` PANICS on a write
/// error and Rust ignores `SIGPIPE`, so `hekma agent governance-vectors
/// --json | head` used to abort with exit `101` panic noise. A broken pipe
/// (the consumer went away — `| head`, a closed terminal) is a clean
/// `Ok(())` (exit 0); any OTHER write failure is a real [`AgentIo`]
/// diagnostic.
fn write_stdout_exactly(bytes: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write;

    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    match out.write_all(bytes.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(()),
        Err(err) => classify_governance_stdout_write(err),
    }
}

/// Map a governance-vectors stdout write failure to either a clean `Ok(())`
/// (the consumer went away — `| head`, a closed terminal) or a real
/// [`AgentIo`] diagnostic (a genuine I/O failure, e.g. a full disk when
/// stdout is a file). Mirrors the log path's `classify_stdout_write`
/// discipline; separate because the diagnostic names THIS surface.
fn classify_governance_stdout_write(err: std::io::Error) -> Result<(), Box<dyn std::error::Error>> {
    if err.kind() == std::io::ErrorKind::BrokenPipe {
        Ok(())
    } else {
        Err(AgentIo {
            message: format!("Failed to write the governance vectors output to stdout: {err}"),
            ..Default::default()
        }
        .into())
    }
}

/// The `governance-vectors` human summary — artifact id, vectors + schema
/// versions, SHA-256 checksum, and the case mix — read from the embedded
/// bytes (the binary cannot drift from its artifact). Parsed TYPED against
/// the engine's own schema types (19-1 review round 1: the untyped-Value
/// shape printed `"(missing)"` / `schema v0` / `0 cases` for a
/// parseable-but-wrong document — a fabricated summary). `Err` if the
/// embedded document fails to parse or misses a field: a build defect,
/// reported honestly (surfaced, not silent; the error names the defect)
/// rather than printed as a fabricated summary.
fn governance_vectors_summary(
    embedded: &str,
    checksum: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let document: hekma_engine::VectorsDocument = match serde_json::from_str(embedded) {
        Ok(document) => document,
        Err(err) => {
            return Err(AgentIo {
                message: format!(
                    "The embedded governance vectors artifact does not match its schema: {err}. \
                     The artifact in this build is corrupt — please report it."
                ),
                ..Default::default()
            }
            .into())
        }
    };
    // Counted per kind with an exhaustive match, so a new case kind can never
    // be folded silently into another kind's count.
    let (
        mut decision_cases,
        mut derivation_cases,
        mut fence_cases,
        mut chain_cases,
        mut policy_cases,
        mut rearm_cases,
    ) = (0, 0, 0, 0, 0, 0);
    for case in &document.cases {
        match case {
            hekma_engine::Case::Decision(_) => decision_cases += 1,
            hekma_engine::Case::Derivation(_) => derivation_cases += 1,
            hekma_engine::Case::Fence(_) => fence_cases += 1,
            hekma_engine::Case::Chain(_) => chain_cases += 1,
            hekma_engine::Case::Policy(_) => policy_cases += 1,
            hekma_engine::Case::Rearm(_) => rearm_cases += 1,
        }
    }
    Ok(format!(
        "{}\n  checksum  sha256:{checksum}\n  cases     {} ({} decision, {} derivation, {} fence, \
         {} chain, {} policy, {} rearm)\n  \
         artifact  {}\n  pin       vectors_version + sha256 — re-run every case against your \
         guard on any upgrade\n",
        ui::success_text(format!(
            "governance conformance vectors {} — artifact `{}`, schema v{}",
            document.vectors_version, document.artifact, document.schema_version
        )),
        document.cases.len(),
        decision_cases,
        derivation_cases,
        fence_cases,
        chain_cases,
        policy_cases,
        rearm_cases,
        hekma_engine::GOVERNANCE_VECTORS_ARTIFACT_PATH,
    ))
}

/// The registered agent closest to `wanted`, for the error block's "did you
/// mean" (`ui::diag::nearest`). A read-only read that never starts a host;
/// any failure to read the Fleet offers nothing.
pub(crate) fn nearest_registered(wanted: &str) -> Option<String> {
    let engine = Engine::open_read_only(None).ok()?;
    let fleet = engine.blocking().fleet().ok()?;
    ui::diag::nearest(wanted, fleet.iter().map(|entry| entry.name.as_str()))
}

/// Enrich a read-only `FleetEntry` with live `acp_context_usage` (and its
/// updated `usage_gap`) from a running local Service Host when the instance is
/// an active `acp` agent. Never auto-starts a host and fails silently if no
/// host is running.
fn overlay_live_acp_context_usage(entry: &mut FleetEntry) {
    if entry.acp_context_usage.is_some()
        || !matches!(
            entry.state,
            LifecycleState::Running | LifecycleState::Paused
        )
        || entry.kind != "acp"
    {
        return;
    }
    let Ok(root) = state_root() else {
        return;
    };
    let Some(host) = HostClient::find(&root) else {
        return;
    };
    let host = host.bounded(std::time::Duration::from_secs(2)).passive();
    let path = format!("/v0/instances/{}", entry.name.as_str());
    let mut notes = Vec::new();
    let Ok(Some(body)) = host.call_collecting("GET", &path, None, &mut notes) else {
        return;
    };
    if let Ok(live) = serde_json::from_value::<FleetEntry>(body["instance"].clone()) {
        if live.acp_context_usage.is_some() {
            entry.acp_context_usage = live.acp_context_usage;
            entry.usage_gap = live.usage_gap;
        }
    }
}

/// Enrich a Fleet listing with live `acp_context_usage` (and updated
/// `usage_gap`) from a running local Service Host (if any active `acp`
/// instance is missing it).
fn overlay_live_fleet_acp_context_usage(entries: &mut [FleetEntry]) {
    let needs_live = entries.iter().any(|e| {
        e.acp_context_usage.is_none()
            && matches!(e.state, LifecycleState::Running | LifecycleState::Paused)
            && e.kind == "acp"
    });
    if !needs_live {
        return;
    }
    let Ok(root) = state_root() else {
        return;
    };
    let Some(host) = HostClient::find(&root) else {
        return;
    };
    let host = host.bounded(std::time::Duration::from_secs(2)).passive();
    let mut notes = Vec::new();
    let Ok(Some(body)) = host.call_collecting("GET", "/v0/fleet", None, &mut notes) else {
        return;
    };
    let Ok(live_entries) = serde_json::from_value::<Vec<FleetEntry>>(body["instances"].clone())
    else {
        return;
    };
    let mut live_map: std::collections::HashMap<String, FleetEntry> = live_entries
        .into_iter()
        .filter(|e| e.acp_context_usage.is_some())
        .map(|e| (e.name.as_str().to_string(), e))
        .collect();
    for entry in entries {
        if entry.acp_context_usage.is_none() {
            if let Some(live) = live_map.remove(entry.name.as_str()) {
                entry.acp_context_usage = live.acp_context_usage;
                entry.usage_gap = live.usage_gap;
            }
        }
    }
}

/// Open the engine READ-ONLY using the default (or env-overridden) state dir
/// (story 21-4: every CLI read). Passing `None` lets the engine resolve the
/// base via `HEKMA_STATE_DIR`/`KTESIO_STATE_DIR` then the platform data dir —
/// the engine remains the sole path authority. The engine owns its tokio
/// runtime; `hekma` drives it through the blocking facade.
///
/// Nothing is created and no host is started — except when the state.db is
/// at an OLDER schema: the migration is a write, so the command finds or
/// starts the local Service Host (which migrates on open) and reads again.
pub(crate) fn open_read_only_engine() -> Result<Engine, Box<dyn std::error::Error>> {
    match Engine::open_read_only(None) {
        Err(RegistryError::Store(hekma_engine::ports::StoreError::NeedsMigration { .. })) => {
            let root = state_root()?;
            let host = HostClient::connect(&root)
                .map_err(|err| RoutedError::Call(err).into_diagnostic())?;
            match Engine::open_read_only(None) {
                // A host from an OLDER build serves the directory: it opened
                // (and keeps) the old schema, so no write through it will
                // migrate — that host must be restarted, not "a write run".
                Err(RegistryError::Store(hekma_engine::ports::StoreError::NeedsMigration {
                    found,
                    current,
                })) if host.skewed_version().is_some() => Err(CallError::host_diagnostic(
                    format!(
                        "the state database is at schema v{found} and this build reads \
                         v{current}; the local Service Host (pid {}) is from hekma {} and \
                         does not migrate it — stop its agents and restart it (end pid {}), \
                         then run the command again",
                        host.pid,
                        host.skewed_version().unwrap_or_default(),
                        host.pid
                    ),
                    false,
                )),
                other => other.map_err(map_error),
            }
        }
        other => other.map_err(map_error),
    }
}

/// Whether the state root's Service Host (if one answers — never started
/// here) holds a live attributed capture for `name` (story 21-4). Any doubt
/// — no host, an older host without the field, a failed read — is `false`,
/// which keeps the raw fallback on (a duplicate line beats a silent follow).
pub(crate) fn host_holds_live_capture(name: &str) -> bool {
    let Ok(root) = state_root() else {
        return false;
    };
    let Some(host) = HostClient::find(&root) else {
        return false;
    };
    host.call(
        "GET",
        &format!("/v0/instances/{}/status", segment(name)),
        None,
    )
    .ok()
    .flatten()
    .and_then(|status| status["live_capture"].as_bool())
    .unwrap_or(false)
}

/// The state root every routed write targets — resolved through the engine's
/// path authority (a bad `HEKMA_STATE_DIR` is the same typed diagnostic an
/// engine open raises), never constructed here.
pub(crate) fn state_root() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let paths = hekma_engine::Registry::resolve_state_paths(None).map_err(map_error)?;
    Ok(paths.state_base().to_path_buf())
}

/// A routed write's answer (story 21-4): the response document and the pid
/// of the Service Host that served it.
pub(crate) struct Routed {
    /// The 2xx body, when there was one.
    pub(crate) value: Option<Value>,
    /// The serving host's process id.
    pub(crate) host_pid: u32,
}

impl Routed {
    /// The response's `instance` Fleet row (the lifecycle verbs' and
    /// registration's read-back).
    fn instance(&self) -> Option<FleetEntry> {
        let document = self.value.as_ref()?;
        serde_json::from_value(document.get("instance")?.clone()).ok()
    }

    /// [`Routed::instance`], or a named diagnostic when the host's read-back
    /// is missing (never a fabricated state).
    fn instance_or_err(&self, name: &str) -> Result<FleetEntry, Box<dyn std::error::Error>> {
        self.instance().ok_or_else(|| {
            AgentIo {
                message: format!(
                    "The local Service Host (pid {}) applied the command to '{name}' but sent \
                     no read-back of the instance; check it with: hekma agent show {name}",
                    self.host_pid
                ),
                ..Default::default()
            }
            .into()
        })
    }
}

/// Why a routed write failed: a state-root resolution failure (already a
/// diagnostic), or a call failure still to be mapped.
pub(crate) enum RoutedError {
    /// A ready diagnostic.
    Diagnostic(Box<dyn std::error::Error>),
    /// A Control API call failure.
    Call(CallError),
}

impl RoutedError {
    /// Render through the command's usual mappers: the engine families keep
    /// their exact diagnostics and exit codes; host failures are exit 1.
    pub(crate) fn into_diagnostic(self) -> Box<dyn std::error::Error> {
        match self {
            RoutedError::Diagnostic(err) => err,
            RoutedError::Call(CallError::Engine(err)) => map_engine_error(err),
            RoutedError::Call(CallError::EngineParked(parked)) => {
                let (err, still_parked) = *parked;
                map_engine_error_parked(err, Some(&still_parked))
            }
            RoutedError::Call(CallError::Registry(err)) => map_error(err),
            RoutedError::Call(CallError::Config(err)) => map_config_error(err),
            RoutedError::Call(CallError::Refused(message))
            | RoutedError::Call(CallError::Coded { message, .. }) => {
                CallError::host_diagnostic(message, true)
            }
            RoutedError::Call(CallError::Unavailable(message))
            | RoutedError::Call(CallError::NotSent(message)) => {
                CallError::host_diagnostic(message, false)
            }
        }
    }
}

/// Route one write to the state root's Service Host (story 21-4): find or
/// start the owner, make the call. A call refused BEFORE anything was sent
/// (the host had just exited) finds or starts the owner again and retries
/// once — a refused connection never applied anything.
pub(crate) fn route(method: &str, path: &str, body: Option<Value>) -> Result<Routed, RoutedError> {
    route_with(method, path, body, None)
}

/// [`route`] with the call bounded overall by `bound` (story 21-6: a set
/// act's bounded wait — past it the command reports that it lost patience
/// and the acts may still be committing, never a hang).
pub(crate) fn route_bounded(
    method: &str,
    path: &str,
    body: Option<Value>,
    bound: std::time::Duration,
) -> Result<Routed, RoutedError> {
    route_with(method, path, body, Some(bound))
}

fn route_with(
    method: &str,
    path: &str,
    body: Option<Value>,
    bound: Option<std::time::Duration>,
) -> Result<Routed, RoutedError> {
    let root = state_root().map_err(RoutedError::Diagnostic)?;
    let mut retried = false;
    loop {
        let client = HostClient::connect(&root).map_err(RoutedError::Call)?;
        let client = match bound {
            Some(bound) => client.bounded(bound),
            None => client,
        };
        match client.call(method, path, body.as_ref()) {
            Ok(value) => {
                return Ok(Routed {
                    value,
                    host_pid: client.pid,
                })
            }
            Err(CallError::NotSent(_)) if !retried => retried = true,
            Err(err) => return Err(RoutedError::Call(err)),
        }
    }
}

/// The unknown-kind diagnostic: the command that registers the agent the kind
/// names, when it names a known one, else the kinds there are.
fn unknown_kind(name: &str, kind: &str) -> Box<dyn std::error::Error> {
    let fix = match super::kinds::meant_by_kind(kind) {
        Some(agent) => format!(
            "{} runs under the acp kind{}: {}",
            agent.name,
            if agent.third_party_adapter {
                ", through a third-party adapter you install first"
            } else {
                ""
            },
            agent.register_command(name)
        ),
        None => format!(
            "The kinds are {}; list them, and the agents each runs, with: hekma agent kinds. \
             For anything else supply a manifest adapter with --manifest <path>.",
            hekma_engine::NATIVE_KINDS.join(", ")
        ),
    };
    AgentUnknownKind::split(format!("Unknown adapter kind '{kind}'"), ". ", fix).into()
}

/// Translate a [`RegistryError`] into a `miette` diagnostic carrying a
/// remediation hint (NFR-1: name the instance + reason + remediation).
pub(crate) fn map_error(err: RegistryError) -> Box<dyn std::error::Error> {
    match err {
        RegistryError::DuplicateName { name } => AgentDuplicateName::split(
            format!("An Agent Instance named '{name}' already exists"),
            ". ",
            format!(
                "Choose a different name, or remove the existing instance with: \
                 hekma agent remove {name}"
            ),
        )
        .into(),
        RegistryError::InvalidName { name, reason } => AgentInvalidName::split_why(
            format!("Invalid Agent Instance name '{name}'"),
            ": ",
            reason.to_string(),
            ". ",
            "Names must match ^[a-z0-9][a-z0-9_-]*$ (lowercase letters, digits, '_' or '-', \
             not starting with '_' or '-').",
        )
        .into(),
        RegistryError::NotFound { name } => AgentNotFound::split(
            format!("No Agent Instance named '{name}' is registered"),
            ". ",
            "List the Fleet with: hekma agent list",
        )
        .about(name)
        .into(),
        RegistryError::RunningRequiresForce { name } => AgentRunningRequiresForce::split(
            format!("Agent Instance '{name}' is running"),
            ". ",
            format!(
                "Stop it first, or pass --force to remove it anyway: \
                 hekma agent remove {name} --delete --force"
            ),
        )
        .into(),
        RegistryError::Io { name, path, source } => AgentIo::split_why(
            format!("Filesystem error for Agent Instance '{name}' at '{path}'"),
            ": ",
            source.to_string(),
            ". ",
            "Check directory permissions and available disk space.",
        )
        .into(),
        RegistryError::RemoveLeftoverHome { name, path, detail } => AgentIo {
            message: format!(
                "Agent Instance '{name}' was removed from the Fleet, but its Agent Home at \
                 '{path}' could not be deleted: {detail}. Remove the directory manually."
            ),
            ..Default::default()
        }
        .into(),
        // Story 2-3: the effective-config snapshot could not be written (AD-9/AD-6).
        // Surfaced through the lifecycle path as EngineError::Snapshot; this arm
        // keeps the RegistryError mapper exhaustive with a matching diagnostic.
        RegistryError::SnapshotWrite { name, path, detail } => AgentIo {
            message: format!(
                "Could not write the effective-config snapshot for '{name}' at '{path}': {detail}. \
                 Check directory permissions and available disk space, then start it again."
            ),
            ..Default::default()
        }
        .into(),
        RegistryError::RegisterOrphanRow {
            name,
            home_error,
            rollback_error,
        } => AgentIo {
            message: format!(
                "Agent Instance '{name}' left an orphaned registry row: its Agent Home could not \
                 be created ({home_error}) and the automatic rollback also failed \
                 ({rollback_error}). Remove the stale entry with: hekma agent remove {name} --force"
            ),
            ..Default::default()
        }
        .into(),
        RegistryError::UnknownAdapterKind { kind } => unknown_kind("<name>", &kind),
        RegistryError::ManifestNotFound { path } => AgentManifestNotFound::split(
            format!("No adapter.toml found at '{path}'"),
            ". ",
            "Point --manifest at a directory containing an adapter.toml, or at the file itself.",
        )
        .into(),
        RegistryError::ManifestUnreadable { path, detail } => AgentManifestUnreadable::split_why(
            format!("Could not read the adapter manifest at '{path}'"),
            ": ",
            detail.to_string(),
            ". ",
            "Check that it exists and is readable (a regular file, with read permission).",
        )
        .into(),
        RegistryError::ManifestInvalid { path, detail } => AgentManifestInvalid::split_why(
            format!("The adapter manifest at '{path}' is invalid"),
            ": ",
            detail.to_string(),
            ". ",
            "Fix the named section and try again.",
        )
        .into(),
        // Story 6-6 (FR-30, the v1 freeze): the manifest is well-formed but its
        // contract MAJOR does not negotiate with this engine. `detail` already
        // names BOTH versions and quotes the compatibility rule (rendered once
        // in hekma-adapter-api), so this arm adds only the remediation.
        RegistryError::ContractIncompatible { path, detail } => AgentContractIncompatible {
            message: format!(
                "The adapter manifest at '{path}' cannot load: {detail}. Ask the adapter author \
                 to retarget the manifest's contract_version to this engine's contract major — \
                 see docs/adapter-contract.md."
            ),
            ..Default::default()
        }
        .into(),
        RegistryError::NoMeteringSource { adapter } => AgentNoMeteringSource {
            message: format!(
                "Adapter '{adapter}' declares no viable Metering Source. Add a `[metering]` \
                 section with source = \"self-reported\" or \"engine-observed\" — Hekma rejects \
                 adapters with no metering source."
            ),
            ..Default::default()
        }
        .into(),
        RegistryError::NoCapabilities { adapter } => AgentNoCapabilities {
            message: format!(
                "Adapter '{adapter}' declares no capabilities. Add a `[capabilities]` section \
                 declaring at least one capability."
            ),
            ..Default::default()
        }
        .into(),
        // Story 5-1: the two Memory Backing guards. Both are invalid-STATE
        // rejections (exit `4`, DC-4) — no new exit-code number was minted — and
        // neither has a force escape (AD-11 forbids hot-swap outright, unlike
        // remove's RunningRequiresForce).
        RegistryError::MemoryBackingHotSwap { name, state } => AgentMemoryHotSwap {
            message: format!(
                "Agent Instance '{name}' is '{state}'; a Memory Backing cannot be hot-swapped. \
                 Attach/detach need a terminal state (registered, stopped, or failed). Bring it \
                 to a terminal state first: hekma agent stop {name} from running or paused"
            ),
            ..Default::default()
        }
        .into(),
        RegistryError::MemoryBackingKindConflict {
            name,
            attached,
            requested,
        } => AgentMemoryKindConflict::split(
            format!("Agent Instance '{name}' already has a '{attached}' Memory Backing attached"),
            "; ",
            format!("detach it before attaching '{requested}': hekma agent memory detach {name}"),
        )
        .into(),
        // Story 15-6 review round 1: the memory attach/detach commands hit a
        // busy store — the retry-class arm (never the catch-all's "database
        // may be inaccessible" misdiagnosis; contention is transient).
        RegistryError::Store(hekma_engine::ports::StoreError::Busy { waited_ms }) => {
            AgentStore::split(
                format!(
                    "The state store remained busy within the bounded {waited_ms}ms window — \
                 another hekma command holds the write transaction"
                ),
                ". ",
                "Retry the command once the other one finishes.",
            )
            .into()
        }
        // Story 15-6 review round 1: the attachment row COMMITTED but the
        // managed directory could not be ensured — a post-commit partial
        // failure that must name the committed state (the attachment stands)
        // and the self-heal, never read as "the attach failed".
        RegistryError::MemoryBackingRowCommittedDirFailed { name, path, detail } => AgentIo {
            message: format!(
                "The Memory Backing for '{name}' was committed to the state store, but its \
                 managed directory at '{path}' could not be ensured: {detail}. The attachment \
                 stands; the next start re-creates the directory (the start-path self-heal) \
                 once the path problem is fixed — no detach is needed."
            ),
            ..Default::default()
        }
        .into(),
        RegistryError::Store(inner) => AgentStore {
            message: format!("State store error: {inner}. The state database may be inaccessible."),
            ..Default::default()
        }
        .into(),
        // Story 17-2, review finding 16: the serve-options open-time-only
        // guard — unreachable through the shipped CLI paths (every `open`
        // applies the options once, on a fresh supervisor, before any
        // lifecycle). Mapped into the code-1 config class (the serve options
        // ARE open-time configuration, and the refusal is that
        // configuration's invariant); the arm keeps the mapper exhaustive —
        // if a future caller ever trips the guard, the diagnostic surfaces
        // the refusal verbatim instead of falling to the catch-all
        // unexplained.
        RegistryError::ServeOptionsOpenTimeOnly { detail } => AgentConfig {
            message: format!(
                "{detail}. This is an internal invariant of the engine's open path — \
                 please report it with the command you ran."
            ),
            ..Default::default()
        }
        .into(),
        // Story 17-4 (review finding 1): the outbox journal/ack file is
        // unreadable and the engine refuses to open rather than mint
        // duplicate event sequences. The detail names the file and the full
        // quarantine + re-sync remediation — surfaced verbatim.
        RegistryError::OutboxOpenRefused { detail } => AgentIo {
            message: format!("{detail}. Nothing was started or changed."),
            ..Default::default()
        }
        .into(),
    }
}

/// `detail` without its final full stop, for a message that continues with
/// its own sentence (a diagnostic that already ends in one would print `..`).
fn without_final_stop(detail: &str) -> &str {
    detail.trim_end().trim_end_matches('.')
}

/// Translate an [`EngineError`] (lifecycle: start / stop) into a `miette`
/// diagnostic with a remediation hint (NFR-1). The invalid-transition class
/// (AC4) and the launch-failed diagnostic (AC2) get their own codes; the shared
/// registry-shaped variants (NotFound / InvalidName / Store) reuse the existing
/// agent diagnostics for a consistent surface.
pub(crate) fn map_engine_error(err: EngineError) -> Box<dyn std::error::Error> {
    map_engine_error_parked(err, None)
}

/// [`map_engine_error`] for a refusal the host answered with what still
/// parks the calls, a budget `pause` or an Operator hold (`still_parked`, a
/// refused resume of a running agent): the same exit class, the sentence
/// said beside the refusal.
pub(crate) fn map_engine_error_parked(
    err: EngineError,
    still_parked: Option<&str>,
) -> Box<dyn std::error::Error> {
    match err {
        EngineError::NotFound { name } => AgentNotFound::split(
            format!("No Agent Instance named '{name}' is registered"),
            ". ",
            "List the Fleet with: hekma agent list",
        )
        .about(name)
        .into(),
        EngineError::InvalidName { name, reason } => AgentInvalidName::split_why(
            format!("Invalid Agent Instance name '{name}'"),
            ": ",
            reason.to_string(),
            ". ",
            "Names must match ^[a-z0-9][a-z0-9_-]*$ (lowercase letters, digits, '_' or '-', \
             not starting with '_' or '-').",
        )
        .into(),
        // AC4: the ONE uniform invalid-transition class, identical for every
        // adapter (it comes from the shared transition table).
        EngineError::InvalidTransition(inner) => AgentInvalidTransition::split(
            match still_parked {
                // A resume of a running agent whose calls a budget `pause`
                // parks (AI-18): said where the operator reads the refusal.
                Some(why) => format!("{inner}; {why}"),
                None => inner.to_string(),
            },
            ". ",
            "Check the instance's current state with: hekma agent list",
        )
        .into(),
        // AC2: the adapter/process diagnostic is preserved verbatim; the instance
        // is left in `failed`.
        EngineError::LaunchFailed { name, detail } => AgentLaunchFailed::split_why(
            format!("Agent Instance '{name}' failed to launch"),
            ": ",
            detail.to_string(),
            ". ",
            "The instance is now in the 'failed' state; fix the adapter's launch command and \
             try starting it again.",
        )
        .into(),
        // Story 22-1: no Run Key could be issued (the OS random source
        // failed): nothing was spawned and nothing changed.
        EngineError::CredentialUnavailable { name, .. } => AgentLaunchFailed {
            message: format!(
                "The operating system's random source failed, so no Run Key was issued and the \
                 agent '{name}' was not started. Nothing changed; check the system's random \
                 source and try again."
            ),
            ..Default::default()
        }
        .into(),
        // AC3: pause is UNSUPPORTED on this OS — fail fast QUOTING the declaration
        // (the level + OS) and pointing at `hekma agent show`. No state changed.
        EngineError::CapabilityUnsupported {
            name,
            capability,
            os,
            level,
        } => AgentCapabilityUnsupported::split_why(
            format!("Agent Instance '{name}' cannot {capability}"),
            ": ",
            format!("this agent declares {capability} '{level}' on {os}"),
            ". ",
            format!("Inspect its Capability Declaration with: hekma agent show {name}"),
        )
        .into(),
        // AI-7: `resume` targeted a PAUSED instance whose adapter declares PAUSE
        // unsupported on this OS — the engine cannot signal the suspension awake,
        // and the bare pause-unsupported diagnostic would strand an operator whose
        // instance is ALREADY `paused`. Name the state + the declaration and give
        // the real escape hatch (stop works without pause support) instead.
        EngineError::ResumeUnsupported { name, os, level } => AgentResumeUnsupported {
            message: format!(
                "Agent Instance '{name}' is paused, but this agent declares pause '{level}' \
                 on {os}, so resume cannot signal the suspension awake. Recovery: \
                 hekma agent stop {name} && hekma agent start {name}. The same resume does work on \
                 hosts where the adapter declares pause support (informational — this CLI \
                 cannot change this host's OS). Inspect the Capability Declaration with: \
                 hekma agent show {name}"
            ),
            ..Default::default()
        }
        .into(),
        EngineError::AdapterUnresolved { name, detail } => AgentLaunchFailed {
            message: format!(
                "Could not resolve the adapter to start Agent Instance '{name}': {detail}."
            ),
            ..Default::default()
        }
        .into(),
        EngineError::Log { name, path, detail } => AgentIo {
            message: format!(
                "Could not write the instance log for '{name}' at '{path}': {detail}. Check \
                 directory permissions and available disk space."
            ),
            ..Default::default()
        }
        .into(),
        // Story 2-3: the effective-config snapshot could not be written at start
        // (AD-9/AD-6). It lands before the `starting` transition, so the instance
        // stays in its prior state; name the snapshot path + a disk/permissions
        // remediation (NFR-1).
        EngineError::Snapshot { name, path, detail } => AgentIo {
            message: format!(
                "Could not write the effective-config snapshot for '{name}' at '{path}': {detail}. \
                 Check directory permissions and available disk space, then start it again."
            ),
            ..Default::default()
        }
        .into(),
        // Story 2-4 (AC-A/AC9): a `secret:NAME` reference could not be resolved at
        // start (unset env var, ill-permissioned/absent secrets file). Resolution
        // runs before the `starting` transition, so the instance stays in its prior
        // state; the detail names the NAME + resolvers + a remediation, never a
        // value (NFR-6).
        EngineError::Secret { name, detail } => AgentConfig::split_why(
            format!("Agent Instance '{name}' could not start"),
            ": ",
            without_final_stop(&detail),
            ". ",
            "Nothing was changed; set the secret and start it again.",
        )
        .into(),
        // Story 3-4 (AC-A): the engine-observed loopback forward listener could not
        // start (no configured upstream URL, a non-http upstream, or a bind failure).
        // It starts before the `starting` transition, so the instance stays in its
        // prior state; the detail is traffic-free (never a body/header/key — NFR-6).
        EngineError::ObservedMetering { name, detail } => AgentConfig::split_why(
            format!("Agent Instance '{name}' could not start engine-observed metering"),
            ": ",
            without_final_stop(&detail),
            ". ",
            "Nothing was changed; fix the metering configuration and start it again.",
        )
        .into(),
        // Story 12-1 (AC2): `start --detach` was refused for an engine-observed
        // instance — its loopback forward listener dies with the command, so a
        // detached start would strand the agent's model traffic on a dead port.
        // The engine refused BEFORE any side effect (the instance keeps its prior
        // state); the detail carries the why + the remediation.
        EngineError::Custody { name, detail } => AgentConfig {
            message: format!(
                "Agent Instance '{name}' cannot start under key custody: {}. Nothing was \
                 changed.",
                without_final_stop(&detail)
            ),
            ..Default::default()
        }
        .into(),
        EngineError::DetachRefused { name, detail } => AgentDetachRefused {
            message: format!(
                "Agent Instance '{name}' cannot be started with --detach: {}. Nothing \
                 was changed.",
                without_final_stop(&detail)
            ),
            ..Default::default()
        }
        .into(),
        EngineError::Backend { name, source } => AgentIo {
            message: format!("Process control failed for Agent Instance '{name}': {source}."),
            ..Default::default()
        }
        .into(),
        // Story 4.1 AC-C: `send` targeted an instance that is not `running`.
        // Not a transition error (there is no transition table entry for
        // `send`), so it gets its own remediation naming the current state.
        //
        // M2 fix (review of #79): the remediation VERB must match the
        // instance's ACTUAL state. A `paused` instance's correct remediation
        // is `hekma agent resume` — suggesting `hekma agent start` there hits a
        // SECOND, confusing `InvalidTransition` error (start only accepts
        // registered/stopped/failed), not a helpful fix. Every other
        // NOT-running state (registered/starting/stopping/stopped/failed)
        // keeps the original `start` remediation.
        EngineError::NotRunning { name, state } => {
            let remediation = if state == "paused" {
                format!("resume it with: hekma agent resume {name}")
            } else {
                format!("start it first with: hekma agent start {name}")
            };
            AgentNotRunning::split(
                format!("Agent Instance '{name}' is not running (current state: {state})"),
                "; ",
                format!("{remediation}. List the Fleet with: hekma agent list"),
            )
            .into()
        }
        // Story 4.1 AC-D: the instance IS running, but this engine session
        // holds no live stdin pipe for it (most commonly an instance ADOPTED
        // from a prior engine session). Distinct from CapabilityUnsupported —
        // the adapter's declaration may truthfully say `interaction:
        // guaranteed`; it is this session's reach that is limited. State the
        // single-lifetime boundary honestly rather than implying a bug.
        EngineError::InteractionUnavailable { name, detail } => AgentInteractionUnavailable {
            message: format!("Agent Instance '{name}' cannot receive input right now: {detail}."),
            ..Default::default()
        }
        .into(),
        // Story 4.1 fix pass (CRITICAL finding, review of #79): `send`'s
        // write to this instance's stdin did not complete within the bounded
        // timeout — the agent may be stuck (not draining its input).
        // Distinct from InteractionUnavailable: this engine session DID hold
        // a live pipe and attempted the write; it simply never came back.
        // The instance's interaction channel is now permanently unusable for
        // the rest of this session, so the remediation is a fresh start.
        EngineError::InteractionTimedOut { name, timeout_secs } => {
            AgentInteractionTimedOut::split_why(
                format!(
                    "Agent Instance '{name}' is not draining its input within {timeout_secs}s and \
                 may be stuck"
                ),
                ". ",
                "Its interaction channel is now unavailable for the rest of this session",
                "; ",
                format!(
                "restart it for a fresh one: hekma agent stop {name} && hekma agent start {name}"
            ),
            )
            .into()
        }
        // Fix pass (review of #80 follow-up — the CRITICAL finding): `stop`
        // sent SIGKILL but could not confirm the process's death within the
        // bound — most likely because it is stuck in an OS-level
        // uninterruptible I/O wait (e.g. disk pressure caused by a fast
        // writer with no reader-side backpressure). The instance is NOT
        // `stopped` — it stays `stopping`; point at retrying `stop` (which
        // will not re-block for the same duration if it is still stuck) and
        // name the likely cause honestly rather than implying a bug.
        EngineError::StopUnconfirmed { name, timeout_secs } => AgentStopUnconfirmed {
            message: format!(
                "Agent Instance '{name}' was sent SIGKILL but has not been confirmed dead \
                 within {timeout_secs}s; it may be stuck in an OS-level I/O wait (for example, \
                 disk pressure). It remains in the 'stopping' state. Try again with: \
                 hekma agent stop {name} — this will not re-block if it is still stuck, and will \
                 succeed once the process actually exits (which may require relieving disk \
                 pressure or waiting for the stuck I/O to resolve)."
            ),
            ..Default::default()
        }
        .into(),
        // Story 14-1 (spine AD-19): a second prompt targeted an `acp`
        // instance while a turn was in flight — the surfaced typed refusal
        // (ACP serializes turns per session; the first turn is unaffected).
        EngineError::AcpTurnInFlight { name } => AgentAcpTurnInFlight::split_why(
            format!("Agent Instance '{name}' already has an ACP turn in flight"),
            "; ",
            "the acp kind serializes turns per session",
            ". ",
            format!(
                "Wait for the current turn to complete (its stopReason lands in: \
                 hekma agent logs {name}), or stop the instance with: hekma agent stop {name}"
            ),
        )
        .into(),
        // Story 15-6 review round 1: the typed RETRY-class store refusals get
        // dedicated arms — a busy store or a raced conditional transition is
        // TRANSIENT, and the catch-all's "database may be inaccessible" text
        // would misdiagnose exactly the contention the busy_timeout exists
        // to bound (AI-18: the remediation must match the failure).
        EngineError::Store(hekma_engine::ports::StoreError::Busy { waited_ms }) => {
            AgentStore::split(
                format!(
                    "The state store remained busy within the bounded {waited_ms}ms window — \
                 another hekma command holds the write transaction"
                ),
                ". ",
                "Retry the command once the other one finishes.",
            )
            .into()
        }
        // A conditional transition lost the race: another command transitioned
        // the instance first (e.g. a concurrent `start`). Invalid-state class
        // (4) like the transition gate — the state at command time was not
        // what this command read — with the retry remediation.
        EngineError::Store(hekma_engine::ports::StoreError::StateConflict {
            name,
            expected,
            found,
        }) => AgentInvalidTransition {
            message: format!(
                "Agent Instance '{name}' is '{found}', not the expected '{expected}'; another \
                 command transitioned it first, so the conditional transition was refused. Retry \
                 the command — it re-reads the current state. List the Fleet with: hekma agent list"
            ),
            ..Default::default()
        }
        .into(),
        // NotFound-in-txn keeps the not-found class (3): an instance deleted
        // between this command's read and its store transaction is the
        // ordinary not-found outcome, not a store failure.
        EngineError::Store(hekma_engine::ports::StoreError::NotFound { name }) => {
            AgentNotFound::split(
                format!("No Agent Instance named '{name}' is registered"),
                ". ",
                "List the Fleet with: hekma agent list",
            )
            .about(name)
            .into()
        }
        EngineError::Store(inner) => AgentStore {
            message: format!("State store error: {inner}. The state database may be inaccessible."),
            ..Default::default()
        }
        .into(),
        // Story 15-6: the memory backing changed between the start's pre-check
        // read and the `→ starting` transition transaction (a concurrent
        // `hekma agent memory attach`/`detach` in another terminal raced the
        // start). No agent was launched and the instance state is unchanged —
        // only the inert pre-start artifacts remain — and the retry
        // remediation is the message. Same invalid-state class as
        // the transition gate (exit code 4).
        EngineError::MemoryBackingChangedUnderStart {
            name,
            precheck,
            snapshot,
        } => AgentInvalidTransition {
            message: format!(
                "The memory backing for '{name}' changed under start (pre-check saw \
                 {precheck}; the store transaction read {snapshot}): an attach/detach raced \
                 this start from another hekma command. No agent was launched and the \
                 instance state is unchanged — only the inert pre-start config snapshot and \
                 log directories remain, and the next start rewrites them. Retry: \
                 hekma agent start {name}"
            ),
            ..Default::default()
        }
        .into(),
        // Story 18-4: the adapter's declared lifecycle COMMAND failed (nonzero
        // exit, spawn failure, or bound overrun) — the pause/resume was NOT
        // applied and the instance's durable state is untouched (never a fake
        // pause). The engine's message carries the rendered command line (no
        // environment) + the failure mode; the remediation is the adapter's
        // to fix, so point at its manifest.
        EngineError::PauseCommandFailed {
            name,
            direction,
            command,
            detail,
        } => crate::error::AgentPauseCommandFailed {
            message: format!(
                "the {direction} command for Agent Instance '{name}' failed — the lifecycle \
                 change was NOT applied: {detail} (command: {command}). Fix the command in \
                 the adapter's manifest and retry: hekma agent show {name}"
            ),
            ..Default::default()
        }
        .into(),
        // Story 18-4: `drain` targeted an instance that is not `running` —
        // the same invalid-state class as `send`'s gate (the instance exists,
        // the timing is wrong). The engine's message names drain's own
        // remediation (start it, or plain stop for a paused one).
        EngineError::DrainRefused { name, state } => AgentNotRunning::split_why(
            format!("Agent Instance '{name}' is not running (current state: {state})"),
            "; ",
            "drain stops a running agent",
            " — ",
            format!(
                "start it first with: hekma agent start {name}, or use plain stop for a \
                 paused one with: hekma agent stop {name}. List the Fleet with: hekma agent list"
            ),
        )
        .into(),
        // Story 18-4: a drain bound outside 1..=600000 was requested
        // programmatically (the CLI's clap range refuses it at parse time).
        // Usage class — the value, not the environment, is at fault.
        EngineError::DrainBoundInvalid { bound_ms } => crate::error::AgentDrainBoundInvalid {
            message: format!(
                "invalid drain bound {bound_ms}ms: it must be between 1 and 600000 (the \
                 adapter-contract maximum); a zero bound could never let a drain's pause \
                 command start"
            ),
            ..Default::default()
        }
        .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hekma_engine::AdapterRef;

    /// Serializes the in-process engine-driver tests that mutate the shared
    /// `KTESIO_STATE_DIR` process env var (`config_get_*` + `list_and_show_*`), so
    /// they never race each other under the multi-threaded test runner (one test
    /// clearing the var mid-run would break another's `open_engine`). A poisoned
    /// lock is fine — the guard is only for env-var mutual exclusion.
    static STATE_DIR_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Round 5 of #404: the final drain's settle rule, pinned without a
    /// timed harness. Every earlier break shape missed one half of the
    /// contract — breaking on the FIRST EMPTY read re-exposed the
    /// cross-process race the retry closes, and breaking on the FIRST
    /// NON-EMPTY read still missed an engine line landing right after an
    /// agent-out line already in the file.
    #[test]
    fn final_drain_settles_only_on_quiet_after_content() {
        assert!(
            !final_drain_settles(false, false),
            "a poll that FOUND content never settles — the late engine line \
             can land right after it"
        );
        assert!(
            !final_drain_settles(true, false),
            "content after content EXTENDS the drain, never ends it"
        );
        assert!(
            !final_drain_settles(false, true),
            "quiet BEFORE any content keeps retrying — the in-flight line \
             has not landed yet"
        );
        assert!(
            final_drain_settles(true, true),
            "quiet AFTER content settles: the writer was idle a full poll \
             interval (its residual — a line landing only after that quiet \
             poll — is documented on final_drain_settles)"
        );
    }

    #[test]
    fn disposition_from_flags_resolves_each_combination() {
        assert_eq!(
            DispositionArg::from_flags(true, false),
            DispositionArg::Delete
        );
        assert_eq!(
            DispositionArg::from_flags(false, true),
            DispositionArg::Retain
        );
        assert_eq!(
            DispositionArg::from_flags(false, false),
            DispositionArg::Unspecified
        );
    }

    // ---- The bounded backlog window's env resolution (logs --follow prime) ----

    #[test]
    fn backlog_lines_env_unset_resolves_to_the_default_silently() {
        // The common case: no env at all → the default window, and NEVER a
        // note (an unset variable is not a misconfiguration).
        assert_eq!(resolve_backlog_lines(None), (200, None));
    }

    #[test]
    fn backlog_lines_env_positive_integer_is_honored() {
        assert_eq!(resolve_backlog_lines(Some("1")), (1, None));
        assert_eq!(resolve_backlog_lines(Some("200")), (200, None));
        assert_eq!(resolve_backlog_lines(Some("5000")), (5000, None));
    }

    #[test]
    fn backlog_lines_env_garbage_falls_back_to_the_default_with_a_note() {
        // Non-numeric, zero, negative, empty, and u64 overflow ALL fall
        // back to the default — never a crash, never a silent 0 — and each
        // carries a stderr note that NAMES the offending value and the env
        // var (surfaced, not silent).
        for bad in ["abc", "0", "-5", "", "3.5", "99999999999999999999999"] {
            let (lines, note) = resolve_backlog_lines(Some(bad));
            assert_eq!(lines, 200, "[{bad}] the default window applies");
            let note = note.unwrap_or_else(|| panic!("[{bad}] the fallback must carry a note"));
            assert!(
                note.contains(&format!("HEKMA_LOGS_BACKLOG_LINES value {bad:?}")),
                "[{bad}] the note names the env var and the bad value: {note}"
            );
            assert!(
                note.contains("200"),
                "[{bad}] the note names the default it fell back to: {note}"
            );
        }
    }

    #[test]
    fn backlog_lines_env_surrounding_whitespace_is_tolerated() {
        // A shell-exported value often trails a newline; trim before the
        // strict integer parse.
        assert_eq!(resolve_backlog_lines(Some(" 42\n")), (42, None));
    }

    #[test]
    fn raw_fallback_qualifier_is_byte_identical_when_nothing_was_skipped() {
        // skipped_beyond == 0 → EXACTLY the base qualifier (the fresh-
        // capture and gap-fits-the-window shapes are unchanged).
        assert_eq!(raw_fallback_qualifier(0), RAW_FALLBACK_QUALIFIER);
    }

    #[test]
    fn raw_fallback_qualifier_names_the_skipped_count_when_the_gap_exceeds_the_window() {
        let note = raw_fallback_qualifier(3);
        assert!(
            note.starts_with(RAW_FALLBACK_QUALIFIER),
            "the base qualifier stays the prefix: {note}"
        );
        assert!(
            note.contains("skipped 3 earlier complete line(s)"),
            "the skipped-beyond count is named: {note}"
        );
        assert!(
            note.contains("HEKMA_LOGS_BACKLOG_LINES"),
            "the tuning env is named so the operator can widen the window: {note}"
        );
    }

    #[test]
    fn disposition_from_flags_fails_closed_to_retain_when_both_set() {
        // F10: clap makes these mutually exclusive, but as defense-in-depth an
        // ambiguous both-set input must fail CLOSED to Retain (the safe
        // default), never silently prefer Delete.
        assert_eq!(
            DispositionArg::from_flags(true, true),
            DispositionArg::Retain
        );
    }

    #[test]
    fn unspecified_resolves_to_retain_the_safe_default() {
        assert_eq!(
            DispositionArg::Unspecified.resolve(),
            RemoveDisposition::Retain
        );
        assert_eq!(DispositionArg::Retain.resolve(), RemoveDisposition::Retain);
        assert_eq!(DispositionArg::Delete.resolve(), RemoveDisposition::Delete);
    }

    #[test]
    fn map_error_includes_remediation_hints() {
        let dup = map_error(RegistryError::DuplicateName {
            name: "demo".into(),
        });
        assert!(dup.to_string().contains("hekma agent remove demo"));

        let running = map_error(RegistryError::RunningRequiresForce {
            name: "live".into(),
        });
        assert!(running.to_string().contains("--force"));

        let invalid = map_error(RegistryError::InvalidName {
            name: "Bad".into(),
            reason: hekma_engine::NameError::BadChar,
        });
        assert!(invalid.to_string().contains("^[a-z0-9]"));

        let missing = map_error(RegistryError::NotFound {
            name: "ghost".into(),
        });
        assert!(missing.to_string().contains("hekma agent list"));

        let io = map_error(RegistryError::Io {
            name: "demo".into(),
            path: "/x/agents/demo".into(),
            source: std::io::Error::other("boom"),
        });
        assert!(io.to_string().contains("/x/agents/demo"));

        let leftover = map_error(RegistryError::RemoveLeftoverHome {
            name: "demo".into(),
            path: "/x/agents/demo".into(),
            detail: "still there".into(),
        });
        assert!(leftover.to_string().contains("removed from the Fleet"));

        // F2: the orphan-row partial failure renders the --force remediation.
        let orphan = map_error(RegistryError::RegisterOrphanRow {
            name: "demo".into(),
            home_error: "mkdir failed".into(),
            rollback_error: "delete blocked".into(),
        });
        let orphan_msg = orphan.to_string();
        assert!(orphan_msg.contains("orphaned registry row"));
        assert!(orphan_msg.contains("hekma agent remove demo --force"));

        // Store errors surface as a state-store diagnostic.
        let store = map_error(RegistryError::Store(
            hekma_engine::ports::StoreError::Backend("db gone".into()),
        ));
        assert!(store.to_string().contains("State store error"));
    }

    #[test]
    fn map_error_renders_the_contract_incompatible_rejection() {
        // Story 6-6 (FR-30): the negotiation rejection keeps BOTH versions +
        // the rule from the engine's message verbatim, and adds the
        // retarget-the-manifest remediation. The rule literal below is pinned
        // against the REAL message in the engine's
        // `incompatible_major_fails_naming_both_versions_and_the_rule` (hekma
        // depends on the engine's surface, not the adapter-api crate
        // directly), so text drift fails there first.
        let detail = "incompatible adapter contract: manifest declares 2.1.0, engine speaks \
                      1.0.0 — compatible iff the major versions match (contract v1 policy, \
                      docs/adapter-contract.md#versioning)";
        let err = map_error(RegistryError::ContractIncompatible {
            path: "/x/adapter.toml".into(),
            detail: detail.to_string(),
        });
        let msg = err.to_string();
        assert!(msg.contains("/x/adapter.toml"), "{msg}");
        assert!(msg.contains("2.1.0"), "names the manifest version: {msg}");
        assert!(msg.contains("1.0.0"), "names the engine version: {msg}");
        assert!(
            msg.contains("compatible iff the major versions match"),
            "quotes the rule: {msg}"
        );
        assert!(
            msg.contains("docs/adapter-contract.md"),
            "points at the policy page: {msg}"
        );
    }

    #[test]
    fn attach_readback_failure_names_the_persisted_attachment() {
        // Retro #166 (finding B10): after a persisted attach, an errored
        // --json read-back must name the partial state — the backing REMAINS
        // attached — plus the underlying cause and both remediations, never a
        // generic failure an operator could read as "the attach failed".
        // (The read-back cannot be faulted end-to-end without a store-fault
        // harness, so the composed diagnostic is pinned at this seam.)
        let err = attach_readback_failed(
            "demo",
            "filesystem",
            &RegistryError::Io {
                name: "demo".into(),
                path: "/x/agents/demo".into(),
                source: std::io::Error::other("boom"),
            },
        );
        let msg = err.to_string();
        assert!(
            msg.contains("Attached the Memory Backing to 'demo'"),
            "names the completed attach: {msg}"
        );
        assert!(
            msg.contains("REMAINS attached"),
            "names the partial state: {msg}"
        );
        assert!(msg.contains("boom"), "carries the underlying cause: {msg}");
        assert!(
            msg.contains("hekma agent memory attach demo --kind filesystem --json"),
            "gives the re-run remediation: {msg}"
        );
        assert!(
            msg.contains("hekma agent memory detach demo"),
            "gives the undo remediation: {msg}"
        );
    }

    #[test]
    fn memory_json_serializers_pin_the_frozen_documents() {
        // In-process half of the freeze fixtures (the end-to-end key-set
        // assertions live in agent_cli.rs): the documents' key-sets, the
        // MEMORY_SCHEMA_VERSION literal, and the verbatim snake_case wire
        // strings are pinned here too, so a wire change cannot slip past the
        // binary-spawning suite alone.
        let attach: serde_json::Value = serde_json::from_str(
            &memory_attach_json(
                "demo".to_string(),
                MemoryBackingKind::Filesystem,
                GuaranteeLevel::ManagedDirByteDurable,
                "/home/agents/demo/memory".to_string(),
                true,
            )
            .expect("serialize"),
        )
        .expect("parse");
        assert_eq!(
            sorted(attach.as_object().expect("object")),
            [
                "declared",
                "dir",
                "guarantee",
                "instance",
                "kind",
                "schema_version"
            ]
        );
        assert_eq!(attach["schema_version"], serde_json::json!(1));
        assert_eq!(attach["kind"], serde_json::json!("filesystem"));
        assert_eq!(
            attach["guarantee"],
            serde_json::json!("managed_dir_byte_durable")
        );
        assert_eq!(attach["declared"], serde_json::json!(true));

        let native: serde_json::Value = serde_json::from_str(
            &memory_attach_json(
                "nat".to_string(),
                MemoryBackingKind::Native,
                GuaranteeLevel::HomePersistenceOnly,
                "/home/agents/nat/memory".to_string(),
                false,
            )
            .expect("serialize"),
        )
        .expect("parse");
        assert_eq!(native["kind"], serde_json::json!("native"));
        assert_eq!(
            native["guarantee"],
            serde_json::json!("home_persistence_only")
        );
        assert_eq!(native["declared"], serde_json::json!(false));

        let detach: serde_json::Value =
            serde_json::from_str(&memory_detach_json("demo".to_string()).expect("serialize"))
                .expect("parse");
        assert_eq!(
            sorted(detach.as_object().expect("object")),
            ["instance", "schema_version"]
        );
        assert_eq!(detach["schema_version"], serde_json::json!(1));
        assert_eq!(detach["instance"], serde_json::json!("demo"));
    }

    /// Sorted JSON object keys, for the in-process frozen key-set pins.
    fn sorted(keys: &serde_json::Map<String, serde_json::Value>) -> Vec<String> {
        let mut keys: Vec<String> = keys.keys().cloned().collect();
        keys.sort();
        keys
    }

    #[test]
    fn map_engine_error_renders_the_interaction_timed_out_diagnostic() {
        // Fix pass (CRITICAL finding, review of #79) coverage-closer: unlike
        // every OTHER `map_engine_error` arm (all reached only indirectly
        // through full CLI-process-spawning tests in `agent_cli.rs`),
        // `EngineError::InteractionTimedOut`'s CLI rendering CANNOT be
        // exercised that way at all — a genuinely stuck write needs a LIVE
        // pipe, which only exists within the SAME engine session that
        // spawned it, but a single `hekma agent send` invocation opens its OWN
        // fresh `Engine` and exits after one call; a SEPARATE `hekma agent
        // send` reaching an instance a prior invocation started can only do
        // so via `adopt_orphans`, which NEVER carries a live pipe (mirrors
        // the story's OWN Task 8 Deviation 1 finding for
        // `InteractionUnavailable`'s happy path — the same structural
        // constraint, one variant further). So this diagnostic's rendering
        // is unit-tested directly here, mirroring `map_error_includes_
        // remediation_hints`'s existing direct-call pattern for `map_error`.
        let err = map_engine_error(EngineError::InteractionTimedOut {
            name: "stuck".to_string(),
            timeout_secs: 5,
        });
        let msg = err.to_string();
        assert!(msg.contains("stuck"), "names the instance: {msg}");
        assert!(msg.contains('5'), "names the bound: {msg}");
        assert!(
            msg.contains("hekma agent stop stuck") && msg.contains("hekma agent start stuck"),
            "points at a restart for a fresh channel: {msg}"
        );
        assert!(
            !msg.contains("unsupported") && !msg.contains("declares"),
            "must never be misattributed to CapabilityUnsupported: {msg}"
        );
    }

    #[test]
    fn every_engine_error_mapper_arm_preserves_its_documented_exit_code() {
        // Story 4-3 fix pass (H1) — closing a PROVEN gate hole. `exit_code.rs`
        // pins `classify(AgentInteractionTimedOut) == 6`, and `agent_cli.rs` pins
        // that `main` wires `classify` to the process status. NOTHING pinned the
        // middle link: that the timeout PATH actually PRODUCES an
        // `AgentInteractionTimedOut`. An adversarial pass changed the
        // `EngineError::InteractionTimedOut` arm of `map_engine_error` to build an
        // `AgentIo` instead — silently demoting the documented `6` to `1` — and
        // the whole suite still passed.
        //
        // This test closes that seam for EVERY engine-error class that carries a
        // non-`1` code: it drives the REAL mapper and then the REAL classifier, so
        // severing any arm changes an asserted number. It is deterministic and
        // runs on ALL THREE OSes (no process spawn), which matters because codes
        // `5` and `6` have no cross-OS end-to-end path (`send`/`pause` both need a
        // genuinely running child, and the surviving-engine harness is Unix-only).
        use crate::exit_code::{classify, ExitCode};

        let cases: Vec<(&str, EngineError, ExitCode)> = vec![
            (
                // 6 — the hole the adversarial pass proved.
                "InteractionTimedOut",
                EngineError::InteractionTimedOut {
                    name: "stuck".to_string(),
                    timeout_secs: 5,
                },
                ExitCode::TimedOut,
            ),
            (
                "InteractionUnavailable",
                EngineError::InteractionUnavailable {
                    name: "svc".to_string(),
                    detail: "no live process handle".to_string(),
                },
                ExitCode::Unsupported,
            ),
            (
                "CapabilityUnsupported",
                EngineError::CapabilityUnsupported {
                    name: "un".to_string(),
                    capability: "pause".to_string(),
                    os: "linux".to_string(),
                    level: "unsupported".to_string(),
                },
                ExitCode::Unsupported,
            ),
            (
                // AI-7: the dedicated resume-under-unsupported-pause diagnostic —
                // the same capability-unsupported class (5), never a demotion.
                "ResumeUnsupported",
                EngineError::ResumeUnsupported {
                    name: "pz".to_string(),
                    os: "linux".to_string(),
                    level: "unsupported".to_string(),
                },
                ExitCode::Unsupported,
            ),
            (
                // Story 12-1: the detached-start refusal — the same
                // unsupported-for-this-instance class (5), never a demotion.
                "DetachRefused",
                EngineError::DetachRefused {
                    name: "obs".to_string(),
                    detail: "its loopback listener dies with the command".to_string(),
                },
                ExitCode::Unsupported,
            ),
            (
                "NotRunning",
                EngineError::NotRunning {
                    name: "svc".to_string(),
                    state: "stopped".to_string(),
                },
                ExitCode::InvalidState,
            ),
            (
                "StopUnconfirmed",
                EngineError::StopUnconfirmed {
                    name: "svc".to_string(),
                    timeout_secs: 5,
                },
                ExitCode::InvalidState,
            ),
            (
                // Story 14-1: the acp in-flight refusal — an invalid-state
                // refusal (4), never a demotion to General.
                "AcpTurnInFlight",
                EngineError::AcpTurnInFlight {
                    name: "acp-svc".to_string(),
                },
                ExitCode::InvalidState,
            ),
            (
                "InvalidName",
                EngineError::InvalidName {
                    name: "Bad Name".to_string(),
                    reason: hekma_engine::NameError::BadFirstChar,
                },
                ExitCode::Usage,
            ),
            (
                "NotFound",
                EngineError::NotFound {
                    name: "ghost".to_string(),
                },
                ExitCode::NotFound,
            ),
            (
                "LaunchFailed",
                EngineError::LaunchFailed {
                    name: "svc".to_string(),
                    detail: "exec failed".to_string(),
                },
                ExitCode::General,
            ),
            (
                // Story 15-6: the raced-start refusal stays in the
                // invalid-state class (4) — the frozen table's "invalid state
                // at command time" row — WITH the retry remediation. Pinned
                // here (review round 1) because this is exactly the arm an
                // adversarial retarget could demote to the Store catch-all
                // (1) while every other test stays green.
                "MemoryBackingChangedUnderStart",
                EngineError::MemoryBackingChangedUnderStart {
                    name: "svc".to_string(),
                    precheck: "none".to_string(),
                    snapshot: "kind 'filesystem' attached at 2026-10-17T00:00:00Z".to_string(),
                },
                ExitCode::InvalidState,
            ),
            (
                // Story 15-6 review round 1: the busy store keeps the
                // general store class (1) — a transient contention, not a
                // state problem — but its arm is DEDICATED (retry
                // remediation, never "database may be inaccessible").
                "Store(Busy)",
                EngineError::Store(hekma_engine::ports::StoreError::Busy { waited_ms: 5000 }),
                ExitCode::General,
            ),
            (
                // Story 15-6 review round 1: the raced conditional transition
                // joins the invalid-state class (4) — the state at command
                // time was not what this command read.
                "Store(StateConflict)",
                EngineError::Store(hekma_engine::ports::StoreError::StateConflict {
                    name: "svc".to_string(),
                    expected: "registered".to_string(),
                    found: "starting".to_string(),
                }),
                ExitCode::InvalidState,
            ),
            (
                // Story 15-6 review round 1: NotFound-in-txn KEEPS the
                // not-found class (3) — an instance deleted between a
                // command's read and its store transaction is the ordinary
                // not-found outcome, never a store failure.
                "Store(NotFound)",
                EngineError::Store(hekma_engine::ports::StoreError::NotFound {
                    name: "ghost".to_string(),
                }),
                ExitCode::NotFound,
            ),
        ];

        for (what, engine_error, expected) in cases {
            let mapped = map_engine_error(engine_error);
            assert_eq!(
                classify(mapped.as_ref()),
                expected,
                "`EngineError::{what}` must still map to a diagnostic that classifies \
                 as {expected:?} — the exit code is a FROZEN v1 compatibility surface \
                 (PRD §7). Rendered diagnostic: {mapped}",
            );
        }
    }

    #[test]
    fn registry_error_mapper_arms_preserve_their_documented_exit_codes() {
        // The `map_error` half of the same seam (fix pass, H1): the registry-shaped
        // diagnostics `register`/`remove`/`show --json`/`usage` raise.
        use crate::exit_code::{classify, ExitCode};

        let cases: Vec<(&str, RegistryError, ExitCode)> = vec![
            (
                "InvalidName",
                RegistryError::InvalidName {
                    name: "Bad Name".to_string(),
                    reason: hekma_engine::NameError::BadFirstChar,
                },
                ExitCode::Usage,
            ),
            (
                "DuplicateName",
                RegistryError::DuplicateName {
                    name: "alpha".to_string(),
                },
                ExitCode::Usage,
            ),
            (
                "NotFound",
                RegistryError::NotFound {
                    name: "ghost".to_string(),
                },
                ExitCode::NotFound,
            ),
            (
                "RunningRequiresForce",
                RegistryError::RunningRequiresForce {
                    name: "svc".to_string(),
                },
                ExitCode::InvalidState,
            ),
            (
                // Story 5-1 (DC-4): the hot-swap guard joins code 4 — no new
                // exit-code number was minted.
                "MemoryBackingHotSwap",
                RegistryError::MemoryBackingHotSwap {
                    name: "svc".to_string(),
                    state: "running".to_string(),
                },
                ExitCode::InvalidState,
            ),
            (
                // Story 5-1 (DC-4): a kind conflict is likewise invalid state.
                "MemoryBackingKindConflict",
                RegistryError::MemoryBackingKindConflict {
                    name: "svc".to_string(),
                    attached: "filesystem".to_string(),
                    requested: "native".to_string(),
                },
                ExitCode::InvalidState,
            ),
            (
                // Story 15-6 review round 1: a busy store through the memory
                // commands keeps the general store class (1), from its
                // DEDICATED retry arm.
                "Store(Busy)",
                RegistryError::Store(hekma_engine::ports::StoreError::Busy { waited_ms: 5000 }),
                ExitCode::General,
            ),
            (
                // Story 15-6 review round 1: the post-commit directory-ensure
                // partial failure surfaces as the general I/O class (1),
                // naming the committed attachment (never "the attach
                // failed").
                "MemoryBackingRowCommittedDirFailed",
                RegistryError::MemoryBackingRowCommittedDirFailed {
                    name: "svc".to_string(),
                    path: "/x/agents/svc/memory".to_string(),
                    detail: "the managed memory directory path is a symlink".to_string(),
                },
                ExitCode::General,
            ),
        ];

        for (what, registry_error, expected) in cases {
            let mapped = map_error(registry_error);
            assert_eq!(
                classify(mapped.as_ref()),
                expected,
                "`RegistryError::{what}` must still classify as {expected:?} \
                 (frozen exit-code surface, PRD §7). Rendered: {mapped}",
            );
        }
    }

    #[test]
    fn a_malformed_name_is_a_usage_error_not_a_not_found() {
        // Fix pass (M2): `usage <name>` and `show --json` resolve the instance by
        // scanning `fleet()`, so a malformed name used to be reported as NotFound
        // (3) while `logs`/`stop`/`show` reported the same input as a usage error
        // (2). `validate_instance_name` is what makes it uniformly 2.
        use crate::exit_code::{classify, ExitCode};

        for bad in ["Bad Name", "", "UPPER", "-leading-dash", "has space"] {
            let err = validate_instance_name(bad).expect_err("malformed name must be rejected");
            assert_eq!(
                classify(err.as_ref()),
                ExitCode::Usage,
                "`{bad}` must be a usage error (2); rendered: {err}",
            );
        }
        // A well-formed name passes through untouched (no existence check here —
        // that stays the caller's Fleet lookup).
        for good in ["alpha", "a", "a-b_c9", "0start"] {
            assert!(validate_instance_name(good).is_ok(), "`{good}` is valid");
        }
    }

    #[test]
    fn map_engine_error_renders_the_stop_unconfirmed_diagnostic() {
        // Fix pass (review of #80 follow-up — the CRITICAL finding)
        // coverage-closer: mirrors `map_engine_error_renders_the_
        // interaction_timed_out_diagnostic`'s reasoning exactly —
        // `EngineError::StopUnconfirmed` needs a process GENUINELY stuck in
        // an OS-level uninterruptible I/O wait (disk exhaustion), which a
        // full CLI-process-spawning test cannot safely or deterministically
        // induce (and must never attempt against the real host disk — see
        // the fix pass's mandatory ramdisk-only empirical proof). So this
        // diagnostic's rendering is unit-tested directly here instead.
        let err = map_engine_error(EngineError::StopUnconfirmed {
            name: "stuck".to_string(),
            timeout_secs: 5,
        });
        let msg = err.to_string();
        assert!(msg.contains("stuck"), "names the instance: {msg}");
        assert!(msg.contains('5'), "names the bound: {msg}");
        assert!(
            msg.contains("SIGKILL") && msg.contains("I/O wait"),
            "names the honest likely cause, not a generic failure: {msg}"
        );
        assert!(
            msg.contains("'stopping'"),
            "states the instance's actual (non-terminal) state honestly: {msg}"
        );
        assert!(
            msg.contains("hekma agent stop stuck"),
            "points at retrying stop rather than a generic remediation: {msg}"
        );
    }

    #[test]
    fn map_error_covers_story_1_3_adapter_variants() {
        let unknown = map_error(RegistryError::UnknownAdapterKind {
            kind: "nope".into(),
        });
        assert!(unknown.to_string().contains("Unknown adapter kind 'nope'"));
        assert!(unknown.to_string().contains("--manifest"));

        let not_found = map_error(RegistryError::ManifestNotFound {
            path: "/x/adapter.toml".into(),
        });
        assert!(not_found.to_string().contains("/x/adapter.toml"));

        // F4: unreadable is its own diagnostic with an existence/readability
        // remediation, NOT the "fix the section" message.
        let unreadable = map_error(RegistryError::ManifestUnreadable {
            path: "/x/adapter.toml".into(),
            detail: "permission denied".into(),
        });
        let unreadable_msg = unreadable.to_string();
        assert!(unreadable_msg.contains("Could not read"));
        assert!(unreadable_msg.contains("permission denied"));
        assert!(unreadable_msg.contains("readable"));
        assert!(
            !unreadable_msg.contains("Fix the named section"),
            "unreadable must not claim a section fix"
        );

        let invalid = map_error(RegistryError::ManifestInvalid {
            path: "/x/adapter.toml".into(),
            detail: "missing the required `[metering]` section".into(),
        });
        assert!(invalid.to_string().contains("[metering]"));

        let no_metering = map_error(RegistryError::NoMeteringSource {
            adapter: "demo".into(),
        });
        assert!(no_metering.to_string().contains("[metering]"));
        assert!(no_metering.to_string().contains("self-reported"));

        let no_caps = map_error(RegistryError::NoCapabilities {
            adapter: "demo".into(),
        });
        assert!(no_caps.to_string().contains("[capabilities]"));
    }

    #[test]
    fn adapter_arg_from_flags_resolves_and_requires_one() {
        assert_eq!(
            AdapterArg::from_flags(Some("mock".into()), None, None).unwrap(),
            AdapterArg::Kind("mock".into())
        );
        assert_eq!(
            AdapterArg::from_flags(None, Some("/x".into()), None).unwrap(),
            AdapterArg::Manifest("/x".into())
        );
        // --kind wins if both somehow arrive (clap prevents this normally).
        assert_eq!(
            AdapterArg::from_flags(Some("mock".into()), Some("/x".into()), None).unwrap(),
            AdapterArg::Kind("mock".into())
        );
        // Neither is an error.
        assert!(AdapterArg::from_flags(None, None, None).is_err());
    }

    #[test]
    fn adapter_arg_to_ref_maps_both_kinds() {
        assert_eq!(
            AdapterArg::Kind("mock".into()).to_ref(),
            AdapterRef::Native("mock".into())
        );
        assert_eq!(
            AdapterArg::Manifest("/x/dir".into()).to_ref(),
            AdapterRef::Manifest(std::path::PathBuf::from("/x/dir"))
        );
    }

    #[test]
    fn a_row_shown_differently_from_its_record_gets_a_note_and_others_do_not() {
        let mut entry = sample_fleet_entry("ghost");
        assert_eq!(recorded_state_note(&entry), None);
        entry.state = hekma_engine::LifecycleState::Failed;
        entry.recorded_state = Some(hekma_engine::LifecycleState::Running);
        let note = recorded_state_note(&entry).expect("a note");
        assert!(note.starts_with("ghost: its process is gone"), "{note}");
        assert!(note.contains("shown as failed"), "{note}");
        assert!(note.contains("still says running"), "{note}");
        assert!(note.contains("hekma agent start ghost"), "{note}");
    }

    fn sample_fleet_entry(name: &str) -> FleetEntry {
        FleetEntry {
            name: hekma_engine::InstanceName::new(name).unwrap(),
            kind: "mock".to_string(),
            state: hekma_engine::LifecycleState::Registered,
            restart_count: 0,
            restart_policy: hekma_engine::RestartPolicy::OnFailure,
            failed_cause: None,
            budget: None,
            usage: UsageView::new(
                hekma_engine::UsageTotals::zero(),
                hekma_engine::UsageTotals::zero(),
            ),
            metering_source: "self-reported".to_string(),
            acp_context_usage: None,
            usage_gap: None,
            // Story 15-2: the honest absence — a registered instance has no
            // live spawn record, so it is not supervised.
            supervision: None,
            recorded_state: None,
            breach_default_upgraded: false,
            agent_home: format!("/x/agents/{name}"),
        }
    }

    #[test]
    fn usage_entry_cells_render_the_acp_gap_and_context_figures() {
        // Story 14-3: a gapped acp entry renders the honest `—` in both cell
        // widths; the wide show cell carries the FULL tier notice inline; a
        // context figure renders in its own labeled cell (never inside the
        // billing cells); a metered/non-acp entry renders as before.
        let mut entry = sample_fleet_entry("acp-1");
        entry.kind = "acp".to_string();
        entry.usage_gap = Some(hekma_engine::UsageGapNotice::acp(false, false, true));

        // The narrow list cell: the bare honest-— token (the notice rides the
        // stderr note).
        assert_eq!(
            usage_entry_cell(&entry, DollarLabel::InHeader),
            FleetEntry::METERING_SEED_CELL
        );
        // The wide show cell: `—` + the full notice, tiers named.
        let show = usage_entry_cell_show(&entry);
        assert!(show.starts_with(FleetEntry::METERING_SEED_CELL), "{show}");
        assert!(show.contains("observed: not-configured"), "{show}");
        assert!(show.contains("sentinel: no-lines-seen"), "{show}");
        assert!(show.contains("context usage reported"), "{show}");
        // The gap note names the instance for the stderr channel.
        let note = usage_gap_note(&entry);
        assert!(note.starts_with("acp-1: "), "{note}");
        assert!(note.contains("never billed"), "{note}");

        // The context figure cell: labeled agent-reported + context-grain,
        // with the agent's own cost VERBATIM (no `$` formatting of ours).
        entry.acp_context_usage = Some(hekma_engine::AcpContextUsageView {
            used: Some(1200),
            size: Some(200_000),
            cost: Some(hekma_engine::AcpContextCostView {
                amount: "0.0034".to_string(),
                currency: "USD".to_string(),
            }),
        });
        let context = acp_context_cell(&entry);
        assert!(
            context.contains("used 1200 of 200000 context tokens"),
            "{context}"
        );
        assert!(context.contains("(agent-reported)"), "{context}");
        assert!(
            context.contains("agent-reported cost 0.0034 USD"),
            "{context}"
        );
        assert!(
            !context.contains('$'),
            "no engine-formatted dollar: {context}"
        );

        // A non-acp entry (no gap, no context figure) renders the token cell.
        let plain = sample_fleet_entry("mock-1");
        assert_eq!(
            usage_entry_cell(&plain, DollarLabel::InHeader),
            usage_cell(&plain.usage, DollarLabel::InHeader)
        );
        assert!(acp_context_cell(&plain).contains("no usage_update reported"));
    }

    #[test]
    fn gap_and_context_absence_arms_render_the_honest_empty_forms() {
        // The None arms the happy-path test above leaves unpinned: a fleet
        // WITHOUT a usage gap renders NO stderr note content (the empty string
        // — `list` skips the note line entirely), and an agent-reported
        // context figure WITHOUT an agent-reported cost renders the token
        // halves with no cost fragment — neither a placeholder nor a
        // zero-cost claim of ours.
        // No gap → no stderr note channel content.
        let plain = sample_fleet_entry("mock-2");
        assert_eq!(usage_gap_note(&plain), "");
        // A context figure with NO agent-reported cost: the token halves still
        // render, and no cost fragment appears.
        let mut entry = sample_fleet_entry("acp-2");
        entry.acp_context_usage = Some(hekma_engine::AcpContextUsageView {
            used: Some(7),
            size: Some(9),
            cost: None,
        });
        let context = acp_context_cell(&entry);
        assert!(
            context.contains("used 7 of 9 context tokens (agent-reported)"),
            "{context}"
        );
        assert!(
            !context.contains("cost"),
            "no cost fragment without an agent-reported cost: {context}"
        );
    }

    #[test]
    fn fleet_json_emits_versioned_document_with_budget_seed_and_real_usage() {
        // The `list --json` document is a versioned FleetListing whose per-entry
        // `budget` is the honest JSON null seed (never 0) while `usage` is a real
        // token-totals object (story 3-1). Pure — no engine.
        let doc = fleet_json(&FleetListing::new(vec![sample_fleet_entry("alpha")])).unwrap();
        let value: serde_json::Value = serde_json::from_str(&doc).unwrap();
        assert_eq!(
            value["schema_version"],
            serde_json::json!(FLEET_SCHEMA_VERSION)
        );
        let entry = &value["instances"][0];
        assert_eq!(entry["name"], serde_json::json!("alpha"));
        assert_eq!(entry["budget"], serde_json::Value::Null);
        // usage is a real object with zero token totals (not null).
        assert!(entry["usage"].is_object(), "{entry}");
        assert_eq!(
            entry["usage"]["cumulative_input_tokens"],
            serde_json::json!(0)
        );
        assert_eq!(entry["metering_source"], serde_json::json!("self-reported"));
        // Story 3-5: the document carries a top-level `totals` object (an all-zero
        // never-metered Fleet → zero tokens, dollars absent).
        assert!(value["totals"].is_object(), "{value}");
        assert_eq!(value["totals"]["total_input_tokens"], serde_json::json!(0));
    }

    #[test]
    fn fleet_json_on_empty_is_a_valid_empty_array() {
        // AC9: an empty Fleet serializes as a valid empty `instances` array + a
        // zero/absent-dollars `totals` (story 3-5).
        let doc = fleet_json(&FleetListing::new(vec![])).unwrap();
        let value: serde_json::Value = serde_json::from_str(&doc).unwrap();
        assert_eq!(value["instances"], serde_json::json!([]));
        assert_eq!(value["totals"]["total_output_tokens"], serde_json::json!(0));
    }

    #[test]
    fn show_json_wraps_one_entry_with_the_shared_schema_version() {
        // `show --json` is { schema_version, instance: <FleetEntry> } — the SAME
        // schema version as list --json (AD-14: one schema). `budget` is the null
        // seed; `usage` is a real token-totals object (story 3-1).
        let doc = show_json(sample_fleet_entry("web-1")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&doc).unwrap();
        assert_eq!(
            value["schema_version"],
            serde_json::json!(FLEET_SCHEMA_VERSION)
        );
        assert_eq!(value["instance"]["name"], serde_json::json!("web-1"));
        assert_eq!(value["instance"]["budget"], serde_json::Value::Null);
        assert!(value["instance"]["usage"].is_object(), "{value}");
        assert_eq!(
            value["instance"]["metering_source"],
            serde_json::json!("self-reported")
        );
    }

    #[test]
    fn serialize_error_wraps_into_an_agent_io_diagnostic() {
        // The defense-in-depth serialization-failure wrapper names what failed.
        let err = serde_json::from_str::<i32>("not-json").unwrap_err();
        let wrapped = serialize_error("Fleet", err);
        assert!(wrapped
            .to_string()
            .contains("Failed to serialize the Fleet"));
    }

    // ---- Story 3-5: the Fleet-wide total footer + the per-instance scope render ----

    /// A metered entry with the given cumulative tokens and, when `dollars` is `Some`,
    /// a derived cost + `estimated` label (a Rate); `None` = a no-Rate instance.
    fn metered_fleet_entry(
        name: &str,
        input: u64,
        output: u64,
        dollars: Option<Micros>,
    ) -> FleetEntry {
        let mut entry = sample_fleet_entry(name);
        let base = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: input,
                output_tokens: output,
                cached_tokens: Some(0),
            },
            hekma_engine::UsageTotals::zero(),
        );
        entry.usage = match dollars {
            Some(cost) => base.with_dollars(cost, Micros::ZERO, EstimateLabel::Estimated),
            None => base,
        };
        entry
    }

    #[test]
    fn fleet_footer_all_rated_shows_a_labeled_complete_total() {
        // A complete dollar total (every metered instance priced): `≈ $X.XX
        // (estimated)`, tokens summed, NO partial note.
        let totals = FleetTotals::from_entries(&[
            metered_fleet_entry("a", 1_000_000, 0, Some(Micros(3_000_000))),
            metered_fleet_entry("b", 0, 1_000_000, Some(Micros(15_000_000))),
        ]);
        let footer = fleet_total_footer(&totals);
        assert!(footer.contains("in 1000000 / out 1000000"), "{footer}");
        // $18.00 total, labeled estimated, an aggregate `≈`, no partial note.
        assert!(footer.contains("≈ $18.00 (estimated)"), "{footer}");
        assert!(!footer.contains("unpriced"), "complete total: {footer}");
    }

    #[test]
    fn fleet_footer_partial_total_says_so_with_the_estimate_label() {
        // A metered-but-unpriced instance makes the dollar total a LOWER BOUND — the
        // footer says so (AC5/SM-C3) AND keeps the estimate label (FR-23 — no unlabeled
        // dollar; the label lives here, not in a truncatable cell). With exactly ONE
        // unpriced row the note NAMES the count in the singular (AC7).
        let totals = FleetTotals::from_entries(&[
            metered_fleet_entry("rated", 1_000_000, 0, Some(Micros(3_000_000))),
            metered_fleet_entry("unpriced", 500, 0, None),
        ]);
        assert_eq!(totals.unpriced_count, 1, "one metered-unpriced row");
        let footer = fleet_total_footer(&totals);
        assert!(
            footer.contains("≈ $3.00"),
            "the lower-bound value: {footer}"
        );
        assert!(footer.contains("estimated"), "label survives: {footer}");
        // The count is NAMED, singular for one instance (AC7 nicety).
        assert!(
            footer.contains("1 instance unpriced"),
            "singular count named: {footer}"
        );
        assert!(
            !footer.contains("instances unpriced"),
            "singular, not plural, for one: {footer}"
        );
    }

    #[test]
    fn fleet_footer_partial_total_names_the_plural_count_of_unpriced_instances() {
        // TWO metered-but-unpriced instances (plus a Rate'd one that makes the total a
        // priced lower bound): the footer NAMES the exact count in the plural — "2
        // instances unpriced" — so the reader knows the basis of the lower bound (AC7).
        let totals = FleetTotals::from_entries(&[
            metered_fleet_entry("rated", 1_000_000, 0, Some(Micros(3_000_000))),
            metered_fleet_entry("unpriced-a", 500, 0, None),
            metered_fleet_entry("unpriced-b", 250, 0, None),
        ]);
        assert_eq!(totals.unpriced_count, 2, "two metered-unpriced rows");
        let footer = fleet_total_footer(&totals);
        assert!(
            footer.contains("2 instances unpriced"),
            "plural count named: {footer}"
        );
    }

    #[test]
    fn fleet_footer_no_rate_shows_tokens_and_an_honest_dash_never_zero_dollars() {
        // No instance has a Rate ⇒ the token total + an honest `—` marker, NEVER a
        // fabricated `$0.00` (AC4/AC5). The tokens still sum (zero-not-absent).
        let totals = FleetTotals::from_entries(&[
            metered_fleet_entry("a", 100, 200, None),
            metered_fleet_entry("idle", 0, 0, None),
        ]);
        let footer = fleet_total_footer(&totals);
        assert!(footer.contains("in 100 / out 200"), "{footer}");
        assert!(
            footer.contains('—'),
            "honest absent-dollars marker: {footer}"
        );
        assert!(
            !footer.contains("$0.00"),
            "never a fabricated zero: {footer}"
        );
        assert!(!footer.contains('$'), "no dollar figure at all: {footer}");
    }

    #[test]
    fn fleet_footer_empty_fleet_is_zeros_and_no_dollars() {
        // An empty Fleet: zero tokens + the honest no-dollars marker.
        let footer = fleet_total_footer(&FleetTotals::from_entries(&[]));
        assert!(footer.contains("in 0 / out 0"), "{footer}");
        assert!(footer.contains('—'), "{footer}");
    }

    #[test]
    fn usage_cell_show_surfaces_both_token_scopes_when_a_run_is_active() {
        // AC8: the wide `show` Usage cell shows BOTH scopes — cumulative AND current-Run
        // — when a Run has usage; a non-running/zero-run instance shows only cumulative
        // (no fabricated `run: in 0 / out 0`).
        let running = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 100,
                output_tokens: 250,
                cached_tokens: Some(0),
            },
            hekma_engine::UsageTotals {
                input_tokens: 40,
                output_tokens: 60,
                cached_tokens: Some(0),
            },
        );
        let shown = usage_cell_show(&running);
        assert!(shown.contains("in 100 / out 250"), "cumulative: {shown}");
        assert!(
            shown.contains("this run: in 40 / out 60"),
            "run scope: {shown}"
        );

        // No current run → cumulative only.
        let idle = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 100,
                output_tokens: 250,
                cached_tokens: Some(0),
            },
            hekma_engine::UsageTotals::zero(),
        );
        let shown = usage_cell_show(&idle);
        assert!(shown.contains("in 100 / out 250"), "{shown}");
        assert!(
            !shown.contains("this run"),
            "no fabricated run scope: {shown}"
        );
    }

    #[test]
    fn cached_tokens_render_only_when_known_and_non_zero() {
        // Story 14-6 (D8) on the human cells: the cached subset renders as
        // ` / cached N` ONLY when it is KNOWN and non-zero. A known-zero (a
        // cache miss) stays off the cell (compact), and an UNKNOWN subset (a
        // pre-v7 ledger row) stays off too — the honest absence, never a
        // fabricated `cached 0`.
        let cached = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 1200,
                output_tokens: 300,
                cached_tokens: Some(800),
            },
            hekma_engine::UsageTotals::zero(),
        );
        assert_eq!(
            usage_cell(&cached, DollarLabel::Inline),
            "in 1200 / out 300 / cached 800",
            "the known non-zero subset renders"
        );
        let zero = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 120,
                output_tokens: 340,
                cached_tokens: Some(0),
            },
            hekma_engine::UsageTotals::zero(),
        );
        assert_eq!(
            usage_cell(&zero, DollarLabel::Inline),
            "in 120 / out 340",
            "a known-zero subset stays off the cell"
        );
        let unknown = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 120,
                output_tokens: 340,
                cached_tokens: None,
            },
            hekma_engine::UsageTotals::zero(),
        );
        assert_eq!(
            usage_cell(&unknown, DollarLabel::InHeader),
            "in 120 / out 340",
            "an UNKNOWN subset is an honest absence, never cached 0"
        );
    }

    #[test]
    fn show_cell_carries_the_current_run_cached_subset() {
        // The wide `show` cell's CURRENT-RUN scope carries its own cached subset
        // the same way — known-nonzero renders, known-zero/unknown stays off.
        let running = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 100,
                output_tokens: 250,
                cached_tokens: Some(0),
            },
            hekma_engine::UsageTotals {
                input_tokens: 40,
                output_tokens: 60,
                cached_tokens: Some(25),
            },
        );
        let shown = usage_cell_show(&running);
        assert!(
            shown.contains("this run: in 40 / out 60 / cached 25"),
            "run-scope cached renders: {shown}"
        );
        assert!(
            !shown.contains("cached 0"),
            "the known-zero cumulative subset stays off: {shown}"
        );
    }

    #[test]
    fn fleet_footer_carries_the_fleet_cached_subset_when_known_nonzero() {
        // The Fleet footer's cached sum: rendered only when known and non-zero;
        // one unknown-cached row keeps the honest absence (no partial cached
        // sum masquerading as complete).
        let totals = FleetTotals::from_entries(&[
            metered_fleet_entry("a", 1000, 200, Some(Micros(3_000_000))),
            metered_fleet_entry("b", 500, 0, None),
        ]);
        // The metered_fleet_entry helper stamps known-zero subsets: no suffix.
        let footer = fleet_total_footer(&totals);
        assert!(
            !footer.contains("cached"),
            "known-zero sum stays off: {footer}"
        );
        // A real cached subset renders.
        let mut entry = metered_fleet_entry("c", 1000, 0, None);
        entry.usage.cumulative_cached_tokens = Some(800);
        let footer = fleet_total_footer(&FleetTotals::from_entries(&[entry]));
        assert!(footer.contains("in 1000 / out 0 / cached 800"), "{footer}");
        // One UNKNOWN row poisons the Fleet cached sum to the honest absence.
        let mut unknown = metered_fleet_entry("d", 10, 0, None);
        unknown.usage.cumulative_cached_tokens = None;
        let footer = fleet_total_footer(&FleetTotals::from_entries(&[unknown]));
        assert!(
            !footer.contains("cached"),
            "unknown sum stays off: {footer}"
        );
    }

    #[test]
    fn list_and_show_drive_the_engine_in_process_json_and_human() {
        // Cover the list()/show() success paths in-process (both --json and
        // human) against a real temp state dir. `open_engine()` reads
        // KTESIO_STATE_DIR; set it, seed one instance via the engine, then drive
        // each surface. They print to stdout (test noise, harmless) and must all
        // return Ok — proving the full CLI read path, not just the pure helpers.
        // Hold the shared env lock so this and the config_get driver test never
        // race on the process-global KTESIO_STATE_DIR.
        let _guard = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        // SAFETY: guarded by STATE_DIR_ENV_LOCK; set the state dir the CLI resolves.
        unsafe {
            std::env::set_var("KTESIO_STATE_DIR", tmp.path());
        }
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            engine.blocking().register("demo", "mock").unwrap();
        }
        // Human + JSON list, human + JSON show — every success path.
        list(false, false).unwrap();
        list(true, false).unwrap();
        show("demo", false).unwrap();
        show("demo", true).unwrap();
        // Empty-Fleet JSON + human paths (a different state dir, no instances).
        let empty = tempfile::TempDir::new().unwrap();
        unsafe {
            std::env::set_var("KTESIO_STATE_DIR", empty.path());
        }
        list(true, false).unwrap();
        list(false, false).unwrap();
        unsafe {
            std::env::remove_var("KTESIO_STATE_DIR");
        }
    }

    #[test]
    fn show_json_uses_single_instance_lookup() {
        // AI-15: `show --json` resolves through the single-instance facade
        // method (`Engine::fleet_entry`) — an O(1) keyed registry lookup whose
        // errors surface directly — not a scan over the whole `fleet()`. A known
        // name yields the SAME versioned document (the row `list` would emit);
        // an unknown name surfaces the ENGINE's `RegistryError::NotFound`
        // (mapped to the exit-3 diagnostic), exactly like the human path — not a
        // silent Ok and not a usage error. Drives the real engine in-process,
        // mirroring the list/show cover test above (holds the shared env lock).
        let _guard = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        // SAFETY: guarded by STATE_DIR_ENV_LOCK; set the state dir the CLI resolves.
        unsafe {
            std::env::set_var("KTESIO_STATE_DIR", tmp.path());
        }
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            engine.blocking().register("solo", "mock").unwrap();
        }
        // Known name: the full CLI --json path succeeds.
        show("solo", true).unwrap();
        // The facade method itself: one row for the known name, the engine's
        // typed NotFound for an unknown one (the exit-3 contract's source).
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            let facade = engine.blocking();
            let entry = facade.fleet_entry("solo").unwrap();
            assert_eq!(entry.name.as_str(), "solo", "one entry, the requested one");
            assert_eq!(entry.kind, "mock");
            let err = facade.fleet_entry("ghost").unwrap_err();
            assert!(
                matches!(err, RegistryError::NotFound { ref name } if name == "ghost"),
                "an unknown name must surface the engine's NotFound, got {err:?}"
            );
            // A malformed name is the registry's InvalidName (the exit-2 path),
            // NOT a synthesized NotFound — the M2 contract, now from the engine.
            let err = facade.fleet_entry("Bad Name").unwrap_err();
            assert!(
                matches!(err, RegistryError::InvalidName { .. }),
                "a malformed name must surface InvalidName, got {err:?}"
            );
        }
        unsafe {
            std::env::remove_var("KTESIO_STATE_DIR");
        }
    }

    /// Build a small effective config in-process for the config_json unit tests
    /// (a known key from the instance layer + an agent.* pass-through leaf from a
    /// weaker layer), reusing the engine's public resolver.
    fn sample_effective() -> EffectiveConfig {
        use hekma_engine::{resolve, SourceLayer};
        let layers = [
            ConfigLayer::parse(
                SourceLayer::EngineDefault,
                "<e>",
                "agent = { legacy = \"on\" }\n",
            )
            .unwrap(),
            ConfigLayer::empty(),
            ConfigLayer::parse(SourceLayer::Instance, "<i>", "model = \"gpt-4\"\n").unwrap(),
            ConfigLayer::empty(),
        ];
        resolve(layers)
    }

    #[test]
    fn config_json_emits_versioned_document_with_source_and_unvalidated_per_leaf() {
        // Story 2-3 (AC4): the pure serializer emits a versioned document with
        // { key, value, source, unvalidated } per leaf. The known `model` key is
        // instance-sourced + validated; the agent.* leaf is engine-sourced +
        // unvalidated. Values render via the ONE display path (bare strings).
        let eff = sample_effective();
        let doc = config_json(&eff, None, &std::collections::BTreeMap::new()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&doc).unwrap();
        assert_eq!(value["schema_version"], serde_json::json!(1));
        let entries = value["entries"].as_array().unwrap();

        let model = entries.iter().find(|e| e["key"] == "model").unwrap();
        assert_eq!(model["value"], serde_json::json!("gpt-4"));
        assert_eq!(model["source"], serde_json::json!("instance"));
        assert_eq!(model["unvalidated"], serde_json::json!(false));

        let legacy = entries.iter().find(|e| e["key"] == "agent.legacy").unwrap();
        assert_eq!(legacy["value"], serde_json::json!("on"));
        assert_eq!(legacy["source"], serde_json::json!("engine-default"));
        assert_eq!(legacy["unvalidated"], serde_json::json!(true));
    }

    #[test]
    fn config_json_single_key_emits_just_that_leaf() {
        // The single-key `config get <name> <key> --json` form emits exactly one
        // leaf, sourced + rendered identically to the whole-config form.
        let eff = sample_effective();
        let doc = config_json(&eff, Some("model"), &std::collections::BTreeMap::new()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&doc).unwrap();
        let entries = value["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["key"], serde_json::json!("model"));
        assert_eq!(entries[0]["source"], serde_json::json!("instance"));
    }

    #[test]
    fn config_json_value_matches_the_human_display_form() {
        // AC8: the --json value and the human value both render via the ONE display
        // path — a non-string scalar renders in the same inline form in both.
        use hekma_engine::{resolve, SourceLayer};
        let eff = resolve([
            ConfigLayer::empty(),
            ConfigLayer::empty(),
            ConfigLayer::parse(SourceLayer::Instance, "<i>", "n = 42\narr = [1, 2]\n").unwrap(),
            ConfigLayer::empty(),
        ]);
        let doc = config_json(&eff, None, &std::collections::BTreeMap::new()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&doc).unwrap();
        let entries = value["entries"].as_array().unwrap();
        let n = entries.iter().find(|e| e["key"] == "n").unwrap();
        // Same inline rendering as effective.value_display / the human table.
        assert_eq!(
            n["value"],
            serde_json::json!(eff.value_display("n").unwrap())
        );
        let arr = entries.iter().find(|e| e["key"] == "arr").unwrap();
        assert_eq!(
            arr["value"],
            serde_json::json!(eff.value_display("arr").unwrap())
        );
    }

    #[test]
    fn table_prefix_diagnostic_names_the_child_leaves_sorted_and_capped() {
        // AI-25 (story 11-4): a valueless key that IS a prefix of effective leaves
        // yields a diagnostic that NAMES the children (sorted — the engine map
        // iterates deterministically), capped at [`TABLE_PREFIX_MAX_CHILDREN`] with
        // an elision count. A key that is neither a value nor a prefix yields None
        // (the plain unknown-key diagnostic). Built through the engine's public
        // resolver, like the config_json unit tests.
        use hekma_engine::{resolve, SourceLayer};
        let resolve_instance = |toml_text: &str| {
            resolve([
                ConfigLayer::empty(),
                ConfigLayer::empty(),
                ConfigLayer::parse(SourceLayer::Instance, "<i>", toml_text).unwrap(),
                ConfigLayer::empty(),
            ])
        };

        // Full list when the family fits under the cap: the child leaf is named and
        // the remediation suggests a concrete `get`.
        let eff_budget = resolve_instance("budget = { breach_action = \"pause\" }\n");
        let message =
            table_prefix_diagnostic("demo", "budget", &eff_budget).expect("budget is a prefix");
        assert!(
            message.contains("budget.breach_action"),
            "the child leaf is named: {message}"
        );
        assert!(
            message.contains("hekma agent config get demo budget.breach_action"),
            "the remediation suggests a concrete get: {message}"
        );
        assert!(
            !message.contains('…'),
            "nothing elided under the cap: {message}"
        );

        // An INTERMEDIATE prefix (a depth-2 key over a NESTED table — the
        // `budget.tokens` table makes `budget.tokens.per_run` a leaf) takes
        // the same path (review loop 1): the leaves under `budget.tokens.`
        // are named.
        let eff_deep = resolve_instance("[budget.tokens]\nper_run = 1000\n");
        let message = table_prefix_diagnostic("demo", "budget.tokens", &eff_deep)
            .expect("budget.tokens is an intermediate prefix");
        assert!(
            message.contains("budget.tokens.per_run"),
            "the depth-2 prefix names its leaf: {message}"
        );

        // Over the cap: exactly TABLE_PREFIX_MAX_CHILDREN named, then the elision.
        let nine_agent_leaves: String = (1..=9)
            .map(|i| format!("k{i} = \"v\"\n"))
            .collect::<Vec<_>>()
            .join("");
        let eff_agent = resolve_instance(&format!("[agent]\n{nine_agent_leaves}"));
        let message =
            table_prefix_diagnostic("demo", "agent", &eff_agent).expect("agent is a prefix");
        assert!(
            message.contains("… (+1 more)"),
            "9 leaves cap at 8 named + the elision count: {message}"
        );
        // The rendered list holds EXACTLY the capped number of children (k9 is
        // elided), then the ellipsis; the trailing suggestion names only k1.
        assert!(
            message.contains(
                "agent.k1, agent.k2, agent.k3, agent.k4, agent.k5, agent.k6, \
                 agent.k7, agent.k8, … (+1 more)"
            ),
            "exactly the capped number of children named, in sorted order: {message}"
        );
        assert!(
            !message.contains("agent.k9"),
            "the ninth leaf is elided, never named: {message}"
        );

        // Not a prefix at all → the caller's plain unknown-key diagnostic.
        assert_eq!(table_prefix_diagnostic("demo", "modle", &eff_budget), None);
    }

    #[test]
    fn config_get_drives_the_engine_in_process_human_and_json() {
        // Cover the config_get() success paths in-process (human + --json, whole +
        // single-key) against a real temp state dir, mirroring the list/show cover
        // test. Prints to stdout (harmless test noise) and must all return Ok.
        // Hold the shared env lock: this test mutates KTESIO_STATE_DIR, which other
        // in-process engine-driver tests also touch.
        let _guard = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        // SAFETY: guarded by STATE_DIR_ENV_LOCK; set the state dir the CLI resolves.
        unsafe {
            std::env::set_var("KTESIO_STATE_DIR", tmp.path());
        }
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            let blocking = engine.blocking();
            blocking.register("demo", "mock").unwrap();
            blocking.set_config("demo", "model", "gpt-4").unwrap();
            blocking.set_config("demo", "agent.flag", "on").unwrap();
        }
        // Whole-config: human + JSON. Single-key: human + JSON.
        config_get("demo", None, false, false).unwrap();
        config_get("demo", None, true, false).unwrap();
        config_get("demo", Some("model"), false, false).unwrap();
        config_get("demo", Some("model"), true, false).unwrap();
        // A not-set key is a non-zero (Err) diagnostic in both modes.
        assert!(config_get("demo", Some("missing"), false, false).is_err());
        assert!(config_get("demo", Some("missing"), true, false).is_err());
        unsafe {
            std::env::remove_var("KTESIO_STATE_DIR");
        }
    }

    #[test]
    fn config_get_reveal_overlays_resolved_cleartext_in_process() {
        // Story 2-4 (AC-C): cover the `--reveal` paths in-process — the reveal
        // overlay (`leaf_display`, `config_json` + `render_effective_config` with a
        // non-empty overlay) and the `leaf_display` fallback. Sets a secret env var
        // so the engine resolves it. Holds the shared env lock (mutates
        // KTESIO_STATE_DIR + the secret env var).
        let _guard = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let sentinel = "s3cr3t-inproc-reveal";
        let secret_key = "KTESIO_INPROC_REVEAL_KEY";
        // SAFETY: guarded by STATE_DIR_ENV_LOCK.
        unsafe {
            std::env::set_var("KTESIO_STATE_DIR", tmp.path());
            std::env::set_var(secret_key, sentinel);
        }
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            let blocking = engine.blocking();
            blocking.register("sec", "mock").unwrap();
            blocking
                .set_config("sec", "model", &format!("secret:{secret_key}"))
                .unwrap();
            blocking
                .set_config("sec", "agent.plain", "visible")
                .unwrap();

            // reveal_secrets returns the resolved cleartext for the secret leaf only.
            let revealed = blocking
                .reveal_secrets("sec", hekma_engine::ConfigLayer::empty())
                .unwrap();
            assert_eq!(revealed.get("model").map(String::as_str), Some(sentinel));
            assert!(!revealed.contains_key("agent.plain"), "only secret leaves");
        }
        // The reveal render paths run without error (whole + single-key, human +
        // JSON), and the default (masked) paths too.
        config_get("sec", None, true, true).unwrap(); // --json --reveal (whole)
        config_get("sec", None, false, true).unwrap(); // human --reveal (whole)
        config_get("sec", Some("model"), true, true).unwrap(); // single-key reveal
        config_get("sec", Some("model"), false, true).unwrap(); // single-key human reveal
        config_get("sec", None, true, false).unwrap(); // default masked --json

        // leaf_display: revealed overlay wins; absent key falls back to display().
        let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
        let eff = engine
            .blocking()
            .effective_config("sec", hekma_engine::ConfigLayer::empty())
            .unwrap();
        let mut overlay = std::collections::BTreeMap::new();
        overlay.insert("model".to_string(), sentinel.to_string());
        assert_eq!(leaf_display(&eff, "model", &overlay), sentinel);
        // A non-overlaid secret leaf falls back to the masked display().
        assert_eq!(
            leaf_display(&eff, "model", &std::collections::BTreeMap::new()),
            hekma_engine::SECRET_MASK
        );

        unsafe {
            std::env::remove_var("KTESIO_STATE_DIR");
            std::env::remove_var(secret_key);
        }
    }

    #[test]
    fn render_capabilities_handles_empty_and_nonempty() {
        use hekma_engine::{Capability, OsId, SupportLevel};
        // Empty projection: prints the "none declared" info line without panic.
        let empty = EffectiveCapabilities {
            os: OsId::current(),
            entries: vec![],
        };
        render_capabilities("demo", &empty);

        // Non-empty: renders a table without panic.
        let full = EffectiveCapabilities {
            os: OsId::current(),
            entries: vec![
                (Capability::Pause, SupportLevel::Guaranteed),
                (Capability::Interaction, SupportLevel::BestEffort),
            ],
        };
        render_capabilities("demo", &full);
    }

    // ---- `budget_cell`: the FR-23 / AD-8 budget rendering contract ----

    #[test]
    fn usage_cell_keeps_the_estimate_label_out_of_the_truncatable_list_cell() {
        // AI-45 (story 11-4): the Usage column gets the SAME FR-23/AD-8 treatment
        // the Budget column already has. The narrow `list` Usage column truncates
        // with `…`, so it renders the derived dollar BARE (the estimate qualifier
        // lives in the column header); the wide `show` cell keeps the inline label.
        // Asserting both forms together is the contract test: dropping the header
        // qualifier ([`USAGE_LIST_HEADER`]) OR leaking the label into the InHeader
        // cell (where truncation could strip it) both fail.
        let usage = UsageView::new(
            hekma_engine::UsageTotals {
                input_tokens: 120,
                output_tokens: 340,
                cached_tokens: Some(0),
            },
            hekma_engine::UsageTotals::zero(),
        )
        .with_dollars(Micros(300_000), Micros::ZERO, EstimateLabel::Estimated);

        assert_eq!(
            usage_cell(&usage, DollarLabel::Inline),
            "in 120 / out 340 · $0.30 (estimated)"
        );
        assert_eq!(
            usage_cell(&usage, DollarLabel::InHeader),
            "in 120 / out 340 · $0.30"
        );
        // …and the qualifier the InHeader cell omits really is carried by the
        // header that surface uses, so it is displaced, never lost.
        assert!(USAGE_LIST_HEADER.contains("est. $"), "{USAGE_LIST_HEADER}");
    }

    // ---- Log streaming: broken-pipe discipline + the follow exit note ----

    #[test]
    fn a_broken_stdout_pipe_stops_cleanly_while_a_real_io_failure_still_diagnoses() {
        // Fix-pass M1 contract: `hekma agent logs --json | head -5` must exit 0. Rust
        // ignores SIGPIPE and `println!` PANICS on a write error, which produced
        // exit 101 — a code outside the FROZEN table in docs/commands.md. The
        // BrokenPipe arm is what keeps that promise, and it must NOT swallow other
        // write failures (a full disk when stdout is redirected to a file is a
        // real error the user needs to see), so both halves are asserted here.
        use crate::exit_code::{classify, ExitCode};

        let closed = classify_stdout_write(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "consumer went away",
        ))
        .expect("a closed consumer is a clean stop, not an error");
        assert_eq!(closed, EmitOutcome::PipeClosed);

        let failed = classify_stdout_write(std::io::Error::new(
            std::io::ErrorKind::StorageFull,
            "no space left on device",
        ))
        .expect_err("a genuine write failure must stay an error");
        assert!(
            failed.downcast_ref::<AgentIo>().is_some(),
            "a real stdout write failure must surface as AgentIo: {failed}"
        );
        assert!(failed.to_string().contains("no space left on device"));
        assert_eq!(classify(failed.as_ref()), ExitCode::General);
    }

    #[test]
    fn the_follow_exit_note_tells_a_paused_instance_apart_from_a_terminal_one() {
        // AC-C: `--follow` ends with a NOTE, never an error, when the instance is
        // not running — but the two cases mean different things to the reader. A
        // paused instance can still produce output later, so its note must point at
        // resuming; every terminal state must say the stream is over. Collapsing
        // the two would tell a user watching a paused agent that nothing more will
        // ever arrive, which is false.
        let paused = follow_exit_note("demo", LifecycleState::Paused);
        assert_eq!(
            paused,
            "Agent Instance 'demo' is paused; no further output until it is resumed."
        );

        for terminal in [
            LifecycleState::Stopped,
            LifecycleState::Failed,
            LifecycleState::Registered,
        ] {
            let note = follow_exit_note("demo", terminal);
            assert_eq!(
                note,
                format!("Agent Instance 'demo' is {terminal}; no further output will arrive.")
            );
            assert!(
                note.contains("no further output will arrive"),
                "{terminal}: {note}"
            );
        }
    }

    // ---- The remaining mapper arms (the "middle link" of the exit-code chain) ----

    #[test]
    fn config_error_mapper_arms_preserve_their_documented_exit_codes() {
        // The `map_config_error` half of the seam that
        // `every_engine_error_mapper_arm_preserves_its_documented_exit_code`
        // closes for `map_engine_error`: nothing pinned that a config-surface
        // condition PRODUCES the diagnostic its exit code is documented against.
        // A bad name is a USAGE error (2) — scripts branch on it to tell "you
        // typed it wrong" from "it isn't there" — while a store failure is a
        // general/internal error (1). Retargeting either arm changes an asserted
        // number here.
        use crate::exit_code::{classify, ExitCode};

        let invalid = map_config_error(ConfigError::InvalidName {
            name: "Bad Name".to_string(),
            reason: "must not contain spaces".to_string(),
        });
        assert_eq!(classify(invalid.as_ref()), ExitCode::Usage);
        assert!(invalid.to_string().contains("Bad Name"));
        // The remediation must state the rule, not just that it was broken.
        assert!(invalid.to_string().contains("^[a-z0-9][a-z0-9_-]*$"));

        let store = map_config_error(ConfigError::Store {
            name: "demo".to_string(),
            detail: "database is locked".to_string(),
        });
        assert_eq!(classify(store.as_ref()), ExitCode::General);
        assert!(
            store.downcast_ref::<AgentStore>().is_some(),
            "a store failure must surface as AgentStore: {store}"
        );
        assert!(store.to_string().contains("database is locked"));

        // A malformed config layer (AC8) names the layer + source path + the
        // underlying detail so the operator can point at the exact file to
        // fix, and classifies as a general error (1) — a broken file is not
        // the user's command line's fault.
        let malformed = map_config_error(ConfigError::MalformedLayer {
            layer: hekma_engine::SourceLayer::Instance,
            path: "/x/agents/demo/config.toml".to_string(),
            detail: "expected `=`".to_string(),
        });
        assert_eq!(classify(malformed.as_ref()), ExitCode::General);
        assert!(
            malformed.downcast_ref::<AgentConfig>().is_some(),
            "a malformed layer must surface as AgentConfig: {malformed}"
        );
        let text = malformed.to_string();
        assert!(
            text.contains("config layer at '/x/agents/demo/config.toml'"),
            "the diagnostic must name the layer and its path: {text}"
        );
        assert!(text.contains("expected `=`"), "{text}");
        assert!(
            text.contains("Fix the TOML"),
            "the remediation must state what to do: {text}"
        );
    }

    #[test]
    fn a_failed_secret_reveal_diagnoses_without_leaking_the_secret_value() {
        // FR-14 (story 2-4, AC-C/AC11): `config get --reveal` re-resolves secrets
        // LIVE, and a resolution failure is a stderr diagnostic — never a crash and
        // never a leak. The engine's detail is contracted to name the NAME and the
        // resolvers tried but no value; `hekma` appends the remediation. This test
        // pins the leak half explicitly: a value that happened to be in scope must
        // not appear in the rendered diagnostic, and the message must tell the user
        // the two places a secret can come from.
        let mapped = map_config_error(ConfigError::SecretReveal {
            detail: "secret 'OPENAI_API_KEY' not found (tried: environment, secrets file)"
                .to_string(),
        });

        let rendered = mapped.to_string();
        assert!(rendered.contains("OPENAI_API_KEY"), "{rendered}");
        assert!(
            !rendered.contains("sk-live-"),
            "a reveal failure must never echo a secret value: {rendered}"
        );
        // Both documented resolvers are named, so the user knows where to put it.
        assert!(rendered.contains("environment variable"), "{rendered}");
        assert!(rendered.contains("secrets file"), "{rendered}");
        assert!(rendered.contains("--reveal"), "{rendered}");
    }

    #[test]
    fn a_snapshot_write_failure_names_the_path_and_says_nothing_started() {
        // NFR-1: an I/O diagnostic must name WHAT failed, WHERE, and what to do.
        // The effective-config snapshot is written on the way into `start`, so a
        // failure leaves the instance in its prior state — the message must say so
        // ("start it again"), otherwise a user cannot tell whether a half-started
        // instance is now running. Both mappers raise this condition, so both are
        // pinned.
        use crate::exit_code::{classify, ExitCode};

        for mapped in [
            map_error(RegistryError::SnapshotWrite {
                name: "demo".to_string(),
                path: "/x/agents/demo/config.snapshot.toml".to_string(),
                detail: "permission denied".to_string(),
            }),
            map_engine_error(EngineError::Snapshot {
                name: "demo".to_string(),
                path: "/x/agents/demo/config.snapshot.toml".to_string(),
                detail: "permission denied".to_string(),
            }),
        ] {
            let rendered = mapped.to_string();
            assert!(rendered.contains("demo"), "{rendered}");
            assert!(
                rendered.contains("/x/agents/demo/config.snapshot.toml"),
                "{rendered}"
            );
            assert!(rendered.contains("permission denied"), "{rendered}");
            assert!(rendered.contains("start it again"), "{rendered}");
            assert!(
                mapped.downcast_ref::<AgentIo>().is_some(),
                "a snapshot write failure must surface as AgentIo: {rendered}"
            );
            assert_eq!(classify(mapped.as_ref()), ExitCode::General);
        }
    }

    #[test]
    fn the_remaining_engine_error_arms_map_to_their_documented_diagnostic_types() {
        // Completes `every_engine_error_mapper_arm_preserves_its_documented_exit_code`
        // over the arms it left out. These all classify as `1` today, so the exit
        // code alone would NOT catch a severed arm (the catch-all also returns 1) —
        // the DIAGNOSTIC TYPE is therefore the assertion that bites. The type is
        // the contract surface: `exit_code.rs`'s frozen table is written in terms
        // of these diagnostics, so re-pointing an arm at a different one silently
        // moves that condition to a different row of the table (and, the moment any
        // of them is given a non-1 code, to a different exit status).
        use crate::exit_code::{classify, ExitCode};

        let unresolved = map_engine_error(EngineError::AdapterUnresolved {
            name: "demo".to_string(),
            detail: "no adapter registered for kind 'ghost'".to_string(),
        });
        assert!(
            unresolved.downcast_ref::<AgentLaunchFailed>().is_some(),
            "an unresolved adapter is a LAUNCH failure: {unresolved}"
        );
        assert!(unresolved.to_string().contains("ghost"));

        let log = map_engine_error(EngineError::Log {
            name: "demo".to_string(),
            path: "/x/agents/demo/agent.log".to_string(),
            detail: "no space left on device".to_string(),
        });
        assert!(log.downcast_ref::<AgentIo>().is_some(), "{log}");
        assert!(log.to_string().contains("/x/agents/demo/agent.log"));
        assert!(log.to_string().contains("disk space"));

        // NFR-6: the metering detail is traffic-free, and the arm promises the
        // start was a no-op so the user knows nothing was half-applied.
        let metering = map_engine_error(EngineError::ObservedMetering {
            name: "demo".to_string(),
            detail: "could not bind the loopback listener".to_string(),
        });
        assert!(
            metering.downcast_ref::<AgentConfig>().is_some(),
            "{metering}"
        );
        assert!(metering.to_string().contains("Nothing was changed"));

        // A refusal whose detail already ends in a full stop (the could-not-pin
        // one does) must not print two before "Nothing was changed".
        let custody = map_engine_error(EngineError::Custody {
            name: "demo".to_string(),
            detail: "Hekma could not pin where this provider key may be sent. Declare its \
                     origins beside the key in the secrets file, for example [custody.OPENAI] \
                     with origins = [\"https://api.example-vendor.com\"]."
                .to_string(),
        });
        let text = custody.to_string();
        assert!(
            text.contains("could not pin where this provider key"),
            "{text}"
        );
        assert!(!text.contains(".."), "{text}");
        assert!(
            text.contains("origins = [\"https://api.example-vendor.com\"]. Nothing was changed."),
            "{text}"
        );
        assert_eq!(without_final_stop("a detail."), "a detail");
        assert_eq!(without_final_stop("a detail"), "a detail");

        let backend = map_engine_error(EngineError::Backend {
            name: "demo".to_string(),
            source: hekma_engine::ports::BackendError::Spawn {
                exec: "/usr/bin/ghost".to_string(),
                detail: "No such file or directory".to_string(),
            },
        });
        assert!(backend.downcast_ref::<AgentIo>().is_some(), "{backend}");
        assert!(backend.to_string().contains("/usr/bin/ghost"));

        let store = map_engine_error(EngineError::Store(
            hekma_engine::ports::StoreError::CorruptRow {
                name: "demo".to_string(),
                detail: "unrecognized lifecycle state 'quantum'".to_string(),
            },
        ));
        assert!(store.downcast_ref::<AgentStore>().is_some(), "{store}");
        assert!(store.to_string().contains("quantum"));

        for mapped in [unresolved, log, metering, backend, store] {
            assert_eq!(classify(mapped.as_ref()), ExitCode::General);
        }
    }

    // ---- story 18-4 arms: the declared lifecycle command + the drain bound ----

    #[test]
    fn pause_command_failed_maps_to_the_lifecycle_not_applied_error() {
        // The adapter's declared pause/resume command failing (nonzero exit,
        // spawn failure, or bound overrun) surfaces the typed remediation:
        // the instance, the direction, the rendered command line (exec +
        // args only — never the environment, NFR-6) and the manifest fix.
        let err = map_engine_error(EngineError::PauseCommandFailed {
            name: "greeter".to_string(),
            direction: "pause".to_string(),
            command: "bin/pause.sh --confirm".to_string(),
            detail: "exited 2".to_string(),
        });
        assert!(
            err.downcast_ref::<crate::error::AgentPauseCommandFailed>()
                .is_some(),
            "{err}"
        );
        let msg = err.to_string();
        assert!(msg.contains("the pause command for Agent Instance 'greeter' failed"));
        assert!(msg.contains("lifecycle change was NOT applied"));
        assert!(msg.contains("exited 2"));
        assert!(msg.contains("(command: bin/pause.sh --confirm)"));
        assert!(msg.contains(
            "Fix the command in the adapter's manifest and retry: hekma agent show greeter"
        ));
    }

    #[test]
    fn drain_bound_invalid_maps_to_the_usage_class_error() {
        // A programmatically invalid drain bound (the CLI's clap range
        // refuses it at parse time, so this arm fires for engine/API
        // callers) maps to the usage-class message naming the rejected
        // value and the adapter-contract range.
        use crate::exit_code::{classify, ExitCode};
        let err = map_engine_error(EngineError::DrainBoundInvalid { bound_ms: 0 });
        assert!(
            err.downcast_ref::<crate::error::AgentDrainBoundInvalid>()
                .is_some(),
            "{err}"
        );
        let msg = err.to_string();
        assert!(msg.contains("invalid drain bound 0ms"));
        assert!(msg.contains("between 1 and 600000"));
        assert_eq!(
            classify(err.as_ref()),
            ExitCode::Usage,
            "the value, not the environment, is at fault — usage class per the arm's contract"
        );
    }

    // ---- governance-vectors (story 19-1) ----

    #[test]
    fn governance_vectors_summary_names_the_pin_facts() {
        let summary = governance_vectors_summary(
            hekma_engine::governance_vectors_json(),
            &hekma_engine::governance_vectors_checksum(),
        )
        .expect("the embedded artifact parses");
        // The pin a Host declares against: version + checksum + case count.
        assert!(
            summary.contains(hekma_engine::GOVERNANCE_VECTORS_VERSION),
            "the summary names the vectors version: {summary}"
        );
        assert!(
            summary.contains(&hekma_engine::governance_vectors_checksum()),
            "the summary carries the sha256: {summary}"
        );
        assert!(
            summary.contains(hekma_engine::GOVERNANCE_VECTORS_ARTIFACT_PATH),
            "the summary names the artifact path: {summary}"
        );
        assert!(
            summary.contains("20 decision")
                && summary.contains("11 derivation")
                && summary.contains("5 fence"),
            "the summary gives the case mix: {summary}"
        );
        assert!(
            summary.ends_with('\n'),
            "the summary is newline-terminated: {summary}"
        );
    }

    #[test]
    fn governance_vectors_summary_is_an_honest_error_when_the_document_is_wrong() {
        // A corrupt OR schema-mismatched embed must NOT print a fabricated
        // summary — an honest error naming the defect (surfaced, not silent;
        // 19-1 review round 1: the typed parse pins all three shapes).
        let corrupt = governance_vectors_summary("{\"cases\": [", "deadbeef")
            .expect_err("a corrupt document is an error");
        assert!(
            corrupt.to_string().contains("does not match its schema"),
            "the error names the schema mismatch: {corrupt}"
        );
        // A parseable-but-WRONG document (schema_version is a string) errors —
        // never a "schema v0" fabrication.
        let wrong_typed = governance_vectors_summary(
            "{\"artifact\": \"hekma-governance-vectors\", \"schema_version\": \"1\", \
             \"vectors_version\": \"1.0.0\", \
             \"provenance\": {\"generated_from\": []}, \"cases\": []}",
            "deadbeef",
        )
        .expect_err("a wrong-typed field is an error");
        assert!(
            wrong_typed
                .to_string()
                .contains("does not match its schema"),
            "the wrong-typed document is an honest error: {wrong_typed}"
        );
        // A document MISSING a required field errors — never "(missing)"
        // placeholders.
        let missing =
            governance_vectors_summary("{\"artifact\": \"hekma-governance-vectors\"}", "deadbeef")
                .expect_err("a missing field is an error");
        assert!(
            missing.to_string().contains("does not match its schema"),
            "the missing-field document is an honest error: {missing}"
        );
    }

    #[test]
    fn a_broken_governance_stdout_pipe_stops_cleanly_while_a_real_io_failure_still_diagnoses() {
        // THE EPIPE PIN (19-1 review round 1, the log path's fix-pass-M1
        // parity): `hekma agent governance-vectors --json | head` must exit 0
        // — the BrokenPipe arm keeps that promise — and it must NOT swallow
        // other write failures (a full disk when stdout is redirected to a
        // file is a real error), so both halves are asserted here.
        use crate::exit_code::{classify, ExitCode};

        classify_governance_stdout_write(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "consumer went away",
        ))
        .expect("a closed consumer is a clean stop, not an error");

        let failed = classify_governance_stdout_write(std::io::Error::new(
            std::io::ErrorKind::StorageFull,
            "no space left on device",
        ))
        .expect_err("a genuine write failure must stay an error");
        assert!(
            failed.downcast_ref::<AgentIo>().is_some(),
            "a real stdout write failure must surface as AgentIo: {failed}"
        );
        assert!(failed.to_string().contains("no space left on device"));
        assert_eq!(classify(failed.as_ref()), ExitCode::General);
    }

    #[test]
    fn governance_vectors_handler_runs_both_paths_in_process() {
        // The handler is I/O-free beyond stdout: both paths succeed in-process
        // (the human summary + the verbatim `--json` dump, captured by the
        // test runner). Byte fidelity of the `--json` path is pinned by the
        // real-binary e2e test (`tests/governance_cli.rs`); here the artifact
        // contract itself is pinned against the committed file. SIBLING-CHECKOUT
        // skip-guard (19-1 review round 1, the smokes' noted-skip posture):
        // the committed artifact lives across the crate boundary and is absent
        // when the published `hekma` crate is tested standalone.
        let committed_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../hekma-engine/governance/vectors-v1.json");
        if !committed_path.exists() {
            hekma_conformance::note_uncaptured(
                "note: governance-vectors in-process pin skipped: the committed engine \
                 artifact is not in this checkout (the hekma crate is tested standalone)",
            );
            return;
        }
        governance_vectors(false).expect("the human path succeeds");
        governance_vectors(true).expect("the json path succeeds");
        let embedded = hekma_engine::governance_vectors_json();
        let committed =
            std::fs::read_to_string(&committed_path).expect("the committed artifact reads");
        assert_eq!(
            embedded, committed,
            "the embedded bytes are the committed artifact, byte for byte"
        );
        assert!(
            embedded.ends_with("}\n") && !embedded.ends_with("\n\n"),
            "exactly one trailing newline"
        );
    }

    #[test]
    fn logs_follow_runs_in_process_through_the_final_drain_with_a_garbage_backlog_env() {
        // Cover the follow loop in-process (the subprocess legs' coverage
        // depends on exec-following; this one is tracked for certain):
        // a stopped instance with a written log, a GARBAGE
        // HEKMA_LOGS_BACKLOG_LINES value (the env resolution's fallback
        // note fires before the loop), the first-poll status check that
        // enters the bounded final drain, and the clean follow exit — the
        // whole `logs(name, follow=true, _)` path returning Ok.
        let _guard = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        // SAFETY: guarded by STATE_DIR_ENV_LOCK; set the state dir the CLI resolves.
        unsafe {
            std::env::set_var("KTESIO_STATE_DIR", tmp.path());
        }
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("fake", &["--linger-ms", "3000"])
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            let facade = engine.blocking();
            facade
                .register_with_adapter(
                    "logsy",
                    &AdapterRef::Manifest(manifest.path().to_path_buf()),
                )
                .unwrap();
            let started = facade.start("logsy").unwrap();
            assert_eq!(started.state, LifecycleState::Running);
            // A clean stop commits the log and the terminal row BEFORE the
            // follow starts, so the follow's FIRST status check enters the
            // bounded final drain — deterministically, no exit race.
            facade
                .stop("logsy", Some(std::time::Duration::from_secs(5)))
                .unwrap();
        }
        // SAFETY: guarded by STATE_DIR_ENV_LOCK; the follow reads this env
        // only at its backlog prime, and it is removed before the guard
        // releases (no subprocess leg can inherit the garbage value).
        unsafe {
            std::env::set_var("HEKMA_LOGS_BACKLOG_LINES", "not-a-number");
        }
        let followed = logs("logsy", LogsArgs::follow());
        unsafe {
            std::env::remove_var("HEKMA_LOGS_BACKLOG_LINES");
            std::env::remove_var("KTESIO_STATE_DIR");
        }
        followed.expect("the follow must end cleanly on the stopped instance");
    }

    // ---- Story 21-4: the routed-write helpers ----

    #[test]
    fn a_relative_manifest_is_made_absolute_and_mapped_back_in_diagnostics() {
        let absolute = absolute_manifest("rel/agent").unwrap();
        assert!(absolute.is_absolute());
        assert!(absolute.ends_with("rel/agent"));
        let already = std::env::temp_dir().join("x");
        assert_eq!(
            absolute_manifest(already.to_str().unwrap()).unwrap(),
            already
        );

        let shown = absolute.to_string_lossy().into_owned();
        let back = |err| relativize_manifest_error(err, &shown, "rel/agent");
        match back(RegistryError::ManifestNotFound {
            path: format!("{shown}/adapter.toml"),
        }) {
            RegistryError::ManifestNotFound { path } => assert_eq!(path, "rel/agent/adapter.toml"),
            other => panic!("{other:?}"),
        }
        for err in [
            RegistryError::ManifestUnreadable {
                path: shown.clone(),
                detail: format!("{shown} is a directory"),
            },
            RegistryError::ManifestInvalid {
                path: shown.clone(),
                detail: "bad".into(),
            },
            RegistryError::ContractIncompatible {
                path: shown.clone(),
                detail: "v2".into(),
            },
        ] {
            let mapped = back(err).to_string();
            assert!(mapped.contains("rel/agent"), "{mapped}");
            assert!(!mapped.contains(&shown), "{mapped}");
        }
        // Other variants and an already-absolute path pass through.
        assert!(matches!(
            back(RegistryError::DuplicateName { name: "a".into() }),
            RegistryError::DuplicateName { .. }
        ));
        assert!(matches!(
            relativize_manifest_error(
                RegistryError::ManifestNotFound { path: "/a".into() },
                "/a",
                "/a"
            ),
            RegistryError::ManifestNotFound { path } if path == "/a"
        ));
    }

    // Cites int-j3vt2e#ac3
    #[test]
    fn a_parked_refusal_keeps_the_exit_class_and_says_what_parks_the_calls() {
        use crate::exit_code::{classify, ExitCode};
        let refusal = || {
            EngineError::InvalidTransition(hekma_engine::LifecycleError::InvalidTransition {
                from: hekma_engine::LifecycleState::Running,
                command: hekma_engine::LifecycleCommand::Resume,
            })
        };
        let told = RoutedError::Call(CallError::EngineParked(Box::new((
            refusal(),
            "calls stay parked".into(),
        ))))
        .into_diagnostic();
        assert_eq!(classify(told.as_ref()), ExitCode::InvalidState);
        assert_eq!(
            told.to_string(),
            "cannot resume an Agent Instance while it is 'running'; calls stay parked. Check \
             the instance's current state with: hekma agent list"
        );
        let plain = map_engine_error(refusal());
        assert!(!plain.to_string().contains("parked"), "{plain}");
        // A sentence beside any other refusal changes nothing.
        let other = map_engine_error_parked(EngineError::NotFound { name: "w".into() }, Some("x"));
        assert_eq!(classify(other.as_ref()), ExitCode::NotFound);
    }

    #[test]
    fn a_routed_failure_renders_through_the_same_mappers_and_exit_codes() {
        use crate::exit_code::{classify, ExitCode};
        let code = |err: RoutedError| classify(err.into_diagnostic().as_ref());
        assert_eq!(
            code(RoutedError::Call(CallError::Engine(
                EngineError::NotFound { name: "w".into() }
            ))),
            ExitCode::NotFound
        );
        assert_eq!(
            code(RoutedError::Call(CallError::Registry(
                RegistryError::DuplicateName { name: "w".into() }
            ))),
            ExitCode::Usage
        );
        assert_eq!(
            code(RoutedError::Call(CallError::Config(
                ConfigError::NotFound { name: "w".into() }
            ))),
            ExitCode::NotFound
        );
        for host_failure in [
            CallError::Refused("bad body".into()),
            CallError::Unavailable("gone".into()),
            CallError::NotSent("refused".into()),
        ] {
            assert_eq!(
                code(RoutedError::Call(host_failure)),
                ExitCode::General,
                "a host-level failure is exit 1"
            );
        }
        let ready: Box<dyn std::error::Error> = AgentIo {
            message: "x".into(),
            ..Default::default()
        }
        .into();
        assert_eq!(code(RoutedError::Diagnostic(ready)), ExitCode::General);
    }

    #[test]
    fn a_routed_answer_yields_its_fleet_row_or_a_named_diagnostic() {
        let entry = FleetEntry {
            name: hekma_engine::InstanceName::new("w").unwrap(),
            kind: "mock".into(),
            state: LifecycleState::Running,
            restart_count: 0,
            restart_policy: Default::default(),
            failed_cause: None,
            budget: None,
            usage: UsageView::new(Default::default(), Default::default()),
            metering_source: "self-reported".into(),
            acp_context_usage: None,
            usage_gap: None,
            supervision: None,
            recorded_state: None,
            breach_default_upgraded: false,
            agent_home: "/h".into(),
        };
        let routed = Routed {
            value: Some(serde_json::json!({
                "schema_version": FLEET_SCHEMA_VERSION,
                "instance": serde_json::to_value(&entry).unwrap(),
            })),
            host_pid: 9,
        };
        assert_eq!(routed.instance_or_err("w").unwrap(), entry);
        let empty = Routed {
            value: None,
            host_pid: 9,
        };
        let err = empty.instance_or_err("w").unwrap_err();
        assert!(err.to_string().contains("pid 9"), "{err}");
        assert!(err.downcast_ref::<AgentIo>().is_some());
    }

    #[test]
    fn an_unreported_context_window_renders_as_unknown() {
        let mut entry = sample_fleet_entry("acp-3");
        entry.acp_context_usage = Some(hekma_engine::AcpContextUsageView {
            used: None,
            size: None,
            cost: None,
        });
        assert_eq!(
            acp_context_cell(&entry),
            "used unknown of unknown context tokens (agent-reported)"
        );
    }

    #[test]
    fn the_open_time_guards_map_to_their_exit_one_diagnostics() {
        use crate::exit_code::{classify, ExitCode};
        let guard = map_error(RegistryError::ServeOptionsOpenTimeOnly {
            detail: "serve options apply once".to_string(),
        });
        assert!(guard.downcast_ref::<AgentConfig>().is_some(), "{guard}");
        assert!(
            guard.to_string().starts_with("serve options apply once."),
            "{guard}"
        );
        assert!(guard.to_string().contains("please report it"), "{guard}");
        assert_eq!(classify(guard.as_ref()), ExitCode::General);
        let outbox = map_error(RegistryError::OutboxOpenRefused {
            detail: "the outbox journal is unreadable".to_string(),
        });
        assert!(outbox.downcast_ref::<AgentIo>().is_some(), "{outbox}");
        assert_eq!(
            outbox.to_string(),
            "the outbox journal is unreadable. Nothing was started or changed."
        );
        assert_eq!(classify(outbox.as_ref()), ExitCode::General);
    }

    // ---- Routed writes against a scripted local Service Host ----

    /// `KTESIO_STATE_DIR` pointed at one directory for one test, cleared on
    /// drop (a failed assertion included). Hold `STATE_DIR_ENV_LOCK` while
    /// it lives.
    struct StateDirEnv;

    impl StateDirEnv {
        fn set(dir: &std::path::Path) -> Self {
            // SAFETY: the caller holds STATE_DIR_ENV_LOCK.
            unsafe {
                std::env::set_var("KTESIO_STATE_DIR", dir);
            }
            StateDirEnv
        }
    }

    impl Drop for StateDirEnv {
        fn drop(&mut self) {
            // SAFETY: the caller holds STATE_DIR_ENV_LOCK.
            unsafe {
                std::env::remove_var("KTESIO_STATE_DIR");
            }
        }
    }

    type HostScript = dyn Fn(&str, &str, &str) -> (u16, String) + Send + Sync;

    /// A scripted loopback Service Host: `GET /v0/version` answers as the
    /// Control API, every other request gets the `(status, body)` the
    /// script picks from its method, path and body. Runs until the test
    /// process exits.
    fn scripted_host(script: Box<HostScript>) -> std::net::SocketAddr {
        use std::io::{BufRead, BufReader, Read, Write};
        let script: std::sync::Arc<HostScript> = std::sync::Arc::from(script);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let script = std::sync::Arc::clone(&script);
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut request_line = String::new();
                    let _ = reader.read_line(&mut request_line);
                    let mut length = 0usize;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some(value) =
                            line.to_ascii_lowercase().strip_prefix("content-length:")
                        {
                            length = value.trim().parse().unwrap_or(0);
                        }
                    }
                    let mut body = vec![0u8; length];
                    let _ = reader.read_exact(&mut body);
                    let body = String::from_utf8_lossy(&body).into_owned();
                    let mut parts = request_line.split_whitespace();
                    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                    let (status, answer) = if (method, path) == ("GET", "/v0/version") {
                        (200, r#"{"api":"hekma-control-api"}"#.to_string())
                    } else {
                        script(method, path, &body)
                    };
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                        answer.len()
                    );
                });
            }
        });
        addr
    }

    /// Publish `addr` as the current state root's Service Host, from this
    /// build.
    fn publish_host(addr: std::net::SocketAddr) {
        publish_host_from(addr, env!("CARGO_PKG_VERSION"));
    }

    /// Publish `addr` as the current state root's Service Host, from the
    /// hekma build `version`.
    fn publish_host_from(addr: std::net::SocketAddr, version: &str) {
        let root = state_root().unwrap();
        hekma_host::write_discovery(
            &root,
            &hekma_host::Discovery {
                schema_version: hekma_host::DISCOVERY_SCHEMA_VERSION,
                pid: 4242,
                addr,
                token: "ab".repeat(32),
                hekma_version: version.to_string(),
                autostarted: true,
                metering_proxy_url: None,
                metering_proxy_public_url: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn a_memory_attach_the_local_state_cannot_read_back_names_the_persisted_attach() {
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            engine.blocking().register("bare", "mock").unwrap();
        }
        let dir = tmp.path().join("agents/bare/memory");
        let answer = json!({ "dir": dir.to_str().unwrap() }).to_string();
        publish_host(scripted_host(Box::new(move |method, path, _| {
            assert_eq!(method, "PUT", "{path}");
            (200, answer.clone())
        })));
        // The host says it attached, but the local read finds no backing.
        let err = memory_attach("bare", "filesystem", true).unwrap_err();
        assert!(err.downcast_ref::<AgentIo>().is_some(), "{err}");
        assert!(
            err.to_string().contains("the engine reports no attachment"),
            "{err}"
        );
        assert!(
            err.to_string()
                .contains("hekma agent memory attach bare --kind filesystem --json"),
            "{err}"
        );
        // The local read fails outright: the attach still stands, and says so.
        let err = memory_attach("unseen", "native", true).unwrap_err();
        assert!(err.downcast_ref::<AgentIo>().is_some(), "{err}");
        assert!(
            err.to_string().starts_with(
                "Attached the Memory Backing to 'unseen', but reading the attachment back failed"
            ),
            "{err}"
        );
    }

    #[test]
    fn an_older_schema_read_needs_a_host_that_can_migrate_it() {
        use crate::error::ServiceHostUnavailable;
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        {
            let db = hekma_engine::Registry::resolve_state_paths(None)
                .unwrap()
                .state_db();
            let conn = rusqlite::Connection::open(db).unwrap();
            conn.execute_batch("PRAGMA user_version = 3").unwrap();
        }
        let unwrap_err = |opened: Result<Engine, Box<dyn std::error::Error>>| match opened {
            Ok(_) => panic!("an older schema never opens read-only"),
            Err(err) => err,
        };
        // No host to migrate it (and a unit test never starts one).
        let err = unwrap_err(open_read_only_engine());
        assert!(err.is::<ServiceHostUnavailable>(), "{err}");
        assert!(err.to_string().contains("hekma serve"), "{err}");
        // A host from an older build keeps the old schema: restart it.
        let host = scripted_host(Box::new(|_, _, _| (404, String::new())));
        publish_host_from(host, "0.0.0-older");
        let err = unwrap_err(open_read_only_engine());
        assert!(err.is::<ServiceHostUnavailable>(), "{err}");
        let message = err.to_string();
        assert!(message.contains("schema v3"), "{message}");
        assert!(message.contains("pid 4242"), "{message}");
        assert!(message.contains("from hekma 0.0.0-older"), "{message}");
        assert!(message.contains("restart it (end pid 4242)"), "{message}");
        // A host from this build that has not migrated it yet: the store's
        // own refusal, not a host to restart.
        publish_host(host);
        let err = unwrap_err(open_read_only_engine());
        assert!(err.downcast_ref::<AgentStore>().is_some(), "{err}");
        assert!(!err.to_string().contains("restart it"), "{err}");
    }

    #[test]
    fn a_registration_answer_without_its_row_is_read_back_locally() {
        use crate::exit_code::{classify, ExitCode};
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        {
            let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
            engine.blocking().register("committed", "mock").unwrap();
        }
        let foreign_row = json!({
            "schema_version": FLEET_SCHEMA_VERSION,
            "instance": sample_fleet_entry("elsewhere"),
        })
        .to_string();
        publish_host(scripted_host(Box::new(move |method, path, body| {
            let name = serde_json::from_str::<Value>(body)
                .ok()
                .and_then(|body| body["name"].as_str().map(str::to_string))
                .unwrap_or_default();
            match (method, path, name.as_str()) {
                ("POST", "/v0/instances", "committed" | "vanished") => (201, String::new()),
                ("POST", "/v0/instances", "elsewhere") => (201, foreign_row.clone()),
                _ => (
                    500,
                    r#"{"error":{"kind":"internal","message":"the host broke"}}"#.to_string(),
                ),
            }
        })));
        let mock = AdapterArg::Kind("mock".to_string());
        // An empty 201: the row is read from the local state instead.
        register("committed", &mock, None, None, None, &[], false)
            .expect("the local row stands in for the read-back");
        // An empty 201 for a row the local state does not have: not found.
        let err = register("vanished", &mock, None, None, None, &[], false).unwrap_err();
        assert_eq!(classify(err.as_ref()), ExitCode::NotFound, "{err}");
        assert!(err.to_string().contains("vanished"), "{err}");
        // A row whose capabilities cannot be read back here: still registered
        // (the read-back failure is a warning, never the command's failure).
        register("elsewhere", &mock, None, None, None, &[], false)
            .expect("a capability read-back never fails a registration");
        // A refusal with no engine error: the host's own class, exit 1.
        let err = register("broken", &mock, None, None, None, &[], false).unwrap_err();
        assert!(
            err.downcast_ref::<crate::error::ServiceHostRefused>()
                .is_some(),
            "{err}"
        );
        assert!(err.to_string().contains("the host broke"), "{err}");
        assert_eq!(classify(err.as_ref()), ExitCode::General);
    }

    #[test]
    fn a_child_run_open_sends_every_flag_to_the_host() {
        use crate::cli::run::{open, OpenArgs};
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        let parent = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T";
        let args = || OpenArgs {
            parent: parent.to_string(),
            labels: vec!["task=review".to_string()],
            token_budget: Some(500),
            dollar_cap: Some("1.50".to_string()),
            breach_action: Some("warn".to_string()),
            external_id: Some("job-7".to_string()),
            print_key: false,
            json: false,
        };
        // No host serves the root (and a unit test never starts one): the
        // host's own class, never a Run refusal.
        let err = open(args()).unwrap_err();
        assert!(
            err.downcast_ref::<crate::error::ServiceHostUnavailable>()
                .is_some(),
            "{err}"
        );
        assert!(err.to_string().contains("hekma serve"), "{err}");
        // A host that refuses with the body it received: every flag is in it.
        publish_host(scripted_host(Box::new(|method, path, body| {
            assert_eq!((method, path), ("POST", "/v0/runs"));
            (
                400,
                json!({"error": {"code": "invalid-request", "message": body}}).to_string(),
            )
        })));
        let err = open(args()).unwrap_err();
        assert!(err.is::<crate::error::RunInvalid>(), "{err}");
        let sent: Value = serde_json::from_str(&err.to_string()).unwrap();
        assert_eq!(sent["parent_run_id"], parent);
        assert_eq!(sent["labels"]["task"], "review");
        assert_eq!(sent["token_budget"], 500);
        assert_eq!(sent["dollar_cap"], "1.50");
        assert_eq!(sent["breach_action"], "warn");
        assert_eq!(sent["external_id"], "job-7");
        assert!(sent.get("parent_instance").is_none(), "{sent}");
    }

    #[test]
    fn a_call_refused_before_it_was_sent_finds_the_owner_again_once() {
        use std::io::{BufRead, BufReader, Write};
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        // A host that answers the discovery probe and is gone before the
        // call: it stops listening the moment it accepts the probe.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let probe = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            drop(listener);
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            let body = r#"{"api":"hekma-control-api"}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        });
        publish_host(addr);
        let routed = route("POST", "/v0/runs/run_X/close", None);
        probe.join().unwrap();
        // The refused call was retried through a fresh discovery, which
        // found no host — the "start one" answer, not the transport failure.
        match routed {
            Err(RoutedError::Call(CallError::Unavailable(message))) => {
                assert!(message.contains("start one with: hekma serve"), "{message}")
            }
            Err(RoutedError::Call(other)) => panic!("{other:?}"),
            Err(RoutedError::Diagnostic(err)) => panic!("{err}"),
            Ok(_) => panic!("no host can have served the call"),
        }
    }

    #[test]
    fn best_effort_and_live_capture_reads_swallow_an_unusable_state_root() {
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        {
            let _env = StateDirEnv::set(std::path::Path::new("relative/state-root"));
            let err = state_root().unwrap_err();
            assert!(err.to_string().contains("relative/state-root"), "{err}");
            // Neither read turns the unusable root into a failure.
            assert!(!host_holds_live_capture("w"));
            note_if_best_effort("w", "pause");
        }
        // A usable root that has no such instance: swallowed too.
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        assert!(!host_holds_live_capture("ghost"));
        note_if_best_effort("ghost", "pause");
    }

    fn label_args(
        verb: crate::cli::label::LabelVerb,
        selector: Option<&str>,
        positionals: &[&str],
        dry_run: bool,
    ) -> crate::cli::label::LabelArgs {
        crate::cli::label::LabelArgs {
            verb,
            selector: selector.map(str::to_string),
            args: positionals.iter().map(|s| s.to_string()).collect(),
            dry_run,
            yes: true,
            json: false,
        }
    }

    #[test]
    fn label_refusals_keep_the_first_class_and_a_silent_host_is_named() {
        use crate::cli::label::{run as label, LabelVerb};
        use crate::error::{RunInvalidState, ServiceHostUnavailable};
        let _lock = STATE_DIR_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::TempDir::new().unwrap();
        let _env = StateDirEnv::set(tmp.path());
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("fake", &["--linger-ms", "60000"])
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        let engine = Engine::open(Some(tmp.path().to_path_buf())).unwrap();
        let facade = engine.blocking();
        facade
            .register_with_adapter(
                "labelled",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .unwrap();
        facade.start("labelled").unwrap();
        let owner = facade
            .instance_run("labelled")
            .map(|view| view.record.run_id.to_string());
        let child = facade.open_child_run(hekma_engine::ChildRunRequest {
            parent: hekma_engine::RunParent::Instance("labelled".to_string()),
            labels: vec![
                ("flow".to_string(), "x".to_string()),
                ("task".to_string(), "a".to_string()),
            ],
            limits: Default::default(),
            external_id: None,
            issue_credentials: false,
        });
        // A planned removal of a Caller label the verb never bound.
        let planned = label(label_args(
            LabelVerb::Remove,
            Some("flow=x"),
            &["task"],
            true,
        ));
        // A write with no host to route it to.
        let unrouted = label(label_args(
            LabelVerb::Set,
            Some("flow=x"),
            &["tier=gold"],
            false,
        ));
        // Stop before asserting, so a failure never leaves the agent behind.
        facade
            .stop("labelled", Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let owner = owner.unwrap();
        child.unwrap();

        // One planned refusal is said once, on stdout: the error keeps its
        // class and exit code but is marked as already reported.
        let err = planned.unwrap_err();
        let reported = err
            .downcast_ref::<crate::error::AlreadyReported>()
            .expect("a single planned refusal is said once");
        assert!(reported.0.is::<RunInvalidState>(), "{err}");
        assert_eq!(crate::exit_code::classify(err.as_ref()).code(), 4);
        assert!(
            err.to_string()
                .starts_with("1 of 1 Runs would not be labeled; the first refusal:"),
            "{err}"
        );
        let err = unrouted.unwrap_err();
        assert!(err.is::<ServiceHostUnavailable>(), "{err}");
        // With no host to route to, nothing was matched: the refusal is the
        // unreachable host itself, with no "N of M Runs" summary.
        assert!(err.to_string().contains("hekma serve"), "{err}");
        assert!(
            !hekma_host::control_file(tmp.path()).exists(),
            "a unit test starts no host"
        );

        // The agent's own Run has ended: a dry run is refused by the engine.
        let err = label(label_args(
            LabelVerb::Set,
            None,
            &[&owner, "tier=gold"],
            true,
        ))
        .unwrap_err();
        let reported = err
            .downcast_ref::<crate::error::AlreadyReported>()
            .expect("a single planned refusal is said once");
        assert!(reported.0.is::<RunInvalidState>(), "{err}");
        assert!(err.to_string().contains("has ended"), "{err}");

        // A host that applies the write but answers without the labels.
        publish_host(scripted_host(Box::new(|method, path, _| {
            assert_eq!(method, "PATCH", "{path}");
            (200, r#"{"schema_version":1}"#.to_string())
        })));
        let err = label(label_args(
            LabelVerb::Set,
            None,
            &[&owner, "tier=gold"],
            false,
        ))
        .unwrap_err();
        assert!(err.downcast_ref::<AgentIo>().is_some(), "{err}");
        assert!(err.to_string().contains("pid 4242"), "{err}");
        assert!(err.to_string().contains("sent no labels"), "{err}");
        assert!(
            err.to_string().contains(&format!("hekma run show {owner}")),
            "{err}"
        );
    }

    // --- C4: agent logs columns, --tail/--stream, breach marking ---------

    fn plain_look() -> ui::Look {
        ui::Look::forced(
            false,
            ui::palette::Palette::Ansi,
            ui::marks::Glyphs::Unicode,
        )
    }

    fn log_line(stream: hekma_engine::LogStream, text: &str, at: &str) -> LogLine {
        LogLine::new("logsy", stream, text, at)
    }

    fn breach_event(at: &str) -> hekma_engine::TransitionEvent {
        hekma_engine::TransitionEvent::new(
            "logsy",
            LifecycleState::Running,
            LifecycleState::Paused,
            hekma_engine::TransitionCause::budget_exceeded(
                hekma_engine::BreachScope::Cumulative,
                100,
                120,
            ),
            at,
        )
    }

    #[test]
    fn a_human_log_line_is_three_columns_with_the_stream_padded() {
        use hekma_engine::LogStream;
        let look = plain_look();
        let at = "2026-12-13T10:00:00Z";
        assert_eq!(
            human_log_line(look, &log_line(LogStream::AgentOut, "hi", at), false),
            format!("{at}  out     hi")
        );
        assert_eq!(
            human_log_line(look, &log_line(LogStream::AgentErr, "oops", at), false),
            format!("{at}  err     oops")
        );
        assert_eq!(
            human_log_line(look, &log_line(LogStream::Engine, "engine: x", at), false),
            format!("{at}  engine  engine: x")
        );
        // A breach line carries the anomaly mark (ASCII `!` without Unicode).
        assert_eq!(
            human_log_line(look, &log_line(LogStream::Engine, "breach", at), true),
            format!("{at}  engine  ▴ breach")
        );
        let ascii = ui::Look::forced(false, ui::palette::Palette::Ansi, ui::marks::Glyphs::Ascii);
        assert_eq!(
            human_log_line(ascii, &log_line(LogStream::Engine, "breach", at), true),
            format!("{at}  engine  ! breach")
        );
        // In colour the timestamp is dim and the breach bold red; the text
        // itself is never changed.
        let colour = ui::Look::forced(true, ui::palette::Palette::Ansi, ui::marks::Glyphs::Unicode);
        let painted = human_log_line(colour, &log_line(LogStream::Engine, "breach", at), true);
        assert!(painted.contains("\u{1b}["), "{painted:?}");
        assert!(painted.contains("breach"), "{painted:?}");
    }

    // Cites int-zmhadn#ac3

    #[test]
    fn stream_and_tail_keep_the_last_lines_of_one_stream() {
        use hekma_engine::LogStream;
        let lines = vec![
            log_line(LogStream::AgentOut, "o1", "t1"),
            log_line(LogStream::Engine, "e1", "t2"),
            log_line(LogStream::AgentOut, "o2", "t3"),
            log_line(LogStream::AgentErr, "r1", "t4"),
            log_line(LogStream::AgentOut, "o3", "t5"),
        ];
        let texts = |kept: Vec<LogLine>| kept.into_iter().map(|l| l.text).collect::<Vec<_>>();
        let all = LogView::new("logsy", false, None, false);
        assert_eq!(texts(all.last(lines.clone(), None)).len(), 5);
        assert_eq!(texts(all.last(lines.clone(), Some(2))), ["r1", "o3"]);
        assert_eq!(
            texts(all.last(lines.clone(), Some(0))),
            Vec::<String>::new()
        );
        assert_eq!(texts(all.last(lines.clone(), Some(99))).len(), 5);
        let out = LogView::new("logsy", false, Some(LogStreamArg::Out), false);
        assert_eq!(texts(out.last(lines.clone(), Some(2))), ["o2", "o3"]);
        let err = LogView::new("logsy", false, Some(LogStreamArg::Err), false);
        assert_eq!(texts(err.last(lines.clone(), None)), ["r1"]);
        let engine = LogView::new("logsy", true, Some(LogStreamArg::Engine), false);
        assert_eq!(texts(engine.last(lines, None)), ["e1"]);
    }

    // Cites int-zmhadn#ac3

    #[test]
    fn a_breach_line_is_found_from_the_recorded_transition_not_its_words() {
        use hekma_engine::LogStream;
        let event = breach_event("2026-12-13T10:00:05Z");
        let text = event.engine_line_text();
        let mut view = LogView::new("logsy", false, None, false);
        let reads = std::cell::Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            vec![event.clone()]
        };
        // Agent output is never a breach and never reads the transitions,
        // whatever it says.
        assert!(!view.is_breach(&log_line(LogStream::AgentOut, &text, &event.at), read));
        assert_eq!(reads.get(), 0);
        // The engine line with the transition's timestamp and text is.
        assert!(view.is_breach(&log_line(LogStream::Engine, &text, &event.at), read));
        // The same words at another time are not.
        view.next_batch();
        assert!(!view.is_breach(
            &log_line(LogStream::Engine, &text, "2026-12-13T10:00:06Z"),
            read
        ));
        // Within one batch the transitions are read again at most once.
        let before = reads.get();
        view.next_batch();
        assert!(!view.is_breach(&log_line(LogStream::Engine, "other", "t"), read));
        assert!(!view.is_breach(&log_line(LogStream::Engine, "other 2", "t"), read));
        assert_eq!(reads.get(), before + 1);
        // A known breach is answered without a read.
        assert!(view.is_breach(&log_line(LogStream::Engine, &text, &event.at), read));
        assert_eq!(reads.get(), before + 1);
    }

    #[test]
    fn breach_lines_keep_only_budget_breaches() {
        let breach = breach_event("t1");
        let other = hekma_engine::TransitionEvent::new(
            "logsy",
            LifecycleState::Running,
            LifecycleState::Paused,
            hekma_engine::TransitionCause::command("pause"),
            "t2",
        );
        let found = breach_lines(&[breach.clone(), other]);
        assert_eq!(found.len(), 1);
        assert!(found.contains(&(breach.at.clone(), breach.engine_line_text())));
    }

    #[test]
    fn the_follow_exit_names_a_breach_and_the_command_that_undoes_it() {
        let look = plain_look();
        let event = breach_event("t1");
        assert!(breach_of(None, LifecycleState::Paused).is_none());
        // A breach into another state than the one now is not this exit.
        assert!(breach_of(Some(&event), LifecycleState::Stopped).is_none());
        let paused = breach_of(Some(&event), LifecycleState::Paused).expect("a breach");
        assert_eq!(
            breach_exit_lines(look, "logsy", &paused),
            [
                "! logsy is paused: breach of cumulative tokens. No further output until it is \
                 resumed."
                    .to_string(),
                "  resume  hekma agent resume logsy".to_string(),
            ]
        );
        let stopped = BreachExit {
            state: LifecycleState::Stopped,
            what: "per-run dollars".into(),
        };
        assert_eq!(
            breach_exit_lines(look, "logsy", &stopped),
            [
                "! logsy is stopped: breach of per-run dollars. No further output will arrive."
                    .to_string(),
                "  start   hekma agent start logsy".to_string(),
            ]
        );
        let command = hekma_engine::TransitionEvent::new(
            "logsy",
            LifecycleState::Running,
            LifecycleState::Paused,
            hekma_engine::TransitionCause::command("pause"),
            "t2",
        );
        assert!(breach_of(Some(&command), LifecycleState::Paused).is_none());
    }

    #[test]
    fn log_stream_args_match_their_streams_only() {
        use hekma_engine::LogStream;
        for (arg, stream) in [
            (LogStreamArg::Out, LogStream::AgentOut),
            (LogStreamArg::Err, LogStream::AgentErr),
            (LogStreamArg::Engine, LogStream::Engine),
        ] {
            for other in [LogStream::AgentOut, LogStream::AgentErr, LogStream::Engine] {
                assert_eq!(arg.matches(other), other == stream, "{arg:?} {other:?}");
            }
        }
        assert_eq!(
            LogsArgs::follow(),
            LogsArgs {
                follow: true,
                json: false,
                tail: None,
                stream: None,
                raw: false,
            }
        );
    }

    // Cites int-zmhadn#ac4

    #[test]
    fn verb_documents_are_versioned_with_their_keys_in_order() {
        let remove = serde_json::to_value(RemoveDocument {
            schema_version: VERB_DOCUMENT_SCHEMA_VERSION,
            verb: "remove",
            name: "a",
            disposition: "retain",
            host_pid: 7,
        })
        .unwrap();
        assert_eq!(
            remove,
            json!({"schema_version": 1, "verb": "remove", "name": "a",
                   "disposition": "retain", "host_pid": 7})
        );
        let send = serde_json::to_string(&SendDocument {
            schema_version: VERB_DOCUMENT_SCHEMA_VERSION,
            verb: "send",
            name: "a",
            host_pid: 7,
        })
        .unwrap();
        assert_eq!(
            send,
            r#"{"schema_version":1,"verb":"send","name":"a","host_pid":7}"#
        );
    }
}
