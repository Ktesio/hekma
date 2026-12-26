//! `hekma agent start <name> --open`: launch the agent's own interactive app on
//! the same session, with its model calls still routed through Hekma.
//!
//! Supports `opencode`, `claude` (`--kind claude` or `claude-agent-acp`),
//! `codex`, `gemini`, `aider`, `goose`, and `hermes` (`hermes-acp`) via
//! [`OpenAppProfile`]. Runs pre-flight checks BEFORE calling
//! `POST /v0/instances/{name}/start` so an unsupported agent or non-interactive
//! invocation starts nothing.
//!
//! Under key custody (the default when `provider.api_key` is set), opens a
//! short-lived child Run under the agent's Run (`POST /v0/runs`,
//! `issue_credentials: true`), hands that child Run Key to the app in its
//! provider-format API key env var (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, or
//! `GEMINI_API_KEY`) and `HEKMA_RUN_KEY` (never the real provider key), strips
//! ambient provider variables from the app's environment, and closes the child
//! Run as soon as the app exits (revoking the key immediately).

use std::collections::BTreeMap;
use std::error::Error;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use hekma_engine::{
    ConfigLayer, EffectiveConfig, Engine, FleetEntry, MemoryBackingKind, OsId, RegistryError,
};
use serde_json::{json, Value};

use super::agent::{route, state_root, RoutedError};
use super::host_client::HostClient;
use crate::error::{AgentOpenFailed, AgentOpenNeedsTerminal, AgentOpenUnsupported};
use crate::ui;

/// Safe OS and terminal environment variables copied into the opened app when
/// key custody clears the inherited environment. Never includes any provider
/// credential variable.
const OPEN_TERMINAL_ENV_FLOOR: &[&str] = &[
    // Unix basics & terminal capabilities
    "PATH",
    "HOME",
    "TERM",
    "COLORTERM",
    "TERMINFO",
    "TERMINFO_DIRS",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TMPDIR",
    "USER",
    "LOGNAME",
    "SHELL",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "XDG_RUNTIME_DIR",
    "NO_COLOR",
    "FORCE_COLOR",
    "COLUMNS",
    "LINES",
    // Windows basics & terminal capabilities
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "COMSPEC",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "WT_SESSION",
];

fn pass_through_tail(key: &str) -> Option<&str> {
    key.strip_prefix("agent.").filter(|tail| !tail.is_empty())
}

/// True for a non-empty `secret:NAME` reference (matching the engine's
/// `config::secret_name` rule: bare `"secret:"` is not a secret reference).
fn is_secret_ref(value: &str) -> bool {
    value.strip_prefix("secret:").is_some_and(|n| !n.is_empty())
}

/// Pre-flight checks run BEFORE `POST /v0/instances/{name}/start`, so a
/// refusal never leaves an agent running.
pub(crate) fn preflight(name: &str) -> Result<(), Box<dyn Error>> {
    // (1) If the instance already exists locally and is NOT an agent `--open`
    // supports, refuse before starting (exit 5). Unknown names or unset
    // `acp.command` defer to `/start` so the normal `not_found` (`did you
    // mean`) or missing-command diagnostics still run.
    if let Ok(engine) = Engine::open_read_only(None) {
        let blocking = engine.blocking();
        match blocking.fleet_entry(name) {
            Ok(entry) => {
                let effective = blocking.effective_config(name, ConfigLayer::empty()).ok();
                check_supported_app(name, &entry.kind, effective.as_ref())?;
            }
            Err(RegistryError::NotFound { .. }) => {}
            Err(_) => {}
        }
    }
    // (2) An interactive app needs a real terminal on stdin and stdout, and
    // refuses under `CI` (exit 2 — parity with `hekma top`).
    refuse_without_terminal(
        name,
        std::io::stdin().is_terminal(),
        std::io::stdout().is_terminal(),
        is_ci(),
    )?;
    Ok(())
}

