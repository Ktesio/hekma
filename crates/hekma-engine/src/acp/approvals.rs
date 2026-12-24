//! Interactive ACP permission approval registry (Phase 2B / PR 2.6).
//!
//! When an ACP agent configures `acp.permission_mode = "ask"`, incoming
//! `session/request_permission` requests are parked here (bounded, with a
//! per-request deadline) instead of being auto-denied on the reader thread.
//! Operators approve or deny via `Engine::list_pending_approvals` /
//! `Engine::decide_approval`, Control API (`GET /v0/approvals`,
//! `POST /v0/approvals/{id}/decide`), `hekma agent approvals` / `approve`,
//! `hekma agent chat`, or `hekma top`.

use std::collections::BTreeMap;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{client, codec};

/// Maximum concurrent pending permission approvals across the engine (DoS cap).
const MAX_PENDING_APPROVALS: usize = 256;

/// One permission option offered by the ACP agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalOptionView {
    pub id: String,
    pub kind: String,
    pub name: String,
}

/// Public view of one pending interactive ACP permission request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingApprovalView {
    pub id: String,
    pub instance: String,
    pub tool: String,
    pub options: Vec<ApprovalOptionView>,
    pub created_at: String,
    pub expires_at: String,
}

/// Result of resolving one pending permission approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalDecisionResult {
    pub id: String,
    pub instance: String,
    pub decision: String,
    pub option_id: Option<String>,
}

struct PendingApproval {
    view: PendingApprovalView,
    rpc_id: u64,
    params: Value,
    reply_tx: mpsc::SyncSender<String>,
    timeout_handle: Option<tokio::task::AbortHandle>,
}

/// Thread-safe registry of live pending ACP permission requests.
#[derive(Default)]
pub(crate) struct ApprovalRegistry {
    pending: Mutex<BTreeMap<String, PendingApproval>>,
}

impl ApprovalRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Park a `session/request_permission` request. Returns `Some(approval_id)`
    /// if parked, or `None` if the global pending cap is full (caller falls
    /// back to immediate denial).
    pub(crate) fn register(
        self: &Arc<Self>,
        instance: &str,
        rpc_id: u64,
        params: Value,
        reply_tx: mpsc::SyncSender<String>,
        timeout: Duration,
        runtime_handle: Option<&tokio::runtime::Handle>,
    ) -> Option<String> {
        let id = format!(
            "apr_{}",
            crate::domain::RunId::mint()
                .as_str()
                .trim_start_matches("run_")
        );
        let tool = summarize_tool_request(&params);
        let options = extract_options(&params);
        let now_secs = crate::time::now_unix_secs();
        let created_at = crate::time::now_rfc3339();
        let expires_at = crate::time::format_rfc3339(now_secs.saturating_add(timeout.as_secs()));

        let timeout_handle = runtime_handle.map(|handle| {
            let registry = Arc::clone(self);
            let expired_id = id.clone();
            handle
                .spawn(async move {
                    tokio::time::sleep(timeout).await;
                    registry.expire(&expired_id);
                })
                .abort_handle()
        });

        let view = PendingApprovalView {
            id: id.clone(),
            instance: instance.to_string(),
            tool,
            options,
            created_at,
            expires_at,
        };

        let mut map = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if map.len() >= MAX_PENDING_APPROVALS {
            if let Some(h) = timeout_handle {
                h.abort();
            }
            return None;
        }
        map.insert(
            id.clone(),
            PendingApproval {
                view,
                rpc_id,
                params,
                reply_tx,
                timeout_handle,
            },
        );
        Some(id)
    }

    /// List all pending approvals, optionally filtered by `instance`.
    pub(crate) fn list(&self, instance: Option<&str>) -> Vec<PendingApprovalView> {
        let map = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.values()
            .filter(|entry| instance.is_none_or(|name| entry.view.instance == name))
            .map(|entry| entry.view.clone())
            .collect()
    }

    /// Resolve a pending approval (`allow = true` → pick `allow_always`/`allow_once`,
    /// `allow = false` → pick `reject_always`/`reject_once` or `cancelled`).
    pub(crate) fn decide(
        &self,
        id: &str,
        allow: bool,
        always: bool,
    ) -> Result<ApprovalDecisionResult, String> {
        let entry = {
            let mut map = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.remove(id)
        };
        let Some(entry) = entry else {
            return Err(format!(
                "pending approval '{id}' was not found or already resolved"
            ));
        };
        if let Some(h) = entry.timeout_handle {
            h.abort();
        }
        let result = if allow {
            permission_allow_result(&entry.params, always)
        } else {
            permission_deny_result(&entry.params, always)
        };
        let option_id = result["outcome"]["optionId"].as_str().map(str::to_string);
        let line = codec::encode_response(entry.rpc_id, result);
        let _ = entry.reply_tx.try_send(line);
        let decision = match (allow, always) {
            (true, true) => "allow_always",
            (true, false) => "allow_once",
            (false, true) => "deny_always",
            (false, false) => "deny_once",
        };
        Ok(ApprovalDecisionResult {
            id: entry.view.id,
            instance: entry.view.instance,
            decision: decision.to_string(),
            option_id,
        })
    }

    /// Expire a single pending approval on timeout by sending the standard denial.
    fn expire(&self, id: &str) {
        let entry = {
            let mut map = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.remove(id)
        };
        if let Some(entry) = entry {
            let denial = client::permission_denial_result(&entry.params);
            let line = codec::encode_response(entry.rpc_id, denial);
            let _ = entry.reply_tx.try_send(line);
        }
    }

    /// Drop and cancel any pending approvals belonging to `instance` (on stop/EOF).
    pub(crate) fn clear_instance(&self, instance: &str) {
        let removed: Vec<PendingApproval> = {
            let mut map = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let keys: Vec<String> = map
                .iter()
                .filter(|(_, e)| e.view.instance == instance)
                .map(|(k, _)| k.clone())
                .collect();
            keys.into_iter().filter_map(|k| map.remove(&k)).collect()
        };
        for entry in removed {
            if let Some(h) = entry.timeout_handle {
                h.abort();
            }
        }
    }
}

