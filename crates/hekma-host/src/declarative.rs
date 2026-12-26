//! Declarative GitOps fleet configuration (`hekma.toml`, Phase 4B / PR 4.4).
//!
//! Reconciles Policies (including opt-in catalog & window budgets), Bindings,
//! and Agent Instances idempotently at `hekma serve --config hekma.toml` boot
//! or via `hekma apply -f hekma.toml [--dry-run] [--json]`, and runs bounded
//! `pre_start` / `pre_stop` lifecycle hooks.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::alerts::AlertSinkConfig;

/// Top-level `hekma.toml` declarative fleet document.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarativeConfig {
    /// Standing Policies keyed by Policy name (`default` or named).
    #[serde(default)]
    pub policies: BTreeMap<String, DeclarativePolicy>,
    /// Shared Metering Proxy endpoint Bindings keyed by binding name.
    #[serde(default)]
    pub bindings: BTreeMap<String, DeclarativeBinding>,
    /// Supervised Agent Instances keyed by instance name.
    #[serde(default)]
    pub agents: BTreeMap<String, DeclarativeAgent>,
    /// Structured alerting sinks (webhooks, Slack, Discord).
    #[serde(default)]
    pub alerts: Vec<AlertSinkConfig>,
}

/// One `[policies.<name>]` block in `hekma.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarativePolicy {
    /// Bound-label selector (`key=value[,key=value...]`); omitted on `default`.
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub tokens_per_run: Option<u64>,
    #[serde(default)]
    pub tokens_cumulative: Option<u64>,
    #[serde(default)]
    pub dollars_per_run: Option<String>,
    #[serde(default)]
    pub dollars_cumulative: Option<String>,
    #[serde(default)]
    pub tokens_hourly: Option<u64>,
    #[serde(default)]
    pub tokens_daily: Option<u64>,
    #[serde(default)]
    pub tokens_monthly: Option<u64>,
    #[serde(default)]
    pub dollars_hourly: Option<String>,
    #[serde(default)]
    pub dollars_daily: Option<String>,
    #[serde(default)]
    pub dollars_monthly: Option<String>,
    #[serde(default)]
    pub binding_tokens_cumulative: Option<u64>,
    #[serde(default)]
    pub binding_dollars_cumulative: Option<String>,
    #[serde(default)]
    pub breach_action: Option<String>,
    #[serde(default)]
    pub scent_check: Option<String>,
    /// Optional opt-in pricing catalog name (`"builtin"`).
    #[serde(default)]
    pub load_catalog: Option<String>,
}

/// One `[bindings.<name>]` block in `hekma.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarativeBinding {
    pub prefix: String,
    pub upstream: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub custodied_key: Option<String>,
}

/// One `[agents.<name>]` block in `hekma.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarativeAgent {
    /// Native adapter kind (e.g. `"claude"`, `"acp"`, `"hermes"`).
    #[serde(default)]
    pub kind: Option<String>,
    /// Path to a custom adapter manifest TOML.
    #[serde(default)]
    pub manifest: Option<String>,
    /// Optional working directory (`cwd`).
    #[serde(default)]
    pub cwd: Option<String>,
    /// Optional restart policy (`"on-failure"`, `"always"`, `"never"`).
    #[serde(default)]
    pub restart_policy: Option<String>,
    /// Arbitrary instance config keys (`budget.*`, `cost.*`, `provider.*`, `agent.*`).
    #[serde(default)]
    pub config: BTreeMap<String, String>,
    /// Optional shell hook executed before starting this agent (30s timeout).
    #[serde(default)]
    pub pre_start: Option<String>,
    /// Optional shell hook executed before stopping this agent (30s timeout).
    #[serde(default)]
    pub pre_stop: Option<String>,
    /// Whether `hekma serve --config` should start this agent automatically.
    #[serde(default)]
    pub autostart: bool,
}

