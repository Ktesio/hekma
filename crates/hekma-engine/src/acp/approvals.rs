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
/// Maximum concurrent pending permission approvals for a single instance
/// (prevents one runaway agent from starving other instances).
const MAX_PENDING_APPROVALS_PER_INSTANCE: usize = 32;

/// Typed error from [`ApprovalRegistry::decide`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ApprovalError {
    /// Unknown or already-resolved approval id.
    NotFound(String),
    /// The agent's reply channel is temporarily full (entry retained; retryable).
    TransportFull(String),
    /// The agent's reply transport has already closed.
    TransportClosed(String),
}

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
            return None;
        }
        let per_instance = map
            .values()
            .filter(|entry| entry.view.instance == instance)
            .count();
        if per_instance >= MAX_PENDING_APPROVALS_PER_INSTANCE {
            return None;
        }
        // Insert BEFORE spawning the timeout task so `expire()` can never
        // outrun insertion and leak an immortal entry.
        map.insert(
            id.clone(),
            PendingApproval {
                view,
                rpc_id,
                params,
                reply_tx,
                timeout_handle: None,
            },
        );
        if let Some(handle) = runtime_handle {
            let registry = Arc::clone(self);
            let expired_id = id.clone();
            let abort = handle
                .spawn(async move {
                    tokio::time::sleep(timeout).await;
                    registry.expire(&expired_id);
                })
                .abort_handle();
            if let Some(entry) = map.get_mut(&id) {
                entry.timeout_handle = Some(abort);
            }
        }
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
    ) -> Result<ApprovalDecisionResult, ApprovalError> {
        let entry = {
            let mut map = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.remove(id)
        };
        let Some(entry) = entry else {
            return Err(ApprovalError::NotFound(format!(
                "pending approval '{id}' was not found or already resolved"
            )));
        };
        let (result, decision) = if allow {
            permission_allow_result(&entry.params, always)
        } else {
            permission_deny_result(&entry.params, always)
        };
        let option_id = result["outcome"]["optionId"].as_str().map(str::to_string);
        let line = codec::encode_response(entry.rpc_id, result);
        match entry.reply_tx.try_send(line) {
            Ok(()) => {
                if let Some(h) = entry.timeout_handle {
                    h.abort();
                }
                Ok(ApprovalDecisionResult {
                    id: entry.view.id,
                    instance: entry.view.instance,
                    decision: decision.to_string(),
                    option_id,
                })
            }
            Err(mpsc::TrySendError::Full(_)) => {
                let id_str = entry.view.id.clone();
                let mut map = self
                    .pending
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                map.insert(id_str.clone(), entry);
                Err(ApprovalError::TransportFull(format!(
                    "agent reply queue for approval '{id_str}' is full; retry shortly"
                )))
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                if let Some(h) = entry.timeout_handle {
                    h.abort();
                }
                Err(ApprovalError::TransportClosed(format!(
                    "agent transport for '{}' closed before approval '{id}' could be delivered",
                    entry.view.instance
                )))
            }
        }
    }

    /// Expire a single pending approval on timeout by sending the standard denial.
    pub(crate) fn expire(&self, id: &str) -> bool {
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
            return true;
        }
        false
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

fn select_option_by_kinds(params: &Value, kinds: &[&str]) -> Option<(Value, &'static str)> {
    let options = params.get("options").and_then(Value::as_array)?;
    for &wanted in kinds {
        if let Some(chosen) = options
            .iter()
            .find(|opt| opt.get("kind").and_then(Value::as_str) == Some(wanted))
        {
            let identity = chosen
                .get("optionId")
                .or_else(|| chosen.get("id"))
                .or_else(|| chosen.get("name"))
                .cloned()
                .unwrap_or(Value::Null);
            let decision = match wanted {
                "allow_always" => "allow_always",
                "allow_once" => "allow_once",
                "reject_always" => "deny_always",
                "reject_once" => "deny_once",
                _ => "selected",
            };
            return Some((
                json!({ "outcome": { "outcome": "selected", "optionId": identity } }),
                decision,
            ));
        }
    }
    None
}

/// Select an allow option without ever silently escalating scope:
/// - `always = false` selects ONLY `allow_once` (never escalates to `allow_always`);
/// - `always = true` selects `allow_always`, or narrows safely to `allow_once`.
pub(crate) fn permission_allow_result(params: &Value, always: bool) -> (Value, &'static str) {
    let candidates: &[&str] = if always {
        &["allow_always", "allow_once"]
    } else {
        &["allow_once"]
    };
    select_option_by_kinds(params, candidates).unwrap_or_else(|| {
        (
            json!({ "outcome": { "outcome": "cancelled" } }),
            "cancelled",
        )
    })
}

