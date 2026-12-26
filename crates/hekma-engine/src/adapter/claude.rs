//! First-party native Claude Code CLI adapter (`--kind claude`, Phase 2B /
//! Ruling A2).
//!
//! Supervises the `claude` CLI directly using persistent streaming JSON
//! (`claude -p --input-format stream-json --output-format stream-json
//! --verbose`, plus `--resume <session_id>` when a prior session id is
//! persisted), injecting `ANTHROPIC_BASE_URL` (pointing at Hekma's streaming
//! Anthropic SSE metering proxy when `metering.upstream_base_url` is set),
//! `ANTHROPIC_API_KEY` (when `provider.api_key` is set; omitted for OAuth/Max
//! subscription logins under `provider.custody = off`), and `ANTHROPIC_MODEL`.

use std::collections::BTreeMap;

use hekma_adapter_api::{
    AgentAdapter, Capability, CapabilityDeclaration, ConfigMapping, ConfigTarget, MeteringSource,
    OsId, SupportLevel,
};
use serde_json::{json, Value};

use crate::adapter::StartLaunch;
use crate::domain::EffectiveConfig;

/// The built-in kind name for the native Claude Code adapter.
pub const CLAUDE_KIND: &str = "claude";

/// Default executable name for Claude Code CLI.
pub const CLAUDE_EXEC: &str = "claude";

/// Env var targets mapped by `BuiltinClaude`.
pub const CLAUDE_BASE_URL_ENV_VAR: &str = "ANTHROPIC_BASE_URL";
pub const CLAUDE_API_KEY_ENV_VAR: &str = "ANTHROPIC_API_KEY";
pub const CLAUDE_MODEL_ENV_VAR: &str = "ANTHROPIC_MODEL";

/// Whether `kind` is the built-in native Claude Code adapter.
pub(crate) fn is_claude_kind(kind: &str) -> bool {
    kind == CLAUDE_KIND
}

/// Resolve the active metering source for a `claude` instance:
/// `"engine-observed"` when `metering.upstream_base_url` is configured, else
/// `"self-reported"` (using Claude's `stream-json` `result.usage` frames).
pub(crate) fn resolve_claude_metering_source(effective: &EffectiveConfig) -> &'static str {
    if crate::domain::config::resolve_upstream_base_url(effective).is_some() {
        "engine-observed"
    } else {
        "self-reported"
    }
}

/// Build the launch specification for a `claude` instance, honoring optional
/// `claude.command` override and `--resume <session_id>` persistence.
pub(crate) fn resolve_claude_launch(
    effective: &EffectiveConfig,
    resume_session: Option<&str>,
) -> StartLaunch {
    let exec = effective
        .value(crate::domain::config::CLAUDE_COMMAND_KEY)
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(CLAUDE_EXEC)
        .to_string();
    let mut args = vec![
        "-p".to_string(),
        "--input-format".to_string(),
        "stream-json".to_string(),
        "--output-format".to_string(),
        "stream-json".to_string(),
        "--verbose".to_string(),
    ];
    if let Some(session_id) = resume_session.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--resume".to_string());
        args.push(session_id.to_string());
    }
    StartLaunch {
        exec,
        args,
        env: BTreeMap::new(),
    }
}

/// Encode a single user prompt turn for Claude CLI's `--input-format
/// stream-json` stdin protocol (one JSON line terminated by `\n`).
pub fn encode_user_turn(text: &str) -> String {
    let payload = json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": text,
        }
    });
    let mut line = serde_json::to_string(&payload).expect("json! always serializes");
    line.push('\n');
    line
}

/// Extracted metadata from a single Claude CLI `stream-json` stdout line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClaudeStreamEvent {
    /// Session UUID reported on `system`/`init` or `result` frames.
    pub session_id: Option<String>,
    /// Inclusive `(input_tokens, output_tokens, cached_tokens)` from a `result`
    /// frame (normalized from Anthropic's exclusive `input_tokens` + cache
    /// counters).
    pub usage: Option<(u64, u64, u64)>,
    /// Clean human-readable display text for `hekma agent logs`, if the line
    /// carries user-visible output.
    pub display_text: Option<String>,
}