/// One planned or applied reconciliation action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyAction {
    pub resource: String,
    pub name: String,
    /// `"create"`, `"update"`, `"unchanged"`, or `"start"`.
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Result of reconciling a [`DeclarativeConfig`] against an [`Engine`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyReport {
    pub dry_run: bool,
    pub actions: Vec<ApplyAction>,
}

impl DeclarativeConfig {
    /// Parse and validate a `hekma.toml` string.
    pub fn parse_toml(raw: &str) -> Result<Self, String> {
        let cfg: Self =
            toml::from_str(raw).map_err(|e| format!("invalid hekma.toml configuration: {e}"))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Load and validate `hekma.toml` from disk.
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {e}", path.display()))?;
        Self::parse_toml(&raw)
    }

    fn validate(&self) -> Result<(), String> {
        for (name, policy) in &self.policies {
            if name != hekma_engine::DEFAULT_POLICY_NAME && policy.selector.is_none() {
                return Err(format!(
                    "policy `{name}` in hekma.toml must set `selector` (only `default` omits it)"
                ));
            }
            if let Some(sel) = &policy.selector {
                hekma_engine::Selector::parse(sel)
                    .map_err(|e| format!("policy `{name}` selector `{sel}`: {e}"))?;
            }
        }
        for (name, agent) in &self.agents {
            hekma_engine::InstanceName::new(name)
                .map_err(|e| format!("agent `{name}` in hekma.toml: {e}"))?;
            if agent.kind.is_none() && agent.manifest.is_none() {
                return Err(format!(
                    "agent `{name}` in hekma.toml must specify either `kind` or `manifest`"
                ));
            }
        }
        for (idx, alert) in self.alerts.iter().enumerate() {
            alert
                .validate()
                .map_err(|e| format!("alerts[{idx}] in hekma.toml: {e}"))?;
        }
        Ok(())
    }
}

fn parse_dollars_u64(label: &str, raw: &str) -> Result<u64, String> {
    let m = hekma_engine::parse_dollars_to_micros(raw).map_err(|e| format!("{label}: {e}"))?;
    u64::try_from(m.get()).map_err(|_| format!("{label}: must be non-negative"))
}

/// Reconcile `cfg` idempotently against `engine`. When `dry_run` is `true`,
/// computes the exact diff actions without mutating engine state.
pub async fn apply_declarative(
    engine: &hekma_engine::Engine,
    cfg: &DeclarativeConfig,
    dry_run: bool,
) -> Result<ApplyReport, String> {
    let mut actions = Vec::new();

    // 1. Policies (and optional catalog + rolling window limits).
    let existing_policies = engine
        .policies()
        .await
        .map_err(|e| format!("could not list policies: {e}"))?;
    for (name, spec) in &cfg.policies {
        let selector = spec
            .selector
            .as_deref()
            .map(|s| hekma_engine::Selector::parse(s).map_err(|e| e.to_string()))
            .transpose()?;
        let breach_action = spec
            .breach_action
            .as_deref()
            .map(|s| {
                s.parse::<hekma_engine::BreachAction>()
                    .map_err(|e| e.to_string())
            })
            .transpose()?;
        let scent_check = spec
            .scent_check
            .as_deref()
            .map(|s| {
                hekma_engine::ScentCheckMode::from_wire(s)
                    .ok_or_else(|| format!("policy `{name}`: unknown scent_check `{s}`"))
            })
            .transpose()?;
        let limits = hekma_engine::PolicyLimits {
            tokens_per_run: spec.tokens_per_run,
            tokens_cumulative: spec.tokens_cumulative,
            dollars_per_run_micros: spec
                .dollars_per_run
                .as_deref()
                .map(|v| parse_dollars_u64("dollars_per_run", v))
                .transpose()?,
            dollars_cumulative_micros: spec
                .dollars_cumulative
                .as_deref()
                .map(|v| parse_dollars_u64("dollars_cumulative", v))
                .transpose()?,
            breach_action,
            scent_check,
            rate: None,
        };
        let exists = existing_policies.iter().any(|p| p.name == *name);
        let change = hekma_engine::PolicyChange {
            name: name.clone(),
            selector,
            set: limits,
            clear: Vec::new(),
            rates: BTreeMap::new(),
        };
        let already_matches = existing_policies
            .iter()
            .find(|p| p.name == *name)
            .is_some_and(|p| {
                p.selector == change.selector
                    && (change.set.tokens_per_run.is_none()
                        || p.limits.tokens_per_run == change.set.tokens_per_run)
                    && (change.set.tokens_cumulative.is_none()
                        || p.limits.tokens_cumulative == change.set.tokens_cumulative)
                    && (change.set.dollars_per_run_micros.is_none()
                        || p.limits.dollars_per_run_micros == change.set.dollars_per_run_micros)
                    && (change.set.dollars_cumulative_micros.is_none()
                        || p.limits.dollars_cumulative_micros
                            == change.set.dollars_cumulative_micros)
                    && (change.set.breach_action.is_none()
                        || p.limits.breach_action == change.set.breach_action)
                    && (change.set.scent_check.is_none()
                        || p.limits.scent_check == change.set.scent_check)
            });

        if !exists {
            if !dry_run {
                engine
                    .create_policy(change, false)
                    .await
                    .map_err(|e| format!("create policy `{name}`: {e}"))?;
            }
            actions.push(ApplyAction {
                resource: "policy".into(),
                name: name.clone(),
                action: "create".into(),
                detail: None,
            });
        } else if !already_matches {
            if !dry_run {
                engine
                    .change_policy(change, false)
                    .await
                    .map_err(|e| format!("update policy `{name}`: {e}"))?;
            }
            actions.push(ApplyAction {
                resource: "policy".into(),
                name: name.clone(),
                action: "update".into(),
                detail: None,
            });
        } else {
            actions.push(ApplyAction {
                resource: "policy".into(),
                name: name.clone(),
                action: "unchanged".into(),
                detail: None,
            });
        }

        if let Some(catalog) = &spec.load_catalog {
            let outcome = engine
                .load_pricing_catalog(name, catalog, false, dry_run)
                .await
                .map_err(|e| format!("load catalog `{catalog}` into `{name}`: {e}"))?;
            if outcome.added > 0 || outcome.updated > 0 {
                actions.push(ApplyAction {
                    resource: "policy-catalog".into(),
                    name: format!("{name}:{catalog}"),
                    action: "update".into(),
                    detail: Some(format!(
                        "{} added, {} updated",
                        outcome.added, outcome.updated
                    )),
                });
            }
        }

        let mut wb = hekma_engine::WindowBudget::none();
        wb.hourly_tokens = spec.tokens_hourly;
        wb.daily_tokens = spec.tokens_daily;
        wb.monthly_tokens = spec.tokens_monthly;
        wb.hourly_dollars_micros = spec
            .dollars_hourly
            .as_deref()
            .map(|v| parse_dollars_u64("dollars_hourly", v).map(|m| hekma_engine::Micros(m as i64)))
            .transpose()?;
        wb.daily_dollars_micros = spec
            .dollars_daily
            .as_deref()
            .map(|v| parse_dollars_u64("dollars_daily", v).map(|m| hekma_engine::Micros(m as i64)))
            .transpose()?;
        wb.monthly_dollars_micros = spec
            .dollars_monthly
            .as_deref()
            .map(|v| {
                parse_dollars_u64("dollars_monthly", v).map(|m| hekma_engine::Micros(m as i64))
            })
            .transpose()?;
        wb.binding_cumulative_tokens = spec.binding_tokens_cumulative;
        wb.binding_cumulative_dollars_micros = spec
            .binding_dollars_cumulative
            .as_deref()
            .map(|v| {
                parse_dollars_u64("binding_dollars_cumulative", v)
                    .map(|m| hekma_engine::Micros(m as i64))
            })
            .transpose()?;
        if wb.is_set() {
            let current = if exists {
                engine.get_policy_window_limits(name).await.ok()
            } else {
                None
            };
            if current.as_ref() != Some(&wb) {
                if !dry_run {
                    engine
                        .set_policy_window_limits(name, wb)
                        .await
                        .map_err(|e| format!("set window limits on `{name}`: {e}"))?;
                }
                actions.push(ApplyAction {
                    resource: "policy-window-limits".into(),
                    name: name.clone(),
                    action: "update".into(),
                    detail: None,
                });
            }
        }
    }

    // 2. Bindings.
    let existing_bindings = engine
        .bindings(None, 500)
        .await
        .map_err(|e| format!("could not list bindings: {e}"))?;
    for (name, spec) in &cfg.bindings {
        let labels: Vec<(String, String)> = spec
            .labels
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let existing = existing_bindings.iter().find(|b| b.name == *name);
        match existing {
            None => {
                if !dry_run {
                    let bspec = hekma_engine::BindingSpec {
                        name: name.clone(),
                        prefix: spec.prefix.clone(),
                        upstream: spec.upstream.clone(),
                        labels,
                        custodied_key: spec.custodied_key.clone(),
                        identity_headers: None,
                    };
                    engine
                        .create_binding(bspec)
                        .await
                        .map_err(|e| format!("create binding `{name}`: {e}"))?;
                }
                actions.push(ApplyAction {
                    resource: "binding".into(),
                    name: name.clone(),
                    action: "create".into(),
                    detail: None,
                });
            }
            Some(current) => {
                let mut cur_labels = current.labels.clone();
                cur_labels.sort();
                let mut want_labels = labels.clone();
                want_labels.sort();
                let changed = current.prefix != spec.prefix
                    || current.upstream != spec.upstream
                    || current.custodied_key != spec.custodied_key
                    || cur_labels != want_labels;
                if changed {
                    if !dry_run {
                        let patch = hekma_engine::BindingPatch {
                            prefix: Some(spec.prefix.clone()),
                            upstream: Some(spec.upstream.clone()),
                            labels: Some(labels),
                            custodied_key: spec.custodied_key.clone().map(Some),
                            identity_headers: None,
                        };
                        engine
                            .update_binding(name, patch)
                            .await
                            .map_err(|e| format!("update binding `{name}`: {e}"))?;
                    }
                    actions.push(ApplyAction {
                        resource: "binding".into(),
                        name: name.clone(),
                        action: "update".into(),
                        detail: None,
                    });
                } else {
                    actions.push(ApplyAction {
                        resource: "binding".into(),
                        name: name.clone(),
                        action: "unchanged".into(),
                        detail: None,
                    });
                }
            }
        }
    }

    // 3. Agents.
    let existing_agents = engine
        .list()
        .await
        .map_err(|e| format!("could not list agents: {e}"))?;
    for (name, spec) in &cfg.agents {
        let exists = existing_agents
            .iter()
            .any(|a| a.name.as_str() == name.as_str());
        if !exists {
            let adapter = if let Some(kind) = &spec.kind {
                hekma_engine::AdapterRef::Native(kind.clone())
            } else if let Some(manifest) = &spec.manifest {
                hekma_engine::AdapterRef::Manifest(Path::new(manifest).to_path_buf())
            } else {
                return Err(format!("agent `{name}` missing `kind` or `manifest`"));
            };
            if !dry_run {
                engine
                    .register_with_adapter(name, &adapter)
                    .await
                    .map_err(|e| format!("register agent `{name}`: {e}"))?;
            }
            actions.push(ApplyAction {
                resource: "agent".into(),
                name: name.clone(),
                action: "create".into(),
                detail: None,
            });
        } else {
            actions.push(ApplyAction {
                resource: "agent".into(),
                name: name.clone(),
                action: "unchanged".into(),
                detail: None,
            });
        }

        // Apply config keys + cwd + restart_policy.
        if !dry_run {
            if let Some(cwd) = &spec.cwd {
                engine
                    .set_config(name, "cwd", cwd)
                    .await
                    .map_err(|e| format!("agent `{name}` cwd: {e}"))?;
            }
            if let Some(rp) = &spec.restart_policy {
                let parsed = hekma_engine::RestartPolicy::from_wire(rp).ok_or_else(|| {
                    format!(
                        "agent `{name}` restart_policy `{rp}`: expected `never` or `on-failure`"
                    )
                })?;
                engine
                    .set_restart_policy(name, parsed)
                    .await
                    .map_err(|e| format!("agent `{name}` restart_policy: {e}"))?;
            }
            for (k, v) in &spec.config {
                engine
                    .set_config(name, k, v)
                    .await
                    .map_err(|e| format!("agent `{name}` config `{k}`: {e}"))?;
            }
            if spec.autostart {
                if let Some(hook) = &spec.pre_start {
                    let hook = hook.clone();
                    let cwd = spec
                        .cwd
                        .as_deref()
                        .map(std::path::PathBuf::from)
                        .unwrap_or_else(|| std::path::PathBuf::from("."));
                    tokio::task::spawn_blocking(move || {
                        run_lifecycle_hook("pre_start", &hook, &cwd)
                    })
                    .await
                    .map_err(|e| format!("agent `{name}` pre_start task failed: {e}"))??;
                }
                match engine.start(name).await {
                    Ok(_) => actions.push(ApplyAction {
                        resource: "agent".into(),
                        name: name.clone(),
                        action: "start".into(),
                        detail: None,
                    }),
                    Err(hekma_engine::EngineError::InvalidTransition(_)) => {
                        // Already running — idempotent.
                    }
                    Err(err) => {
                        return Err(format!("start agent `{name}`: {err}"));
                    }
                }
            }
        }
    }

    Ok(ApplyReport { dry_run, actions })
}

/// Run a bounded (30s) `pre_start` or `pre_stop` shell hook cleanly.
pub fn run_lifecycle_hook(phase: &str, command: &str, cwd: &Path) -> Result<(), String> {
    let mut cmd = if matches!(hekma_engine::OsId::current(), hekma_engine::OsId::Windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", command]);
        c
    } else {
        let mut c = std::process::Command::new("sh");
        c.args(["-c", command]);
        c
    };
    cmd.current_dir(cwd)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("{phase} hook could not spawn: {e}"))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(format!(
                    "{phase} hook exited with status {}",
                    status.code().unwrap_or(-1)
                ));
            }
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{phase} hook timed out after 30s"));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("{phase} hook wait failed: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarative_config_parses_dry_runs_and_applies_idempotently() {
        let raw = r#"
[policies.default]
breach_action = "warn"
dollars_daily = "25.00"
load_catalog = "builtin"

[policies.team_core]
selector = "team=core"
tokens_per_run = 50000
breach_action = "block"

[bindings.openai_team]
prefix = "/openai"
upstream = "https://api.openai.com"
labels = { team = "core" }

[[alerts]]
kind = "webhook"
url = "https://hooks.example.com/hekma"
events = ["breach", "crash_loop"]
"#;
        let cfg = DeclarativeConfig::parse_toml(raw).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let engine = hekma_engine::Engine::open(Some(dir.path().to_path_buf())).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();

        rt.block_on(async {
            // Dry run writes nothing.
            let plan = apply_declarative(&engine, &cfg, true).await.unwrap();
            assert!(plan.dry_run);
            assert!(plan
                .actions
                .iter()
                .any(|a| a.name == "team_core" && a.action == "create"));
            assert!(engine.policy("team_core").await.is_err());

            // Real apply creates policy, catalog, window limits, and binding.
            let applied = apply_declarative(&engine, &cfg, false).await.unwrap();
            assert!(!applied.dry_run);
            assert!(engine.policy("team_core").await.is_ok());
            assert!(!engine.policy("default").await.unwrap().rates.is_empty());
            let wl = engine.get_policy_window_limits("default").await.unwrap();
            assert_eq!(
                wl.daily_dollars_micros,
                Some(hekma_engine::Micros(25_000_000))
            );
            assert_eq!(engine.bindings(None, 500).await.unwrap().len(), 1);

            // Second apply is 100% idempotent (all unchanged).
            let second = apply_declarative(&engine, &cfg, false).await.unwrap();
            assert!(
                second.actions.iter().all(|a| a.action == "unchanged"),
                "second apply should be unchanged, got: {:?}",
                second.actions
            );
        });
    }

    #[test]
    fn lifecycle_hook_runs_and_reports_nonzero_exit() {
        let dir = tempfile::tempdir().unwrap();
        // `echo ok` and `exit 7` work identically under both `sh -c` and `cmd /C`.
        assert!(run_lifecycle_hook("pre_start", "echo ok", dir.path()).is_ok());
        let err = run_lifecycle_hook("pre_start", "exit 7", dir.path()).unwrap_err();
        assert!(err.contains("7"), "{err}");
    }

    #[test]
    fn declarative_validation_rejects_bad_configs_and_reconciles_updates_and_agents() {
        // Policy without selector (other than default) rejected.
        assert!(DeclarativeConfig::parse_toml("[policies.bad]\ntokens_per_run = 10\n").is_err());
        // Agent without kind or manifest rejected.
        assert!(DeclarativeConfig::parse_toml("[agents.empty]\nautostart = false\n").is_err());
        // Invalid alert URL rejected.
        assert!(DeclarativeConfig::parse_toml(
            "[[alerts]]\nkind = \"webhook\"\nurl = \"http://remote.example/hook\"\n"
        )
        .is_err());

        // load_file reads from disk and fails cleanly on missing path.
        let dir = tempfile::tempdir().unwrap();
        assert!(DeclarativeConfig::load_file(&dir.path().join("missing.toml")).is_err());
        let cfg_path = dir.path().join("hekma.toml");
        std::fs::write(
            &cfg_path,
            r#"
[policies.default]
tokens_hourly = 1000
tokens_daily = 5000
tokens_monthly = 50000
dollars_hourly = "1.00"
dollars_daily = "10.00"
dollars_monthly = "100.00"
binding_tokens_cumulative = 100000
binding_dollars_cumulative = "250.00"
scent_check = "shadow"

[bindings.b1]
prefix = "/b1"
upstream = "https://api.openai.com"
labels = { env = "dev" }

[agents.bot]
kind = "mock"
restart_policy = "never"
config = { model = "gpt-4o" }
pre_start = "echo starting"
"#,
        )
        .unwrap();
        let cfg = DeclarativeConfig::load_file(&cfg_path).unwrap();
        let engine = hekma_engine::Engine::open(Some(dir.path().to_path_buf())).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let r1 = apply_declarative(&engine, &cfg, false).await.unwrap();
            assert!(r1
                .actions
                .iter()
                .any(|a| a.resource == "agent" && a.action == "create"));

            // Changing binding labels triggers a binding update; updating agent
            // config updates effective_config.
            let mut updated = cfg.clone();
            updated
                .bindings
                .get_mut("b1")
                .unwrap()
                .labels
                .insert("env".into(), "prod".into());
            updated
                .agents
                .get_mut("bot")
                .unwrap()
                .config
                .insert("model".into(), "gpt-4.1".into());
            let r2 = apply_declarative(&engine, &updated, false).await.unwrap();
            assert!(r2
                .actions
                .iter()
                .any(|a| a.resource == "binding" && a.action == "update"));
            let eff = engine
                .effective_config("bot", hekma_engine::ConfigLayer::empty())
                .await
                .unwrap();
            assert_eq!(
                eff.get("model").map(|v| v.display()),
                Some("gpt-4.1".into())
            );

            // Enabling autostart runs the pre_start hook and surfaces start errors cleanly.
            updated.agents.get_mut("bot").unwrap().autostart = true;
            let start_err = apply_declarative(&engine, &updated, false)
                .await
                .unwrap_err();
            assert!(start_err.contains("start agent `bot`"), "{start_err}");
        });

        // Exercise validation error paths in DeclarativeConfig::parse_toml and apply_declarative.
        for bad in [
            "[policies.p1]\nbreach_action = \"warn\"\n",
            "[policies.p1]\nselector = \"bad selector==\"\n",
            "[agents.\"BAD NAME\"]\nkind = \"mock\"\n",
            "[agents.a1]\nautostart = false\n",
            "[[alerts]]\nkind = \"pagerduty\"\nurl = \"https://example.com\"\n",
            "[[alerts]]\nkind = \"slack\"\nurl = \"ftp://example.com\"\n",
        ] {
            assert!(
                DeclarativeConfig::parse_toml(bad).is_err(),
                "expected invalid declarative TOML to fail: {bad}"
            );
        }
        for bad_apply in [
            "[policies.default]\nbreach_action = \"explode\"\n",
            "[policies.default]\nscent_check = \"bogus\"\n",
            "[policies.default]\ndollars_per_run = \"not-money\"\n",
        ] {
            let parsed = DeclarativeConfig::parse_toml(bad_apply).unwrap();
            assert!(
                rt.block_on(apply_declarative(&engine, &parsed, true))
                    .is_err(),
                "expected apply_declarative to reject: {bad_apply}"
            );
        }
    }
}