pub(crate) fn permission_deny_result(params: &Value, always: bool) -> (Value, &'static str) {
    let candidates: &[&str] = if always {
        &["reject_always", "reject_once"]
    } else {
        &["reject_once"]
    };
    if let Some(selected) = select_option_by_kinds(params, candidates) {
        return selected;
    }
    let fallback = client::permission_denial_result(params);
    let decision = if fallback["outcome"]["outcome"].as_str() == Some("selected") {
        if always {
            "deny_always"
        } else {
            "deny_once"
        }
    } else {
        "cancelled"
    };
    (fallback, decision)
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
        assert!(matches!(
            reg.decide(&id, false, false),
            Err(ApprovalError::NotFound(_))
        ));
    }

    #[test]
    fn allow_once_never_escalates_to_allow_always_and_transport_errors_surface() {
        let reg = Arc::new(ApprovalRegistry::new());
        let (tx, rx) = mpsc::sync_channel::<String>(1);
        let only_always = json!({
            "toolCall": { "title": "x".repeat(150) },
            "options": [
                { "kind": "allow_always", "name": "Always", "optionId": "always-1" },
                { "kind": "reject_once", "name": "No", "optionId": "no-1" }
            ]
        });
        assert!(summarize_tool_request(&only_always).ends_with('…'));

        // Explicit allow_once must NOT escalate to allow_always -> cancels safely.
        let id = reg
            .register(
                "a",
                1,
                only_always.clone(),
                tx.clone(),
                Duration::from_secs(30),
                None,
            )
            .unwrap();
        let res = reg.decide(&id, true, false).unwrap();
        assert_eq!(res.decision, "cancelled");
        assert_eq!(res.option_id, None);
        let sent: Value = serde_json::from_str(&rx.recv().unwrap()).unwrap();
        assert_eq!(sent["result"]["outcome"]["outcome"], "cancelled");

        // Full channel retains the entry and returns TransportFull.
        tx.try_send("fill".to_string()).unwrap();
        let id2 = reg
            .register(
                "a",
                2,
                only_always.clone(),
                tx.clone(),
                Duration::from_secs(30),
                None,
            )
            .unwrap();
        assert!(matches!(
            reg.decide(&id2, false, false),
            Err(ApprovalError::TransportFull(_))
        ));
        assert_eq!(reg.list(Some("a")).len(), 1);
        let _ = rx.recv();
        let res2 = reg.decide(&id2, false, false).unwrap();
        assert_eq!(res2.decision, "deny_once");
        assert_eq!(res2.option_id.as_deref(), Some("no-1"));

        // Disconnected receiver returns TransportClosed.
        drop(rx);
        let id3 = reg
            .register(
                "a",
                3,
                only_always.clone(),
                tx,
                Duration::from_secs(30),
                None,
            )
            .unwrap();
        assert!(matches!(
            reg.decide(&id3, false, true),
            Err(ApprovalError::TransportClosed(_))
        ));

        // Per-instance cap blocks 33rd approval for same instance while allowing another.
        let (tx2, _rx2) = mpsc::sync_channel::<String>(64);
        for i in 0..MAX_PENDING_APPROVALS_PER_INSTANCE {
            assert!(reg
                .register(
                    "flood",
                    i as u64,
                    only_always.clone(),
                    tx2.clone(),
                    Duration::from_secs(30),
                    None
                )
                .is_some());
        }
        assert!(reg
            .register(
                "flood",
                999,
                only_always.clone(),
                tx2.clone(),
                Duration::from_secs(30),
                None
            )
            .is_none());
        assert!(reg
            .register(
                "other",
                1,
                only_always.clone(),
                tx2,
                Duration::from_secs(30),
                None
            )
            .is_some());

        // Expire sends standard denial.
        let (tx3, rx3) = mpsc::sync_channel::<String>(2);
        let exp_id = reg
            .register("exp", 7, only_always, tx3, Duration::from_secs(30), None)
            .unwrap();
        assert!(reg.expire(&exp_id));
        let denied: Value = serde_json::from_str(&rx3.recv().unwrap()).unwrap();
        assert_eq!(denied["result"]["outcome"]["optionId"], "no-1");
        assert!(!reg.expire(&exp_id));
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

    #[test]
    fn timeout_task_expires_entry_and_cancel_paths_abort_timers() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let reg = Arc::new(ApprovalRegistry::new());
            let handle = tokio::runtime::Handle::current();

            // 1. Auto-expiration via runtime timer sends denial.
            let (tx1, rx1) = mpsc::sync_channel::<String>(2);
            let params_no_reject = json!({
                "title": "Run tool",
                "options": [{ "kind": "allow_once", "name": "Allow", "id": "a1" }]
            });
            let id1 = reg
                .register(
                    "auto",
                    10,
                    params_no_reject.clone(),
                    tx1,
                    Duration::from_millis(20),
                    Some(&handle),
                )
                .unwrap();
            tokio::time::sleep(Duration::from_millis(80)).await;
            assert!(reg.list(Some("auto")).is_empty());
            let msg = rx1.try_recv().expect("timeout denial delivered");
            assert!(msg.contains("cancelled"), "{msg}");
            assert!(!reg.expire(&id1));

            // 2. Manual decide aborts active timer + exercises deny fallback (no reject option -> cancelled).
            let (tx2, rx2) = mpsc::sync_channel::<String>(2);
            let id2 = reg
                .register(
                    "manual",
                    11,
                    params_no_reject,
                    tx2,
                    Duration::from_secs(60),
                    Some(&handle),
                )
                .unwrap();
            let res = reg.decide(&id2, false, true).unwrap();
            assert_eq!(res.decision, "cancelled");
            assert!(rx2.try_recv().is_ok());

            // 3. clear_instance aborts active timer cleanly.
            let (tx3, _rx3) = mpsc::sync_channel::<String>(2);
            let _ = reg.register(
                "cleared",
                12,
                json!({}),
                tx3,
                Duration::from_secs(60),
                Some(&handle),
            );
            reg.clear_instance("cleared");
            assert!(reg.list(Some("cleared")).is_empty());

            // 4. permission_deny_result fallback when reject option has only `reject_once` vs `reject_always`.
            let only_always_deny = json!({
                "options": [{ "kind": "reject_always", "name": "Block always" }]
            });
            let (_, dec_once) = permission_deny_result(&only_always_deny, false);
            assert_eq!(dec_once, "deny_once");
            let (_, dec_always) = permission_deny_result(&only_always_deny, true);
            assert_eq!(dec_always, "deny_always");
        });
    }
}