/// Parse one Claude CLI `stream-json` stdout line. Returns `None` if the line
/// is not a JSON object with a recognized Claude `stream-json` `type`.
pub fn parse_stream_json_line(line: &str) -> Option<ClaudeStreamEvent> {
    let trimmed = line.trim();
    if !trimmed.starts_with('{') {
        return None;
    }
    let val: Value = serde_json::from_str(trimmed).ok()?;
    let obj = val.as_object()?;
    let kind = obj.get("type").and_then(Value::as_str)?;
    let mut event = ClaudeStreamEvent {
        session_id: obj
            .get("session_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        ..ClaudeStreamEvent::default()
    };

    match kind {
        "system" => {
            let subtype = obj.get("subtype").and_then(Value::as_str).unwrap_or("");
            if subtype == "init" {
                let model = obj
                    .get("model")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty());
                event.display_text = Some(match (&event.session_id, model) {
                    (Some(sid), Some(m)) => format!("[claude init] session={sid} model={m}"),
                    (Some(sid), None) => format!("[claude init] session={sid}"),
                    _ => "[claude init]".to_string(),
                });
            }
            Some(event)
        }
        "assistant" => {
            let mut parts: Vec<String> = Vec::new();
            if let Some(blocks) = obj
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_array)
            {
                for block in blocks {
                    match block.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            if let Some(t) = block.get("text").and_then(Value::as_str) {
                                if !t.is_empty() {
                                    parts.push(t.to_string());
                                }
                            }
                        }
                        Some("thinking") => {
                            if let Some(t) = block.get("thinking").and_then(Value::as_str) {
                                if !t.is_empty() {
                                    parts.push(format!("[thought] {t}"));
                                }
                            }
                        }
                        Some("tool_use") => {
                            let name = block.get("name").and_then(Value::as_str).unwrap_or("tool");
                            parts.push(format!("[tool] {name}"));
                        }
                        _ => {}
                    }
                }
            }
            if !parts.is_empty() {
                event.display_text = Some(parts.join("\n"));
            }
            Some(event)
        }
        "result" => {
            if let Some(usage) = obj.get("usage") {
                event.usage = parse_anthropic_result_usage(usage);
            }
            let subtype = obj.get("subtype").and_then(Value::as_str).unwrap_or("done");
            let is_err = obj
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let result_text = obj
                .get("result")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            event.display_text = Some(if is_err {
                match result_text {
                    Some(msg) => format!("[claude error: {subtype}] {msg}"),
                    None => format!("[claude error: {subtype}]"),
                }
            } else {
                format!("[claude turn complete: {subtype}]")
            });
            Some(event)
        }
        _ => None,
    }
}

fn parse_anthropic_result_usage(usage: &Value) -> Option<(u64, u64, u64)> {
    let base = usage.get("input_tokens")?.as_u64()?;
    let output = usage.get("output_tokens")?.as_u64()?;
    let creation = match usage.get("cache_creation_input_tokens") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64()?,
    };
    let read = match usage.get("cache_read_input_tokens") {
        None | Some(Value::Null) => 0,
        Some(v) => v.as_u64()?,
    };
    let input = base.checked_add(creation)?.checked_add(read)?;
    Some((input, output, read))
}

/// The engine's built-in first-party Claude Code adapter (`--kind claude`).
#[derive(Clone, Debug)]
pub(crate) struct BuiltinClaude {
    capabilities: CapabilityDeclaration,
}

impl BuiltinClaude {
    pub(crate) fn new() -> Self {
        let capabilities = CapabilityDeclaration::new()
            .with(Capability::Pause, OsId::Linux, SupportLevel::Guaranteed)
            .with(Capability::Pause, OsId::Macos, SupportLevel::Guaranteed)
            .with(Capability::Pause, OsId::Windows, SupportLevel::BestEffort)
            .with(
                Capability::Interaction,
                OsId::Linux,
                SupportLevel::Guaranteed,
            )
            .with(
                Capability::Interaction,
                OsId::Macos,
                SupportLevel::Guaranteed,
            )
            .with(
                Capability::Interaction,
                OsId::Windows,
                SupportLevel::Guaranteed,
            );
        Self { capabilities }
    }
}

impl AgentAdapter for BuiltinClaude {
    fn kind(&self) -> &str {
        CLAUDE_KIND
    }

    fn capabilities(&self) -> &CapabilityDeclaration {
        &self.capabilities
    }

    fn metering_source(&self) -> MeteringSource {
        MeteringSource::SelfReported
    }

    fn config_mapping(&self) -> ConfigMapping {
        ConfigMapping::new()
            .with(
                crate::domain::METERING_BASE_URL_KEY,
                ConfigTarget::env(CLAUDE_BASE_URL_ENV_VAR),
            )
            .with(
                crate::domain::config::PROVIDER_API_KEY_KEY,
                ConfigTarget::env(CLAUDE_API_KEY_ENV_VAR),
            )
            .with("model", ConfigTarget::env(CLAUDE_MODEL_ENV_VAR))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConfigLayer, SourceLayer};

    fn effective(toml_text: &str) -> EffectiveConfig {
        let layer = ConfigLayer::parse(SourceLayer::Instance, "<test>", toml_text).unwrap();
        crate::domain::resolve([
            ConfigLayer::empty(),
            ConfigLayer::empty(),
            layer,
            ConfigLayer::empty(),
        ])
    }

    #[test]
    fn resolve_claude_launch_defaults_and_honors_command_and_resume() {
        let cfg = effective("");
        let launch = resolve_claude_launch(&cfg, None);
        assert_eq!(launch.exec, "claude");
        assert_eq!(
            launch.args,
            vec![
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose"
            ]
        );

        let custom = effective("claude.command = \"/usr/local/bin/claude-dev\"\n");
        let resumed = resolve_claude_launch(&custom, Some("sess-uuid-42"));
        assert_eq!(resumed.exec, "/usr/local/bin/claude-dev");
        assert!(resumed
            .args
            .ends_with(&["--resume".to_string(), "sess-uuid-42".to_string()]));
    }