/// After `POST /v0/instances/{name}/start` succeeded, open the agent's own
/// interactive app on the same session and wait for it to exit.
pub(crate) fn open_after_start(
    name: &str,
    entry: &FleetEntry,
    start_doc: Option<&Value>,
    host_pid: u32,
) -> Result<(), Box<dyn Error>> {
    let root = state_root().map_err(|err| {
        open_failed(
            name,
            host_pid,
            format!("could not locate the state directory to prepare --open: {err}"),
        )
    })?;
    let engine = Engine::open_read_only(Some(root.clone())).map_err(|err| {
        open_failed(
            name,
            host_pid,
            format!("could not read the local state directory to prepare --open: {err}"),
        )
    })?;
    let blocking = engine.blocking();

    let effective = blocking
        .effective_config(name, ConfigLayer::empty())
        .map_err(|err| {
            open_failed(
                name,
                host_pid,
                format!("could not read the agent's effective config: {err}"),
            )
        })?;

    let (profile, command) =
        resolve_open_profile(&entry.kind, Some(&effective)).ok_or_else(|| {
            open_failed(
                name,
                host_pid,
                "no supported interactive app profile matched this agent's kind/command"
                    .to_string(),
            )
        })?;

    let session_id = resolve_session_id(name, start_doc, || {
        blocking.acp_session_id(name).ok().flatten()
    });
    if profile == OpenAppProfile::Opencode && session_id.is_none() {
        return Err(open_failed(
            name,
            host_pid,
            "no ACP session id was recorded for this start, so opencode cannot be opened on \
             the same session"
                .to_string(),
        ));
    }

    let memory_dir = blocking
        .memory_status(name)
        .ok()
        .flatten()
        .filter(|status| status.kind == MemoryBackingKind::Filesystem)
        .map(|status| status.dir);

    let metering_base_url = if entry.metering_source == "engine-observed" {
        let agent_run_id = resolve_run_id(start_doc, || {
            blocking
                .instance_run(name)
                .ok()
                .map(|run| run.record.run_id.as_str().to_string())
        })
        .ok_or_else(|| {
            open_failed(
                name,
                host_pid,
                "this agent meters through Hekma's proxy, but its open Run id could not be \
                 read; refusing to open the app unmetered"
                    .to_string(),
            )
        })?;
        let proxy_url = hekma_host::read_discovery(&root)
            .ok()
            .and_then(|discovery| discovery.metering_proxy_url)
            .ok_or_else(|| {
                open_failed(
                    name,
                    host_pid,
                    "this agent meters through Hekma's proxy, but the local Service Host did not \
                     publish a metering proxy URL; refusing to open the app unmetered"
                        .to_string(),
                )
            })?;
        Some(format!(
            "{}/_hekma/runs/{agent_run_id}",
            proxy_url.trim_end_matches('/')
        ))
    } else {
        None
    };

    let has_provider_key = effective
        .value("provider.api_key")
        .and_then(|v| v.as_str())
        .is_some_and(is_secret_ref);
    let custody_on = has_provider_key
        && effective.value("provider.custody").and_then(|v| v.as_str()) != Some("off");
    let isolate_home = custody_on
        && effective
            .value("provider.isolate_home")
            .and_then(|v| v.as_str())
            == Some("on");

    // Under custody, mint a short-lived child Run Key via `POST /v0/runs` (shown
    // once) and close the child Run on exit so the key is revoked immediately.
    // The real provider key never reaches this CLI or the opened app.
    let mut child_guard: Option<ChildRunGuard> = None;
    let child_run_key = if custody_on {
        let (child_run_id, run_key) = open_child_run_for_app(name, host_pid)?;
        child_guard = Some(ChildRunGuard::new(
            root.clone(),
            child_run_id,
            run_key.clone(),
        ));
        Some(run_key)
    } else {
        None
    };

    let has_pass_through_secret = effective.iter().any(|(key, resolved)| {
        pass_through_tail(key).is_some() && resolved.value.as_str().is_some_and(is_secret_ref)
    });
    let resolved_secrets = if custody_on {
        if has_pass_through_secret {
            blocking.reveal_pass_through_secrets(name).map_err(|err| {
                open_failed(
                    name,
                    host_pid,
                    format!("could not resolve pass-through secrets for --open: {err}"),
                )
            })?
        } else {
            BTreeMap::new()
        }
    } else if has_provider_key || has_pass_through_secret {
        blocking
            .reveal_secrets(name, ConfigLayer::empty())
            .map_err(|err| {
                open_failed(
                    name,
                    host_pid,
                    format!("could not resolve secrets for --open: {err}"),
                )
            })?
    } else {
        BTreeMap::new()
    };

    let host_env: BTreeMap<String, String> = std::env::vars().collect();
    let plan = build_open_launch(OpenLaunchInputs {
        profile,
        command: &command,
        session_id: session_id.as_deref().unwrap_or(""),
        agent_home: Path::new(&entry.agent_home),
        effective: &effective,
        resolved_secrets: &resolved_secrets,
        memory_dir: memory_dir.as_deref(),
        metering_base_url: metering_base_url.as_deref(),
        custody_on,
        isolate_home,
        child_run_key: child_run_key.as_deref(),
        host_env: &host_env,
        os: OsId::current(),
    });

    let mut cmd = Command::new(&plan.exec);
    cmd.args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    if plan.clear_env {
        cmd.env_clear();
    }
    for (key, value) in &plan.env {
        cmd.env(key, value);
    }

    let status = match cmd.status() {
        Ok(status) => status,
        Err(err) => {
            if let Some(mut guard) = child_guard.take() {
                guard.close_and_warn();
            }
            return Err(open_failed(
                name,
                host_pid,
                format!("could not launch '{}': {err}", plan.exec),
            ));
        }
    };

    // Close the child Run immediately so its Run Key is revoked as soon as the
    // app exits; surface any close failure honestly (never silent).
    if let Some(mut guard) = child_guard.take() {
        guard.close_and_warn();
    }

    if !status.success() {
        let detail = match status.code() {
            Some(code) => format!("'{}' exited with status {code}", plan.exec),
            None => format!("'{}' exited after a signal", plan.exec),
        };
        return Err(open_failed(name, host_pid, detail));
    }

    ui::note(format!(
        "{name} is still running under the local Service Host (pid {host_pid}); stop it with: \
         hekma agent stop {name}"
    ));
    Ok(())
}