/// Extract traffic-free tool label from `session/request_permission` params.
pub(crate) fn summarize_tool_request(params: &Value) -> String {
    let title = params
        .get("toolCall")
        .and_then(|tc| tc.get("title").or_else(|| tc.get("kind")))
        .and_then(Value::as_str)
        .or_else(|| params.get("title").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("tool action");
    let mut clean: String = title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(120)
        .collect();
    if title.chars().count() > 120 {
        clean.push('…');
    }
    clean
}

fn extract_options(params: &Value) -> Vec<ApprovalOptionView> {
    params
        .get("options")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|opt| {
                    let kind = opt.get("kind").and_then(Value::as_str)?.to_string();
                    let name = opt
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&kind)
                        .to_string();
                    let id = opt
                        .get("optionId")
                        .or_else(|| opt.get("id"))
                        .or_else(|| opt.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or(&kind)
                        .to_string();
                    Some(ApprovalOptionView { id, kind, name })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn select_option(params: &Value, preferred_kind: &str, fallback_prefix: &str) -> Option<Value> {
    let options = params.get("options").and_then(Value::as_array)?;
    let chosen = options
        .iter()
        .find(|opt| opt.get("kind").and_then(Value::as_str) == Some(preferred_kind))
        .or_else(|| {
            options.iter().find(|opt| {
                opt.get("kind")
                    .and_then(Value::as_str)
                    .is_some_and(|k| k.starts_with(fallback_prefix))
            })
        })?;
    let identity = chosen
        .get("optionId")
        .or_else(|| chosen.get("id"))
        .or_else(|| chosen.get("name"))
        .cloned()
        .unwrap_or(Value::Null);
    Some(json!({ "outcome": { "outcome": "selected", "optionId": identity } }))
}

pub(crate) fn permission_allow_result(params: &Value, always: bool) -> Value {
    let preferred = if always { "allow_always" } else { "allow_once" };
    select_option(params, preferred, "allow")
        .unwrap_or_else(|| json!({ "outcome": { "outcome": "cancelled" } }))
}

pub(crate) fn permission_deny_result(params: &Value, always: bool) -> Value {
    let preferred = if always {
        "reject_always"
    } else {
        "reject_once"
    };
    select_option(params, preferred, "reject")
        .unwrap_or_else(|| client::permission_denial_result(params))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_parks_lists_and_resolves_allow_and_deny_decisions() {
        let reg = Arc::new(ApprovalRegistry::new());
        let (tx, rx) = mpsc::sync_channel::<String>(4);
        let params = json!({
            "toolCall": { "title": "Run cargo test", "kind": "execute" },
            "options": [
                { "kind": "allow_once", "name": "Allow once", "optionId": "allow-1" },
                { "kind": "allow_always", "name": "Always allow", "optionId": "allow-all" },
                { "kind": "reject_once", "name": "Deny", "optionId": "deny-1" }
            ]
        });
        let id = reg
            .register("coder", 42, params, tx, Duration::from_secs(60), None)
            .expect("parked");
        let list = reg.list(Some("coder"));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].tool, "Run cargo test");
        assert!(reg.list(Some("other")).is_empty());

        let res = reg.decide(&id, true, true).unwrap();
        assert_eq!(res.decision, "allow_always");
        assert_eq!(res.option_id.as_deref(), Some("allow-all"));
        let sent: Value = serde_json::from_str(&rx.recv().unwrap()).unwrap();
        assert_eq!(sent["id"], 42);
        assert_eq!(sent["result"]["outcome"]["optionId"], "allow-all");
        assert!(reg.list(None).is_empty());
        assert!(reg.decide(&id, false, false).is_err());
    }

    #[test]
    fn registry_clear_instance_drops_only_target_instance() {
        let reg = Arc::new(ApprovalRegistry::new());
        let (tx1, _rx1) = mpsc::sync_channel::<String>(2);
        let (tx2, _rx2) = mpsc::sync_channel::<String>(2);
        let _ = reg.register("a", 1, json!({}), tx1, Duration::from_secs(30), None);
        let _ = reg.register("b", 2, json!({}), tx2, Duration::from_secs(30), None);
        reg.clear_instance("a");
        assert!(reg.list(Some("a")).is_empty());
        assert_eq!(reg.list(Some("b")).len(), 1);
    }
}