    #[test]
    fn encode_user_turn_produces_single_valid_json_line() {
        let line = encode_user_turn("fix\nthe bug");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);
        let parsed: Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(parsed["type"], "user");
        assert_eq!(parsed["message"]["role"], "user");
        assert_eq!(parsed["message"]["content"], "fix\nthe bug");
    }

    #[test]
    fn parse_stream_json_extracts_session_text_and_normalized_usage() {
        let init = parse_stream_json_line(
            r#"{"type":"system","subtype":"init","session_id":"uuid-123","model":"claude-sonnet-4-6"}"#,
        )
        .unwrap();
        assert_eq!(init.session_id.as_deref(), Some("uuid-123"));
        assert_eq!(
            init.display_text.as_deref(),
            Some("[claude init] session=uuid-123 model=claude-sonnet-4-6")
        );

        let assistant = parse_stream_json_line(
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"All tests pass."},{"type":"tool_use","name":"Bash"}]}}"#,
        )
        .unwrap();
        assert_eq!(
            assistant.display_text.as_deref(),
            Some("All tests pass.\n[tool] Bash")
        );

        let result = parse_stream_json_line(
            r#"{"type":"result","subtype":"success","session_id":"uuid-123","usage":{"input_tokens":20,"cache_creation_input_tokens":5,"cache_read_input_tokens":15,"output_tokens":42}}"#,
        )
        .unwrap();
        assert_eq!(result.session_id.as_deref(), Some("uuid-123"));
        assert_eq!(result.usage, Some((40, 42, 15)));
        assert_eq!(
            result.display_text.as_deref(),
            Some("[claude turn complete: success]")
        );

        assert!(parse_stream_json_line("plain non-json text").is_none());
    }

    #[test]
    fn builtin_claude_adapter_and_remaining_stream_json_branches_behave_honestly() {
        assert!(is_claude_kind("claude"));
        assert!(!is_claude_kind("acp"));

        let no_upstream = effective("");
        assert_eq!(
            resolve_claude_metering_source(&no_upstream),
            "self-reported"
        );
        let with_upstream =
            effective("[metering]\nupstream_base_url = \"https://api.anthropic.com\"\n");
        assert_eq!(
            resolve_claude_metering_source(&with_upstream),
            "engine-observed"
        );

        let adapter = BuiltinClaude::new();
        assert_eq!(adapter.kind(), "claude");
        assert_eq!(adapter.metering_source(), MeteringSource::SelfReported);
        assert_eq!(
            adapter
                .capabilities()
                .support(hekma_adapter_api::Capability::Interaction, OsId::Linux),
            SupportLevel::Guaranteed
        );
        let mapping = adapter.config_mapping();
        assert!(mapping
            .target(crate::domain::METERING_BASE_URL_KEY)
            .is_some());
        assert!(mapping
            .target(crate::domain::config::PROVIDER_API_KEY_KEY)
            .is_some());
        assert!(mapping.target("model").is_some());

        // system/init variants: session only, no session/model, non-init subtype.
        let init_sid =
            parse_stream_json_line(r#"{"type":"system","subtype":"init","session_id":"s-1"}"#)
                .unwrap();
        assert_eq!(
            init_sid.display_text.as_deref(),
            Some("[claude init] session=s-1")
        );
        let init_bare = parse_stream_json_line(r#"{"type":"system","subtype":"init"}"#).unwrap();
        assert_eq!(init_bare.display_text.as_deref(), Some("[claude init]"));
        let sys_other = parse_stream_json_line(r#"{"type":"system","subtype":"hook"}"#).unwrap();
        assert_eq!(sys_other.display_text, None);

        // assistant thinking block + unknown block + empty text.
        let thought = parse_stream_json_line(
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"plan step"},{"type":"text","text":""},{"type":"other"}]}}"#,
        )
        .unwrap();
        assert_eq!(thought.display_text.as_deref(), Some("[thought] plan step"));

        // result error with message and without message, plus null/absent cache fields.
        let err_msg = parse_stream_json_line(
            r#"{"type":"result","subtype":"error","is_error":true,"result":"rate limited","usage":{"input_tokens":10,"output_tokens":0,"cache_creation_input_tokens":null}}"#,
        )
        .unwrap();
        assert_eq!(
            err_msg.display_text.as_deref(),
            Some("[claude error: error] rate limited")
        );
        assert_eq!(err_msg.usage, Some((10, 0, 0)));

        let err_bare = parse_stream_json_line(
            r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#,
        )
        .unwrap();
        assert_eq!(
            err_bare.display_text.as_deref(),
            Some("[claude error: error_during_execution]")
        );
        assert!(parse_stream_json_line(r#"{"type":"unknown_event"}"#).is_none());
    }
}