fn resolve_session_id(
    _name: &str,
    start_doc: Option<&Value>,
    fallback: impl FnOnce() -> Option<String>,
) -> Option<String> {
    start_doc
        .and_then(|doc| doc.get("acp_session_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(fallback)
}

fn resolve_run_id(
    start_doc: Option<&Value>,
    fallback: impl FnOnce() -> Option<String>,
) -> Option<String> {
    start_doc
        .and_then(|doc| doc.get("run_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(fallback)
}

/// Lease term (seconds) attached to temporary `--open` child Runs under key
/// custody so a `SIGKILL` or abruptly closed terminal transitions the child
/// Run to `silent` (`lease-expired`) within 60 seconds and lets the Host's
/// Lease sweeper close it and revoke its Run Key after the silent window.
const OPEN_CHILD_LEASE_SECS: u64 = 60;
/// Heartbeat renewal cadence (seconds) while the `--open` interactive app is
/// running (1/3 of the lease term).
const OPEN_CHILD_HEARTBEAT_SECS: u64 = 20;

/// RAII guard closing the temporary child Run minted for `--open` under key
/// custody and stopping its background Lease heartbeat thread immediately via
/// a channel drop. Closing the child Run immediately revokes its Run Key. Uses
/// [`HostClient::find`] so a dead Service Host is never auto-started during
/// cleanup, and surfaces a warning if a live host refuses or fails the close.
struct ChildRunGuard {
    state_root: PathBuf,
    run_id: String,
    closed: bool,
    stop_tx: Option<std::sync::mpsc::SyncSender<()>>,
    heartbeat_thread: Option<std::thread::JoinHandle<()>>,
}

impl ChildRunGuard {
    fn new(state_root: PathBuf, run_id: String, run_key: String) -> Self {
        let (stop_tx, stop_rx) = std::sync::mpsc::sync_channel::<()>(1);
        let hb_root = state_root.clone();
        let hb_run = run_id.clone();
        let heartbeat_thread = std::thread::Builder::new()
            .name("hekma-open-heartbeat".to_string())
            .spawn(move || {
                let path = format!("/v0/runs/{hb_run}/heartbeat");
                let interval = std::time::Duration::from_secs(OPEN_CHILD_HEARTBEAT_SECS);
                loop {
                    match stop_rx.recv_timeout(interval) {
                        Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            // AD-20 authority matrix: `POST /v0/runs/{id}/heartbeat`
                            // requires the Run's own Run Key (OperatorBearer is 403).
                            if let Some(client) = HostClient::find(&hb_root) {
                                let client = client
                                    .with_bearer(run_key.clone())
                                    .bounded(std::time::Duration::from_secs(3));
                                let mut notes = Vec::new();
                                let _ = client.call_collecting("POST", &path, None, &mut notes);
                            }
                        }
                    }
                }
            })
            .ok();
        Self {
            state_root,
            run_id,
            closed: false,
            stop_tx: Some(stop_tx),
            heartbeat_thread,
        }
    }

    /// Close the child Run on the live Service Host (if one is still running).
    /// Returns `Ok(())` when closed or when no host is running (its parent Run
    /// is gone too), or `Err(reason)` when a live host failed to close it.
    fn try_close(&mut self) -> Result<(), String> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        // Dropping `stop_tx` wakes `recv_timeout` immediately (<1 ms).
        drop(self.stop_tx.take());
        if let Some(handle) = self.heartbeat_thread.take() {
            let _ = handle.join();
        }
        let Some(client) = HostClient::find(&self.state_root) else {
            return Ok(());
        };
        let path = format!("/v0/runs/{}/close", self.run_id);
        client
            .call("POST", &path, None)
            .map(|_| ())
            .map_err(|err| RoutedError::Call(err).into_diagnostic().to_string())
    }

    fn close_and_warn(&mut self) {
        if let Err(err) = self.try_close() {
            ui::warning(format!(
                "could not close temporary --open child Run {} ({err}); its Run Key may still be \
                 active — close it with: hekma run close {} (or revoke with: hekma run \
                 revoke-keys {})",
                self.run_id, self.run_id, self.run_id,
            ));
        }
    }
}

impl Drop for ChildRunGuard {
    fn drop(&mut self) {
        self.close_and_warn();
    }
}

/// Open a custody-eligible child Run under `name`'s open process Run and
/// return `(child_run_id, run_key)`.
fn open_child_run_for_app(name: &str, host_pid: u32) -> Result<(String, String), Box<dyn Error>> {
    let routed = route(
        "POST",
        "/v0/runs",
        Some(json!({
            "parent_instance": name,
            "issue_credentials": true,
            "lease_secs": OPEN_CHILD_LEASE_SECS,
            "labels": { "source": "hekma-open" },
        })),
    )
    .map_err(|err| {
        open_failed(
            name,
            host_pid,
            format!(
                "could not open a child Run for key custody: {}",
                err.into_diagnostic()
            ),
        )
    })?;
    parse_child_run_credentials(routed.value.as_ref()).map_err(|detail| {
        open_failed(
            name,
            host_pid,
            format!("the Service Host's child-Run response was incomplete: {detail}"),
        )
    })
}

fn parse_child_run_credentials(value: Option<&Value>) -> Result<(String, String), String> {
    let doc = value.ok_or_else(|| "empty response body".to_string())?;
    let run_id = doc
        .pointer("/run/run_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "missing run.run_id".to_string())?
        .to_string();
    let run_key = doc
        .pointer("/credentials/run_key")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "missing credentials.run_key".to_string())?
        .to_string();
    Ok((run_id, run_key))
}

/// Pure launch specification built by [`build_open_launch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OpenLaunchPlan {
    pub(crate) exec: String,
    pub(crate) args: Vec<String>,
    pub(crate) cwd: PathBuf,
    pub(crate) clear_env: bool,
    pub(crate) env: BTreeMap<String, String>,
}

/// Inputs for [`build_open_launch`].
pub(crate) struct OpenLaunchInputs<'a> {
    pub(crate) profile: OpenAppProfile,
    pub(crate) command: &'a str,
    pub(crate) session_id: &'a str,
    pub(crate) agent_home: &'a Path,
    pub(crate) effective: &'a EffectiveConfig,
    pub(crate) resolved_secrets: &'a BTreeMap<String, String>,
    pub(crate) memory_dir: Option<&'a Path>,
    pub(crate) metering_base_url: Option<&'a str>,
    pub(crate) custody_on: bool,
    pub(crate) isolate_home: bool,
    pub(crate) child_run_key: Option<&'a str>,
    pub(crate) host_env: &'a BTreeMap<String, String>,
    pub(crate) os: OsId,
}

/// Insert an environment variable into `env`. On Windows, environment names are
/// case-insensitive, so remove any existing entry differing only in ASCII case
/// first to prevent mixed-case duplicates like `UserProfile` + `USERPROFILE`.
fn insert_env(env: &mut BTreeMap<String, String>, key: &str, value: String, os: OsId) {
    if os == OsId::Windows {
        let existing: Vec<String> = env
            .keys()
            .filter(|k| k.eq_ignore_ascii_case(key))
            .cloned()
            .collect();
        for old in existing {
            env.remove(&old);
        }
    }
    env.insert(key.to_string(), value);
}

/// Look up an environment variable in `host_env` — exact on Unix, ASCII
/// case-insensitive on Windows (matching `WindowsBackend::spawn`'s mixed-case
/// `Path`/`SystemRoot`/`SystemDrive`/`UserProfile` handling).
fn lookup_host_env<'a>(
    host_env: &'a BTreeMap<String, String>,
    var: &str,
    os: OsId,
) -> Option<&'a str> {
    if os == OsId::Windows {
        host_env
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(var))
            .map(|(_, v)| v.as_str())
    } else {
        host_env.get(var).map(String::as_str)
    }
}

/// Interactive CLI app profiles supported by `hekma agent start <name> --open`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenAppProfile {
    Opencode,
    Claude,
    Codex,
    Gemini,
    Aider,
    Goose,
    Hermes,
}

impl OpenAppProfile {
    /// Detect the profile from a command name/path (handles Unix/Windows paths
    /// and `.exe`/`.cmd`/`.bat` suffixes).
    pub(crate) fn from_command(cmd: &str) -> Option<Self> {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return None;
        }
        let file_name = trimmed
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let stem = file_name
            .strip_suffix(".exe")
            .or_else(|| file_name.strip_suffix(".cmd"))
            .or_else(|| file_name.strip_suffix(".bat"))
            .unwrap_or(file_name.as_str());
        match stem {
            "opencode" => Some(Self::Opencode),
            "claude" | "claude-agent-acp" => Some(Self::Claude),
            "codex" | "codex-acp" => Some(Self::Codex),
            "gemini" => Some(Self::Gemini),
            "aider" => Some(Self::Aider),
            "goose" => Some(Self::Goose),
            "hermes" | "hermes-acp" => Some(Self::Hermes),
            _ => None,
        }
    }

    /// Default provider wire format for this app when `provider.format` is unset.
    fn default_provider_format(self) -> &'static str {
        match self {
            Self::Claude => "anthropic",
            Self::Gemini => "gemini",
            Self::Opencode | Self::Codex | Self::Aider | Self::Goose | Self::Hermes => "openai",
        }
    }

    /// Interactive executable to launch for this profile. When `configured_cmd`
    /// is an ACP wrapper (`claude-agent-acp`, `codex-acp`, `hermes-acp`), maps
    /// to the underlying interactive CLI binary; otherwise keeps the configured
    /// path verbatim.
    fn interactive_exec(self, configured_cmd: &str) -> String {
        let file_name = configured_cmd
            .trim()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let stem = file_name
            .strip_suffix(".exe")
            .or_else(|| file_name.strip_suffix(".cmd"))
            .or_else(|| file_name.strip_suffix(".bat"))
            .unwrap_or(file_name.as_str());
        match (self, stem) {
            (Self::Claude, "claude-agent-acp") => "claude".to_string(),
            (Self::Codex, "codex-acp") => "codex".to_string(),
            (Self::Hermes, "hermes-acp") => "hermes".to_string(),
            _ => configured_cmd.trim().to_string(),
        }
    }

    /// CLI arguments to launch the interactive app.
    fn launch_args(self, session_id: &str, agent_home: &Path) -> Vec<String> {
        match self {
            Self::Opencode => vec![
                "--standalone".to_string(),
                "--session".to_string(),
                session_id.to_string(),
                agent_home.to_string_lossy().into_owned(),
            ],
            Self::Claude => {
                if !session_id.is_empty() {
                    vec!["--resume".to_string(), session_id.to_string()]
                } else {
                    Vec::new()
                }
            }
            Self::Goose => vec!["session".to_string()],
            Self::Codex | Self::Gemini | Self::Aider | Self::Hermes => Vec::new(),
        }
    }
}

