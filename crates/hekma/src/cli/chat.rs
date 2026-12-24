//! Human-readable decoding for ACP JSON-RPC & Claude Code `stream-json` logs,
//! interactive approval CLI verbs (`hekma agent approvals`, `hekma agent approve`),
//! and the interactive single-agent chat REPL (`hekma agent chat <name>`).

use std::error::Error;
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

use hekma_engine::{Engine, LifecycleState, LogStream};
use serde_json::{json, Value};

use super::agent::{host_holds_live_capture, route, state_root};
use super::host_client::{segment, HostClient};
use crate::error::AgentNotRunning;
use crate::ui;

/// Result of decoding one `agent-out` log line for human display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DecodedLog {
    /// Decoded human-readable text to display instead of raw JSON.
    Text(String),
    /// Protocol bookkeeping line with no human-facing text (skip unless `--raw`).
    Silent,
    /// Not an ACP/Claude JSON protocol line: render verbatim.
    Passthrough,
}

/// Decode one `agent-out` line from an ACP JSON-RPC or Claude Code
/// `stream-json` agent into human-readable text. Plain text and unrelated JSON
/// return [`DecodedLog::Passthrough`].
pub(crate) fn decode_agent_line(raw: &str) -> DecodedLog {
    let trimmed = raw.trim();
    if !trimmed.starts_with('{') {
        return DecodedLog::Passthrough;
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return DecodedLog::Passthrough;
    };
    let Some(obj) = val.as_object() else {
        return DecodedLog::Passthrough;
    };

    // 1. ACP JSON-RPC 2.0 frames.
    if obj.get("jsonrpc").and_then(Value::as_str) == Some("2.0") {
        if let Some(method) = obj.get("method").and_then(Value::as_str) {
            if method == "session/update" {
                return decode_acp_session_update(obj.get("params"));
            }
            if method == "session/request_permission" {
                let title = val
                    .pointer("/params/toolCall/title")
                    .or_else(|| val.pointer("/params/title"))
                    .and_then(Value::as_str)
                    .unwrap_or("tool call");
                return DecodedLog::Text(format!("[permission requested] {title}"));
            }
            if method == "_auth/status_update" {
                return DecodedLog::Silent;
            }
        }
        if let Some(err) = obj.get("error").and_then(Value::as_object) {
            let code = err.get("code").and_then(Value::as_i64).unwrap_or(-1);
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("error");
            return DecodedLog::Text(format!("[acp error {code}] {msg}"));
        }
        if let Some(result) = obj.get("result").and_then(Value::as_object) {
            if let Some(reason) = result.get("stopReason").and_then(Value::as_str) {
                return DecodedLog::Text(format!("[turn {reason}]"));
            }
            if result.contains_key("protocolVersion") || result.contains_key("sessionId") {
                return DecodedLog::Silent;
            }
        }
        return DecodedLog::Passthrough;
    }

    // 2. Claude Code `stream-json` lines (`{"type": "system"|"assistant"|"result"|"user", ...}`).
    if let Some(kind) = obj.get("type").and_then(Value::as_str) {
        match kind {
            "system" => {
                if obj.get("subtype").and_then(Value::as_str) == Some("init") {
                    if let Some(sid) = obj.get("session_id").and_then(Value::as_str) {
                        return DecodedLog::Text(format!("[claude session {sid}]"));
                    }
                }
                return DecodedLog::Silent;
            }
            "assistant" => {
                let mut parts: Vec<String> = Vec::new();
                if let Some(blocks) = val.pointer("/message/content").and_then(Value::as_array) {
                    for block in blocks {
                        match block.get("type").and_then(Value::as_str) {
                            Some("text") => {
                                if let Some(t) = block.get("text").and_then(Value::as_str) {
                                    let t = t.trim();
                                    if !t.is_empty() {
                                        parts.push(t.to_string());
                                    }
                                }
                            }
                            Some("thinking") => {
                                if let Some(t) = block
                                    .get("thinking")
                                    .or_else(|| block.get("text"))
                                    .and_then(Value::as_str)
                                {
                                    let t = t.trim();
                                    if !t.is_empty() {
                                        parts.push(format!("[thought] {t}"));
                                    }
                                }
                            }
                            Some("tool_use") => {
                                let name =
                                    block.get("name").and_then(Value::as_str).unwrap_or("tool");
                                parts.push(format!("[tool] {name}"));
                            }
                            _ => {}
                        }
                    }
                }
                return if parts.is_empty() {
                    DecodedLog::Silent
                } else {
                    DecodedLog::Text(parts.join(" "))
                };
            }
            "result" => {
                let subtype = obj.get("subtype").and_then(Value::as_str).unwrap_or("done");
                let text = obj
                    .get("result")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                return match text {
                    Some(t) => DecodedLog::Text(format!("[{subtype}] {t}")),
                    None => DecodedLog::Text(format!("[turn {subtype}]")),
                };
            }
            "user" => return DecodedLog::Silent,
            _ => {}
        }
    }

    DecodedLog::Passthrough
}