/// Resolve `(profile, command)` for `--open` from `(kind, effective_config)`.
pub(crate) fn resolve_open_profile(
    kind: &str,
    effective: Option<&EffectiveConfig>,
) -> Option<(OpenAppProfile, String)> {
    if kind == "claude" {
        let cmd = effective
            .and_then(|cfg| cfg.value("claude.command"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("claude")
            .to_string();
        return Some((OpenAppProfile::Claude, cmd));
    }
    if kind == "acp" {
        let cmd = effective
            .and_then(|cfg| cfg.value("acp.command"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())?;
        let profile = OpenAppProfile::from_command(cmd)?;
        return Some((profile, cmd.to_string()));
    }
    None
}

/// Resolve `(base_url_env, api_key_env)` from `provider.format` (or profile default).
fn provider_env_vars(
    profile: OpenAppProfile,
    effective: &EffectiveConfig,
) -> (&'static str, &'static str) {
    let fmt = effective
        .value("provider.format")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| profile.default_provider_format());
    match fmt.to_ascii_lowercase().as_str() {
        "anthropic" => ("ANTHROPIC_BASE_URL", "ANTHROPIC_API_KEY"),
        "gemini" => ("GOOGLE_GEMINI_BASE_URL", "GEMINI_API_KEY"),
        _ => ("OPENAI_BASE_URL", "OPENAI_API_KEY"),
    }
}

/// Build the command, arguments and environment for opening the agent's
/// interactive app on the supervised agent's session.
pub(crate) fn build_open_launch(inputs: OpenLaunchInputs<'_>) -> OpenLaunchPlan {
    let profile = inputs.profile;
    let (base_url_var, api_key_var) = provider_env_vars(profile, inputs.effective);
    let mut env = BTreeMap::new();
    let os = inputs.os;
    if inputs.custody_on {
        for var in OPEN_TERMINAL_ENV_FLOOR {
            if let Some(value) = lookup_host_env(inputs.host_env, var, os) {
                insert_env(&mut env, var, value.to_string(), os);
            }
        }
    }

    // Deliver `agent.*` pass-through entries (resolved secrets when present,
    // display form otherwise).
    for (dotted_key, resolved) in inputs.effective.iter() {
        let Some(tail) = pass_through_tail(dotted_key) else {
            continue;
        };
        let value = match inputs.resolved_secrets.get(dotted_key) {
            Some(secret) => secret.clone(),
            None => resolved.display(),
        };
        insert_env(&mut env, tail, value, os);
    }

    // Deliver `model` -> `ANTHROPIC_MODEL` for Claude profiles (matching BuiltinClaude).
    if profile == OpenAppProfile::Claude {
        if let Some(model) = inputs
            .effective
            .value("model")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            insert_env(&mut env, "ANTHROPIC_MODEL", model.to_string(), os);
        }
    }

    if let Some(dir) = inputs.memory_dir {
        insert_env(
            &mut env,
            "HERMES_HOME",
            dir.to_string_lossy().into_owned(),
            os,
        );
    }

    if let Some(base_url) = inputs.metering_base_url {
        insert_env(&mut env, base_url_var, base_url.to_string(), os);
    }

    if inputs.custody_on {
        if let Some(run_key) = inputs.child_run_key {
            insert_env(&mut env, api_key_var, run_key.to_string(), os);
            insert_env(&mut env, "HEKMA_RUN_KEY", run_key.to_string(), os);
        }
    } else if let Some(real_key) = inputs.resolved_secrets.get("provider.api_key") {
        insert_env(&mut env, api_key_var, real_key.clone(), os);
    }

    if inputs.isolate_home {
        let isolated = inputs.agent_home.join("isolated-home");
        let isolated_str = isolated.to_string_lossy().into_owned();
        for var in isolated_home_vars(os) {
            insert_env(&mut env, var, isolated_str.clone(), os);
        }
    }

    let working_dir = inputs
        .effective
        .value("cwd")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| inputs.agent_home.to_path_buf());

    OpenLaunchPlan {
        exec: profile.interactive_exec(inputs.command),
        args: profile.launch_args(inputs.session_id, &working_dir),
        cwd: working_dir,
        clear_env: inputs.custody_on,
        env,
    }
}

fn isolated_home_vars(os: OsId) -> &'static [&'static str] {
    match os {
        OsId::Windows => &["USERPROFILE", "APPDATA", "LOCALAPPDATA", "HOME"],
        OsId::Linux | OsId::Macos | OsId::Other => &[
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
        ],
    }
}

fn check_supported_app(
    name: &str,
    kind: &str,
    effective: Option<&EffectiveConfig>,
) -> Result<(), Box<dyn Error>> {
    if kind == "claude" {
        return Ok(());
    }
    if kind != "acp" {
        return Err(Box::new(AgentOpenUnsupported::split_why(
            format!("'{name}' cannot be opened with --open"),
            ": ",
            format!(
                "'{name}' uses the '{kind}' kind, and --open supports claude and supported acp \
                 agents (opencode, claude, codex, gemini, aider, goose, hermes)"
            ),
            "; start it without --open and use ",
            format!("hekma agent send {name} and hekma agent logs {name} --follow"),
        )));
    }
    let Some(cmd) = effective
        .and_then(|cfg| cfg.value("acp.command"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        // Leave unset `acp.command` to `/start`'s own refusal so the normal
        // missing-command diagnostic runs.
        return Ok(());
    };
    if OpenAppProfile::from_command(cmd).is_none() {
        return Err(Box::new(AgentOpenUnsupported::split_why(
            format!("'{name}' cannot be opened with --open"),
            ": ",
            format!(
                "'{name}' runs '{cmd}', which has no interactive --open profile (supported: \
                 opencode, claude, codex, gemini, aider, goose, hermes)"
            ),
            "; start it without --open and use ",
            format!("hekma agent send {name} and hekma agent logs {name} --follow"),
        )));
    }
    Ok(())
}

/// Whether `acp.command` points to the `opencode` executable. Handles bare
/// names, Unix/Windows paths, and Windows `.exe`/`.cmd`/`.bat` extensions.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn is_opencode_command(cmd: &str) -> bool {
    OpenAppProfile::from_command(cmd) == Some(OpenAppProfile::Opencode)
}

fn refuse_without_terminal(
    name: &str,
    stdin: bool,
    stdout: bool,
    ci: bool,
) -> Result<(), AgentOpenNeedsTerminal> {
    let why = if ci {
        "CI is set"
    } else if !stdout {
        "stdout is not a terminal"
    } else if !stdin {
        "stdin is not a terminal"
    } else {
        return Ok(());
    };
    Err(AgentOpenNeedsTerminal::split_why(
        "hekma agent start --open launches an interactive app and needs a terminal",
        ", but ",
        why,
        "; start it without --open and use ",
        format!("hekma agent send {name} and hekma agent logs {name} --follow"),
    ))
}

fn is_ci() -> bool {
    std::env::var_os("CI").is_some_and(|v| !v.is_empty())
}

fn open_failed(name: &str, host_pid: u32, detail: String) -> Box<dyn Error> {
    Box::new(AgentOpenFailed::split_why(
        format!("Could not open the app for '{name}'"),
        ": ",
        detail,
        "; ",
        format!(
            "'{name}' is still running under the local Service Host (pid {host_pid}) — stop it \
             with: hekma agent stop {name}"
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hekma_engine::SourceLayer;

    fn effective_from_toml(toml_text: &str) -> EffectiveConfig {
        let layer = ConfigLayer::parse(SourceLayer::Instance, "<test>", toml_text).unwrap();
        hekma_engine::domain::resolve([
            ConfigLayer::empty(),
            ConfigLayer::empty(),
            layer,
            ConfigLayer::empty(),
        ])
    }

    #[test]
    fn is_secret_ref_requires_non_empty_name() {
        assert!(is_secret_ref("secret:MY_KEY"));
        assert!(!is_secret_ref("secret:"));
        assert!(!is_secret_ref("sk-plain"));
        assert!(!is_secret_ref(""));
    }

    #[test]
    fn is_opencode_command_matches_bare_and_pathed_opencode_only() {
        for ok in [
            "opencode",
            "opencode.exe",
            "OPENCODE.EXE",
            "opencode.cmd",
            "opencode.bat",
            "/usr/local/bin/opencode",
            "/Users/me/.opencode/bin/opencode",
            r"C:\Users\me\.opencode\bin\opencode.exe",
            "  opencode  ",
        ] {
            assert!(is_opencode_command(ok), "expected match for {ok:?}");
        }
        for bad in [
            "",
            "   ",
            "claude-agent-acp",
            "codex-acp",
            "hermes-acp",
            "opencode-wrapper",
            "/usr/local/bin/my-opencode",
            "/tmp/opencode/fake",
        ] {
            assert!(!is_opencode_command(bad), "expected reject for {bad:?}");
        }
    }

    #[test]
    fn refuse_without_terminal_reports_each_reason() {
        assert!(refuse_without_terminal("coder", true, true, false).is_ok());

        let ci_err = refuse_without_terminal("coder", true, true, true).unwrap_err();
        assert!(ci_err.parts.why.as_deref() == Some("CI is set"));

        let out_err = refuse_without_terminal("coder", true, false, false).unwrap_err();
        assert!(out_err.parts.why.as_deref() == Some("stdout is not a terminal"));

        let in_err = refuse_without_terminal("coder", false, true, false).unwrap_err();
        assert!(in_err.parts.why.as_deref() == Some("stdin is not a terminal"));
    }

    #[test]
    fn check_supported_app_accepts_known_profiles_and_refuses_others() {
        let oc = effective_from_toml("[acp]\ncommand = \"opencode\"\nargs = \"acp\"\n");
        assert!(check_supported_app("coder", "acp", Some(&oc)).is_ok());

        // Native claude kind and supported ACP profiles are accepted.
        assert!(check_supported_app("cc", "claude", None).is_ok());
        for cmd in [
            "claude-agent-acp",
            "codex-acp",
            "gemini",
            "aider",
            "goose",
            "hermes-acp",
        ] {
            let cfg = effective_from_toml(&format!("[acp]\ncommand = \"{cmd}\"\n"));
            assert!(
                check_supported_app("agent", "acp", Some(&cfg)).is_ok(),
                "{cmd} should be supported"
            );
        }

        // Unset acp.command defers to /start.
        let unset = effective_from_toml("");
        assert!(check_supported_app("coder", "acp", Some(&unset)).is_ok());

        // Unknown custom ACP agent refused with exit 5.
        let custom = effective_from_toml("[acp]\ncommand = \"my-custom-acp-bot\"\n");
        let err = check_supported_app("cc", "acp", Some(&custom)).unwrap_err();
        assert!(err.is::<AgentOpenUnsupported>(), "{err}");

        // Non-ACP/claude kind refused with exit 5.
        let err = check_supported_app("h", "hermes", None).unwrap_err();
        assert!(err.is::<AgentOpenUnsupported>(), "{err}");
    }

    #[test]
    fn build_open_launch_adapts_env_and_args_for_claude_and_gemini() {
        let claude_eff = effective_from_toml(
            "model = \"claude-sonnet-4-5\"\n[provider]\napi_key = \"secret:ANT_KEY\"\n",
        );
        let host_env = BTreeMap::from([("PATH".to_string(), "/usr/bin".to_string())]);
        let plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Claude,
            command: "claude-agent-acp",
            session_id: "ses_claude_42",
            agent_home: Path::new("/tmp/cc"),
            effective: &claude_eff,
            resolved_secrets: &BTreeMap::new(),
            memory_dir: None,
            metering_base_url: Some("http://127.0.0.1:8400/_hekma/runs/run_cc"),
            custody_on: true,
            isolate_home: false,
            child_run_key: Some("hk_run_cc"),
            host_env: &host_env,
            os: OsId::Macos,
        });
        assert_eq!(plan.exec, "claude");
        assert_eq!(plan.args, vec!["--resume", "ses_claude_42"]);
        assert_eq!(
            plan.env.get("ANTHROPIC_BASE_URL").map(String::as_str),
            Some("http://127.0.0.1:8400/_hekma/runs/run_cc")
        );
        assert_eq!(
            plan.env.get("ANTHROPIC_API_KEY").map(String::as_str),
            Some("hk_run_cc")
        );
        assert_eq!(
            plan.env.get("ANTHROPIC_MODEL").map(String::as_str),
            Some("claude-sonnet-4-5")
        );
        assert!(!plan.env.contains_key("OPENAI_API_KEY"));

        // Custom claude.command still keeps OpenAppProfile::Claude (not Opencode).
        let custom_plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Claude,
            command: "/usr/local/bin/claude-dev",
            session_id: "",
            agent_home: Path::new("/tmp/cc"),
            effective: &claude_eff,
            resolved_secrets: &BTreeMap::new(),
            memory_dir: None,
            metering_base_url: Some("http://127.0.0.1:8400/_hekma/runs/run_cc"),
            custody_on: true,
            isolate_home: false,
            child_run_key: Some("hk_run_cc"),
            host_env: &host_env,
            os: OsId::Macos,
        });
        assert_eq!(custom_plan.exec, "/usr/local/bin/claude-dev");
        assert!(custom_plan.args.is_empty());
        assert_eq!(
            custom_plan.env.get("ANTHROPIC_API_KEY").map(String::as_str),
            Some("hk_run_cc")
        );

        let gemini_eff = effective_from_toml("[provider]\nformat = \"gemini\"\n");
        let plan_g = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Gemini,
            command: "gemini",
            session_id: "",
            agent_home: Path::new("/tmp/gem"),
            effective: &gemini_eff,
            resolved_secrets: &BTreeMap::new(),
            memory_dir: None,
            metering_base_url: Some("http://127.0.0.1:8400/_hekma/runs/run_g"),
            custody_on: false,
            isolate_home: false,
            child_run_key: None,
            host_env: &host_env,
            os: OsId::Linux,
        });
        assert_eq!(plan_g.exec, "gemini");
        assert!(plan_g.args.is_empty());
        assert_eq!(
            plan_g.env.get("GOOGLE_GEMINI_BASE_URL").map(String::as_str),
            Some("http://127.0.0.1:8400/_hekma/runs/run_g")
        );
    }

    #[test]
    fn build_open_launch_under_custody_clears_env_and_delivers_run_key() {
        let effective = effective_from_toml(
            "[acp]\ncommand = \"opencode\"\nargs = \"acp\"\n\
             [provider]\napi_key = \"secret:MY_KEY\"\nisolate_home = \"on\"\n\
             [agent]\nOPENCODE_CONFIG_CONTENT = \"{\\\"model\\\":\\\"metered/m1\\\"}\"\n\
             EXTRA_TOKEN = \"secret:TOOL_TOK\"\n",
        );
        let mut resolved = BTreeMap::new();
        resolved.insert("agent.EXTRA_TOKEN".to_string(), "tool-secret".to_string());
        let mut host_env = BTreeMap::new();
        host_env.insert("PATH".to_string(), "/usr/bin".to_string());
        host_env.insert("TERM".to_string(), "xterm-256color".to_string());
        host_env.insert("HOME".to_string(), "/Users/real".to_string());
        host_env.insert(
            "OPENAI_API_KEY".to_string(),
            "sk-ambient-must-not-leak".to_string(),
        );
        host_env.insert(
            "ANTHROPIC_API_KEY".to_string(),
            "sk-ant-must-not-leak".to_string(),
        );
        host_env.insert("RANDOM_AMBIENT".to_string(), "drop-me".to_string());

        let plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Opencode,
            command: "/opt/bin/opencode",
            session_id: "ses_abc123",
            agent_home: Path::new("/tmp/agent-home"),
            effective: &effective,
            resolved_secrets: &resolved,
            memory_dir: Some(Path::new("/tmp/agent-home/memory")),
            metering_base_url: Some("http://127.0.0.1:8400/_hekma/runs/run_01"),
            custody_on: true,
            isolate_home: true,
            child_run_key: Some("hk_run_child_key_123"),
            host_env: &host_env,
            os: OsId::Macos,
        });

        assert_eq!(plan.exec, "/opt/bin/opencode");
        assert_eq!(
            plan.args,
            vec!["--standalone", "--session", "ses_abc123", "/tmp/agent-home"]
        );
        assert_eq!(plan.cwd, PathBuf::from("/tmp/agent-home"));
        assert!(plan.clear_env);
        assert_eq!(
            plan.env.get("OPENAI_BASE_URL").map(String::as_str),
            Some("http://127.0.0.1:8400/_hekma/runs/run_01")
        );
        assert_eq!(
            plan.env.get("OPENAI_API_KEY").map(String::as_str),
            Some("hk_run_child_key_123")
        );
        assert_eq!(
            plan.env.get("HEKMA_RUN_KEY").map(String::as_str),
            Some("hk_run_child_key_123")
        );
        assert_eq!(
            plan.env.get("EXTRA_TOKEN").map(String::as_str),
            Some("tool-secret")
        );
        assert_eq!(
            plan.env.get("HERMES_HOME").map(String::as_str),
            Some("/tmp/agent-home/memory")
        );
        let expected_isolated = Path::new("/tmp/agent-home")
            .join("isolated-home")
            .to_string_lossy()
            .into_owned();
        assert_eq!(
            plan.env.get("HOME").map(String::as_str),
            Some(expected_isolated.as_str())
        );
        assert_eq!(
            plan.env.get("XDG_CONFIG_HOME").map(String::as_str),
            Some(expected_isolated.as_str())
        );
        assert_eq!(
            plan.env.get("TERM").map(String::as_str),
            Some("xterm-256color")
        );
        assert!(!plan.env.contains_key("ANTHROPIC_API_KEY"));
        assert!(!plan.env.contains_key("RANDOM_AMBIENT"));
    }

    #[test]
    fn build_open_launch_windows_custody_matches_mixed_case_floor_and_deduplicates() {
        let effective = effective_from_toml(
            "[acp]\ncommand = \"opencode.exe\"\nargs = \"acp\"\n\
             [provider]\napi_key = \"secret:MY_KEY\"\nisolate_home = \"on\"\n",
        );
        let mut host_env = BTreeMap::new();
        host_env.insert("Path".to_string(), r"C:\Windows\System32".to_string());
        host_env.insert("SystemRoot".to_string(), r"C:\Windows".to_string());
        host_env.insert("SystemDrive".to_string(), "C:".to_string());
        host_env.insert("ComSpec".to_string(), r"C:\Windows\cmd.exe".to_string());
        host_env.insert("UserProfile".to_string(), r"C:\Users\real".to_string());
        host_env.insert("OpenAI_Api_Key".to_string(), "sk-leak".to_string());

        let plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Opencode,
            command: r"C:\tools\opencode.exe",
            session_id: "ses_win",
            agent_home: Path::new(r"C:\state\agents\win"),
            effective: &effective,
            resolved_secrets: &BTreeMap::new(),
            memory_dir: None,
            metering_base_url: Some("http://127.0.0.1:8400/_hekma/runs/run_win"),
            custody_on: true,
            isolate_home: true,
            child_run_key: Some("hk_run_win_key"),
            host_env: &host_env,
            os: OsId::Windows,
        });

        assert!(plan.clear_env);
        assert_eq!(
            plan.env.get("PATH").map(String::as_str),
            Some(r"C:\Windows\System32")
        );
        assert_eq!(
            plan.env.get("SYSTEMROOT").map(String::as_str),
            Some(r"C:\Windows")
        );
        assert_eq!(plan.env.get("SYSTEMDRIVE").map(String::as_str), Some("C:"));
        assert_eq!(
            plan.env.get("COMSPEC").map(String::as_str),
            Some(r"C:\Windows\cmd.exe")
        );
        // `isolate_home` overwrites `UserProfile` without leaving a mixed-case duplicate.
        let profile_keys: Vec<&String> = plan
            .env
            .keys()
            .filter(|k| k.eq_ignore_ascii_case("USERPROFILE"))
            .collect();
        assert_eq!(profile_keys.len(), 1, "{:?}", plan.env);
        assert!(plan.env["USERPROFILE"].ends_with("isolated-home"));
        assert_eq!(
            plan.env.get("OPENAI_API_KEY").map(String::as_str),
            Some("hk_run_win_key")
        );
        assert!(!plan.env.contains_key("OpenAI_Api_Key"));
    }

    #[test]
    fn build_open_launch_with_custody_off_delivers_real_key_and_inherits_env() {
        let effective = effective_from_toml(
            "[acp]\ncommand = \"opencode\"\nargs = \"acp\"\n\
             [provider]\napi_key = \"secret:MY_KEY\"\ncustody = \"off\"\n\
             [agent]\nOPENCODE_CONFIG_CONTENT = \"{}\"\n",
        );
        let mut resolved = BTreeMap::new();
        resolved.insert("provider.api_key".to_string(), "sk-real-key".to_string());

        let plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Opencode,
            command: "opencode",
            session_id: "ses_xyz",
            agent_home: Path::new("/tmp/home2"),
            effective: &effective,
            resolved_secrets: &resolved,
            memory_dir: None,
            metering_base_url: Some("http://127.0.0.1:8400/_hekma/runs/run_02"),
            custody_on: false,
            isolate_home: false,
            child_run_key: None,
            host_env: &BTreeMap::new(),
            os: OsId::Linux,
        });

        assert!(!plan.clear_env);
        assert_eq!(
            plan.env.get("OPENAI_API_KEY").map(String::as_str),
            Some("sk-real-key")
        );
        assert_eq!(
            plan.env.get("OPENAI_BASE_URL").map(String::as_str),
            Some("http://127.0.0.1:8400/_hekma/runs/run_02")
        );
        assert!(!plan.env.contains_key("HEKMA_RUN_KEY"));
    }

    #[test]
    fn build_open_launch_unmetered_leaves_openai_vars_unset() {
        let effective = effective_from_toml("[acp]\ncommand = \"opencode\"\nargs = \"acp\"\n");
        let plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Opencode,
            command: "opencode",
            session_id: "ses_plain",
            agent_home: Path::new("/tmp/plain"),
            effective: &effective,
            resolved_secrets: &BTreeMap::new(),
            memory_dir: None,
            metering_base_url: None,
            custody_on: false,
            isolate_home: false,
            child_run_key: None,
            host_env: &BTreeMap::new(),
            os: OsId::Windows,
        });

        assert!(!plan.clear_env);
        assert!(!plan.env.contains_key("OPENAI_BASE_URL"));
        assert!(!plan.env.contains_key("OPENAI_API_KEY"));
        assert_eq!(isolated_home_vars(OsId::Windows)[0], "USERPROFILE");
    }

    #[test]
    fn parse_child_run_credentials_validates_both_fields() {
        let ok = json!({
            "run": { "run_id": "run_01ABC" },
            "credentials": { "run_key": "hk_run_xyz" }
        });
        assert_eq!(
            parse_child_run_credentials(Some(&ok)).unwrap(),
            ("run_01ABC".to_string(), "hk_run_xyz".to_string())
        );
        assert!(parse_child_run_credentials(None).is_err());
        assert!(parse_child_run_credentials(Some(&json!({}))).is_err());
        assert!(parse_child_run_credentials(Some(&json!({
            "run": { "run_id": "run_01ABC" }
        })))
        .is_err());
    }

    #[test]
    fn resolve_session_and_run_ids_prefer_start_doc_and_fall_back_for_older_hosts() {
        let doc = json!({ "run_id": "run_new", "acp_session_id": "ses_new" });
        assert_eq!(
            resolve_session_id("a", Some(&doc), || Some("ses_old".into())).as_deref(),
            Some("ses_new")
        );
        assert_eq!(
            resolve_run_id(Some(&doc), || Some("run_old".into())).as_deref(),
            Some("run_new")
        );
        // Older host omits both fields -> fallback runs.
        let older = json!({ "schema_version": 1 });
        assert_eq!(
            resolve_session_id("a", Some(&older), || Some("ses_fallback".into())).as_deref(),
            Some("ses_fallback")
        );
        assert_eq!(
            resolve_run_id(Some(&older), || Some("run_fallback".into())).as_deref(),
            Some("run_fallback")
        );
        assert_eq!(resolve_session_id("a", None, || None), None);
        assert_eq!(resolve_run_id(None, || None), None);
    }

    #[test]
    fn build_open_launch_uses_configured_cwd_over_agent_home() {
        let eff = effective_from_toml("cwd = \"/work/my-repo\"\n[acp]\ncommand = \"opencode\"\n");
        let plan = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Opencode,
            command: "opencode",
            session_id: "ses_1",
            agent_home: Path::new("/state/agents/coder"),
            effective: &eff,
            resolved_secrets: &BTreeMap::new(),
            memory_dir: None,
            metering_base_url: None,
            custody_on: false,
            isolate_home: false,
            child_run_key: None,
            host_env: &BTreeMap::new(),
            os: OsId::Macos,
        });
        assert_eq!(plan.cwd, PathBuf::from("/work/my-repo"));
        assert_eq!(plan.args.last().map(String::as_str), Some("/work/my-repo"));
    }

    #[test]
    fn child_run_guard_is_noop_without_live_host_and_idempotent() {
        let empty = tempfile::tempdir().unwrap();
        let mut guard = ChildRunGuard::new(
            empty.path().to_path_buf(),
            "run_dead".into(),
            "hk_run_test".into(),
        );
        // No host in `empty`: never auto-starts one, returns Ok(()).
        assert!(guard.try_close().is_ok());
        assert!(!empty.path().join("control.json").exists());
        // Second call is idempotent.
        assert!(guard.try_close().is_ok());
    }

    #[test]
    fn open_failed_formats_host_pid_and_stop_remediation() {
        let err = open_failed("coder", 9999, "boom".into());
        let text = err.to_string();
        assert!(text.contains("coder"), "{text}");
        assert!(text.contains("9999"), "{text}");
        assert!(text.contains("hekma agent stop coder"), "{text}");
        assert!(err.is::<AgentOpenFailed>());
    }

    #[test]
    fn open_app_profiles_cover_all_supported_agents_and_provider_env_vars() {
        for (cmd, expected) in [
            ("opencode", OpenAppProfile::Opencode),
            ("claude", OpenAppProfile::Claude),
            ("claude-agent-acp", OpenAppProfile::Claude),
            ("codex", OpenAppProfile::Codex),
            ("codex-acp", OpenAppProfile::Codex),
            ("gemini", OpenAppProfile::Gemini),
            ("aider", OpenAppProfile::Aider),
            ("goose", OpenAppProfile::Goose),
            ("hermes", OpenAppProfile::Hermes),
            ("hermes-acp", OpenAppProfile::Hermes),
        ] {
            let p = OpenAppProfile::from_command(cmd).expect(cmd);
            assert_eq!(p, expected, "{cmd}");
            let _ = p.default_provider_format();
            let _ = p.interactive_exec(cmd);
            let _ = p.launch_args("ses_1", Path::new("/work"));
            let _ = p.launch_args("", Path::new("/work"));
        }
        assert!(OpenAppProfile::from_command("unknown-tool").is_none());

        // resolve_open_profile for native claude and acp hermes kinds.
        let empty = effective_from_toml("");
        assert_eq!(
            resolve_open_profile("claude", Some(&empty)),
            Some((OpenAppProfile::Claude, "claude".to_string()))
        );
        let acp_hermes = effective_from_toml("[acp]\ncommand = \"hermes-acp\"\n");
        assert_eq!(
            resolve_open_profile("acp", Some(&acp_hermes)),
            Some((OpenAppProfile::Hermes, "hermes-acp".to_string()))
        );
        assert!(resolve_open_profile("mock", Some(&empty)).is_none());

        // provider_env_vars across openai, anthropic, gemini.
        assert_eq!(
            provider_env_vars(OpenAppProfile::Codex, &empty),
            ("OPENAI_BASE_URL", "OPENAI_API_KEY")
        );
        assert_eq!(
            provider_env_vars(OpenAppProfile::Claude, &empty),
            ("ANTHROPIC_BASE_URL", "ANTHROPIC_API_KEY")
        );
        assert_eq!(
            provider_env_vars(OpenAppProfile::Gemini, &empty),
            ("GOOGLE_GEMINI_BASE_URL", "GEMINI_API_KEY")
        );
        let override_cfg = effective_from_toml("[provider]\nformat = \"anthropic\"\n");
        assert_eq!(
            provider_env_vars(OpenAppProfile::Opencode, &override_cfg),
            ("ANTHROPIC_BASE_URL", "ANTHROPIC_API_KEY")
        );

        // check_supported_app across claude, unsupported kind, empty/valid/invalid acp.command.
        assert!(check_supported_app("c", "claude", Some(&empty)).is_ok());
        assert!(check_supported_app("m", "mock", Some(&empty)).is_err());
        assert!(check_supported_app("a1", "acp", Some(&empty)).is_ok());
        let ok_acp = effective_from_toml("[acp]\ncommand = \"codex-acp\"\n");
        assert!(check_supported_app("a2", "acp", Some(&ok_acp)).is_ok());
        let bad_acp = effective_from_toml("[acp]\ncommand = \"unknown-agent\"\n");
        assert!(check_supported_app("a3", "acp", Some(&bad_acp)).is_err());

        // build_open_launch with Claude model, custody on/off, isolate_home on Linux & Windows,
        // pass-through secrets, memory_dir, and custom cwd.
        let claude_cfg = effective_from_toml(
            "model = \"claude-sonnet-4-6\"\ncwd = \"/tmp/work\"\n[agent]\nFOO = \"bar\"\n",
        );
        let mut secrets = BTreeMap::new();
        secrets.insert("agent.FOO".to_string(), "secret-bar".to_string());
        secrets.insert("provider.api_key".to_string(), "real-api-key".to_string());
        let host_env = BTreeMap::from([("PATH".to_string(), "/usr/bin".to_string())]);
        let plan_custody = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Claude,
            command: "claude",
            session_id: "ses_abc",
            agent_home: Path::new("/tmp/home"),
            effective: &claude_cfg,
            resolved_secrets: &secrets,
            metering_base_url: Some("http://127.0.0.1:8400"),
            child_run_key: Some("hk_run_123"),
            memory_dir: Some(Path::new("/tmp/mem")),
            custody_on: true,
            isolate_home: true,
            os: OsId::Linux,
            host_env: &host_env,
        });
        assert!(plan_custody.clear_env);
        assert_eq!(
            plan_custody.env.get("ANTHROPIC_MODEL").map(String::as_str),
            Some("claude-sonnet-4-6")
        );
        assert_eq!(
            plan_custody
                .env
                .get("ANTHROPIC_API_KEY")
                .map(String::as_str),
            Some("hk_run_123")
        );
        assert_eq!(
            plan_custody.env.get("FOO").map(String::as_str),
            Some("secret-bar")
        );
        assert!(plan_custody.env.contains_key("XDG_CONFIG_HOME"));

        let plan_nocustody = build_open_launch(OpenLaunchInputs {
            profile: OpenAppProfile::Claude,
            command: "claude",
            session_id: "",
            agent_home: Path::new("/tmp/home"),
            effective: &claude_cfg,
            resolved_secrets: &secrets,
            metering_base_url: None,
            child_run_key: None,
            memory_dir: None,
            custody_on: false,
            isolate_home: true,
            os: OsId::Windows,
            host_env: &host_env,
        });
        assert!(!plan_nocustody.clear_env);
        assert_eq!(
            plan_nocustody
                .env
                .get("ANTHROPIC_API_KEY")
                .map(String::as_str),
            Some("real-api-key")
        );
        assert!(plan_nocustody.env.contains_key("USERPROFILE"));
    }
}