fn decode_acp_session_update(params: Option<&Value>) -> DecodedLog {
    let Some(update_val) = params.and_then(|p| p.get("update")) else {
        return DecodedLog::Silent;
    };
    let Some(update) = update_val.as_object() else {
        return DecodedLog::Silent;
    };
    let kind = update
        .get("sessionUpdate")
        .and_then(Value::as_str)
        .unwrap_or("");
    match kind {
        "agent_message_chunk" | "agent_thought_chunk" => {
            let text = update_val
                .pointer("/content/text")
                .or_else(|| update.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if text.is_empty() {
                DecodedLog::Silent
            } else if kind == "agent_thought_chunk" {
                DecodedLog::Text(format!("[thought] {text}"))
            } else {
                DecodedLog::Text(text.to_string())
            }
        }
        "tool_call" | "tool_call_update" => {
            let title = update
                .get("title")
                .or_else(|| update.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("tool");
            let status = update
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("running");
            DecodedLog::Text(format!("[tool] {title} ({status})"))
        }
        "plan" => {
            let count = update
                .get("entries")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            DecodedLog::Text(format!("[plan] {count} step(s)"))
        }
        "usage_update" => {
            let used = update.get("used").and_then(Value::as_u64);
            let size = update.get("size").and_then(Value::as_u64);
            match (used, size) {
                (Some(u), Some(s)) => DecodedLog::Text(format!("[context] {u}/{s} tokens")),
                _ => DecodedLog::Silent,
            }
        }
        _ => DecodedLog::Silent,
    }
}

/// `hekma agent approvals [--instance <name>] [--json]`.
pub fn approvals(instance: Option<&str>, json_out: bool) -> Result<(), Box<dyn Error>> {
    let path = match instance {
        Some(name) => format!("/v0/approvals?instance={}", segment(name)),
        None => "/v0/approvals".to_string(),
    };
    let routed = route("GET", &path, None).map_err(|err| err.into_diagnostic())?;
    let doc = routed
        .value
        .unwrap_or_else(|| json!({ "schema_version": 1, "approvals": [] }));
    if json_out {
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(());
    }
    let items = doc
        .get("approvals")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        ui::note("No pending ACP permission approvals.");
        return Ok(());
    }
    let rows: Vec<Vec<ui::TableCell>> = items
        .iter()
        .map(|item| {
            let id = item.get("id").and_then(Value::as_str).unwrap_or("—");
            let inst = item.get("instance").and_then(Value::as_str).unwrap_or("—");
            let tool = item.get("tool").and_then(Value::as_str).unwrap_or("—");
            let expires = item
                .get("expires_at")
                .and_then(Value::as_str)
                .unwrap_or("—");
            vec![
                ui::TableCell::skill(id),
                ui::TableCell::plain(inst),
                ui::TableCell::plain(tool),
                ui::TableCell::plain(expires),
            ]
        })
        .collect();
    ui::print_table(
        "Pending ACP approvals",
        &[
            ui::TableColumn::new("ID", 6, 18),
            ui::TableColumn::new("Instance", 8, 20),
            ui::TableColumn::flexible("Tool", 16),
            ui::TableColumn::new("Expires", 10, 26),
        ],
        &rows,
    );
    ui::next_hint("hekma agent approve <id> --allow   # or --deny");
    Ok(())
}

/// Parse an interactive approval answer line (`y`/`yes`, `a`/`always`, or deny).
/// Returns `None` on EOF (`bytes_read == 0`) so EOF never silently denies.
fn parse_approval_answer(bytes_read: usize, line: &str) -> Option<(&'static str, bool)> {
    if bytes_read == 0 {
        return None;
    }
    Some(match line.trim().to_ascii_lowercase().as_str() {
        "y" | "yes" => ("allow", false),
        "a" | "always" => ("allow", true),
        _ => ("deny", false),
    })
}

fn format_approval_decision_line(id: &str, inst: &str, allow: bool, always: bool) -> String {
    let verb = if allow {
        if always {
            "allowed (always)"
        } else {
            "allowed"
        }
    } else if always {
        "denied (always)"
    } else {
        "denied"
    };
    format!("Approval {id} for '{inst}' {verb}.")
}

/// `hekma agent approve <id> (--allow | --deny) [--always] [--json]`.
pub fn approve(id: &str, allow: bool, always: bool, json_out: bool) -> Result<(), Box<dyn Error>> {
    let decision = if allow { "allow" } else { "deny" };
    let path = format!("/v0/approvals/{}/decide", segment(id));
    let routed = route(
        "POST",
        &path,
        Some(json!({
            "decision": decision,
            "always": always,
        })),
    )
    .map_err(|err| err.into_diagnostic())?;
    let doc = routed.value.unwrap_or_else(|| json!({}));
    if json_out {
        println!("{}", serde_json::to_string_pretty(&doc)?);
        return Ok(());
    }
    let inst = doc
        .get("instance")
        .and_then(Value::as_str)
        .unwrap_or("agent");
    println!("{}", format_approval_decision_line(id, inst, allow, always));
    Ok(())
}

/// `hekma agent chat <name>`: interactive turn-by-turn REPL over
/// `POST /v0/instances/{name}/send`, decoded output streaming, and inline
/// ACP permission prompts (`[y/N/a]`).
pub fn chat(name: &str) -> Result<(), Box<dyn Error>> {
    let root = state_root()?;
    let engine = Engine::open_read_only(Some(root.clone()))?;
    let facade = engine.blocking();
    let status = facade.instance_status(name)?;
    if status.instance.state != LifecycleState::Running {
        return Err(Box::new(AgentNotRunning::split_why(
            format!("cannot chat with '{name}'"),
            ": ",
            format!("'{name}' is currently '{}'", status.instance.state),
            "; start it first with ",
            format!("hekma agent start {name}"),
        )));
    }

    let (_, mut cursor) = facade.read_agent_log(name)?;
    let raw_fallback = !host_holds_live_capture(name);
    let (mut raw_cursor, _) = if raw_fallback {
        facade.prime_raw_backlog(name, 0)?
    } else {
        (0, 0)
    };

    println!("Chatting with '{name}'. Type a message, /approvals, or /quit to exit.");
    let stdin = std::io::stdin();
    let mut stdin_lock = stdin.lock();
    let mut stdout = std::io::stdout();

    loop {
        if let Some(client) = HostClient::find(&root) {
            prompt_pending_approvals(&client, name, &mut stdin_lock, &mut stdout)?;
        }

        write!(stdout, "{name}> ")?;
        stdout.flush()?;
        let mut line = String::new();
        let read = stdin_lock.read_line(&mut line)?;
        if read == 0 {
            println!();
            break;
        }
        let prompt = line.trim();
        if prompt.is_empty() {
            continue;
        }
        if matches!(prompt, "/quit" | "/exit") {
            break;
        }
        if prompt == "/approvals" {
            approvals(Some(name), false)?;
            continue;
        }

        let path = format!("/v0/instances/{}/send", segment(name));
        route("POST", &path, Some(json!({ "text": prompt })))
            .map_err(|err| err.into_diagnostic())?;

        // Drain decoded replies until quiet for 400ms (bounded at 30s per turn;
        // extended whenever an inline approval prompt is answered).
        let mut turn_deadline = Instant::now() + Duration::from_secs(30);
        let mut last_activity = Instant::now();
        let mut saw_output = false;
        while Instant::now() < turn_deadline {
            std::thread::sleep(Duration::from_millis(80));
            let mut batch_any = false;

            let (new_lines, next_cursor) = facade.read_agent_log_since(name, cursor)?;
            cursor = next_cursor;
            for l in new_lines {
                if l.stream == LogStream::AgentOut {
                    match decode_agent_line(&l.text) {
                        DecodedLog::Text(t) => {
                            println!("{t}");
                            batch_any = true;
                        }
                        DecodedLog::Passthrough => {
                            println!("{}", l.text);
                            batch_any = true;
                        }
                        DecodedLog::Silent => {}
                    }
                }
            }
            if raw_fallback {
                let (raw_lines, next_raw) = facade.read_raw_output_since(name, Some(raw_cursor))?;
                raw_cursor = next_raw;
                for l in raw_lines {
                    match decode_agent_line(&l.text) {
                        DecodedLog::Text(t) => {
                            println!("{t}");
                            batch_any = true;
                        }
                        DecodedLog::Passthrough => {
                            println!("{}", l.text);
                            batch_any = true;
                        }
                        DecodedLog::Silent => {}
                    }
                }
            }

            if let Some(client) = HostClient::find(&root) {
                if prompt_pending_approvals(&client, name, &mut stdin_lock, &mut stdout)? {
                    batch_any = true;
                    turn_deadline = Instant::now() + Duration::from_secs(30);
                }
            }

            if batch_any {
                saw_output = true;
                last_activity = Instant::now();
            } else if saw_output && last_activity.elapsed() >= Duration::from_millis(400) {
                break;
            }
        }
    }
    Ok(())
}

fn prompt_pending_approvals(
    client: &HostClient,
    instance: &str,
    stdin: &mut impl BufRead,
    stdout: &mut impl Write,
) -> Result<bool, Box<dyn Error>> {
    let path = format!("/v0/approvals?instance={}", segment(instance));
    let Ok(resp) = client.call("GET", &path, None) else {
        return Ok(false);
    };
    let items = resp
        .as_ref()
        .and_then(|v| v.get("approvals"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        return Ok(false);
    }
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        let tool = item.get("tool").and_then(Value::as_str).unwrap_or("tool");
        write!(stdout, "[approval {id}] {tool} — allow? [y/N/a(lways)]: ")?;
        stdout.flush()?;
        let mut answer = String::new();
        let n = stdin.read_line(&mut answer)?;
        let Some((decision, always)) = parse_approval_answer(n, &answer) else {
            ui::note(format!("stdin closed; leaving approval {id} pending."));
            break;
        };
        let decide_path = format!("/v0/approvals/{}/decide", segment(id));
        let body = json!({ "decision": decision, "always": always });
        if let Err(err) = client.call("POST", &decide_path, Some(&body)) {
            ui::warning(format!(
                "could not record decision for approval {id}: {}",
                super::agent::RoutedError::Call(err).into_diagnostic()
            ));
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_agent_line_handles_acp_claude_and_plain_lines() {
        assert_eq!(
            decode_agent_line("plain text output"),
            DecodedLog::Passthrough
        );
        assert_eq!(
            decode_agent_line(r#"{"other": 123}"#),
            DecodedLog::Passthrough
        );

        // ACP agent_message_chunk
        assert_eq!(
            decode_agent_line(
                r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Hello world"}}}}"#
            ),
            DecodedLog::Text("Hello world".to_string())
        );
        // ACP tool_call
        assert_eq!(
            decode_agent_line(
                r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"tool_call","title":"Read Cargo.toml","status":"in_progress"}}}"#
            ),
            DecodedLog::Text("[tool] Read Cargo.toml (in_progress)".to_string())
        );
        // ACP thought chunk
        assert_eq!(
            decode_agent_line(
                r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"thinking..."}}}}"#
            ),
            DecodedLog::Text("[thought] thinking...".to_string())
        );
        // ACP plan + usage_update + error + stopReason
        assert_eq!(
            decode_agent_line(
                r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"plan","entries":[1,2]}}}"#
            ),
            DecodedLog::Text("[plan] 2 step(s)".to_string())
        );
        assert_eq!(
            decode_agent_line(
                r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"usage_update","used":100,"size":1000}}}"#
            ),
            DecodedLog::Text("[context] 100/1000 tokens".to_string())
        );
        assert_eq!(
            decode_agent_line(
                r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32000,"message":"rate limit"}}"#
            ),
            DecodedLog::Text("[acp error -32000] rate limit".to_string())
        );
        assert_eq!(
            decode_agent_line(r#"{"jsonrpc":"2.0","id":4,"result":{"stopReason":"end_turn"}}"#),
            DecodedLog::Text("[turn end_turn]".to_string())
        );
        assert_eq!(
            decode_agent_line(r#"{"jsonrpc":"2.0","method":"_auth/status_update","params":{}}"#),
            DecodedLog::Silent
        );

        // Claude stream-json lines
        assert_eq!(
            decode_agent_line(r#"{"type":"system","subtype":"init","session_id":"sess-42"}"#),
            DecodedLog::Text("[claude session sess-42]".to_string())
        );
        assert_eq!(
            decode_agent_line(
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done!"},{"type":"tool_use","name":"Bash"}]}}"#
            ),
            DecodedLog::Text("Done! [tool] Bash".to_string())
        );
        assert_eq!(
            decode_agent_line(r#"{"type":"result","subtype":"success","result":"All green"}"#),
            DecodedLog::Text("[success] All green".to_string())
        );
        assert_eq!(
            decode_agent_line(r#"{"type":"user","message":{"role":"user"}}"#),
            DecodedLog::Silent
        );
        assert_eq!(
            decode_agent_line(
                r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"step 1"}]}}"#
            ),
            DecodedLog::Text("[thought] step 1".to_string())
        );

        assert_eq!(parse_approval_answer(0, ""), None);
        assert_eq!(parse_approval_answer(2, "y\n"), Some(("allow", false)));
        assert_eq!(parse_approval_answer(2, "a\n"), Some(("allow", true)));
        assert_eq!(parse_approval_answer(2, "n\n"), Some(("deny", false)));
        assert_eq!(
            format_approval_decision_line("apr_1", "coder", true, false),
            "Approval apr_1 for 'coder' allowed."
        );
        assert_eq!(
            format_approval_decision_line("apr_1", "coder", true, true),
            "Approval apr_1 for 'coder' allowed (always)."
        );
        assert_eq!(
            format_approval_decision_line("apr_1", "coder", false, false),
            "Approval apr_1 for 'coder' denied."
        );
        assert_eq!(
            format_approval_decision_line("apr_1", "coder", false, true),
            "Approval apr_1 for 'coder' denied (always)."
        );
    }
}
