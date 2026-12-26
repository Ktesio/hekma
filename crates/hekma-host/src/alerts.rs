//! Structured alerting sinks (Phase 4B / PR 4.4): generic HMAC-SHA256-signed
//! webhooks, Slack/Discord incoming webhooks, and optional local OS desktop
//! notifications (`--notify-desktop`).
//!
//! Never delays supervision: runs on an independent async task subscribed to
//! `engine.subscribe()` with a bounded channel and jittered bounded retries,
//! reusing `ring::hmac` (zero new crypto dependencies — NFR-8).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, watch};

use hekma_engine::{DiagnosticSink, EngineEvent, RunEventKind};

use crate::Notifier;

/// One `[[alerts]]` sink entry from `hekma.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertSinkConfig {
    /// `"webhook"`, `"slack"`, or `"discord"`.
    pub kind: String,
    /// Target `https://` (or loopback `http://`) webhook URL.
    pub url: String,
    /// Optional HMAC-SHA256 signing secret (`secret:NAME` or literal for tests).
    #[serde(default)]
    pub secret: Option<String>,
    /// Event filter list (`breach`, `crash_loop`, `hold`, `bypass`). Empty = all.
    #[serde(default)]
    pub events: Vec<String>,
}

impl AlertSinkConfig {
    /// Validate sink kind, URL scheme, and event names.
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.kind.as_str(), "webhook" | "slack" | "discord") {
            return Err(format!(
                "unknown alert kind `{}` (expected webhook, slack, or discord)",
                self.kind
            ));
        }
        let lower = self.url.to_ascii_lowercase();
        let loopback_http = lower.starts_with("http://127.0.0.1")
            || lower.starts_with("http://localhost")
            || lower.starts_with("http://[::1]");
        if !lower.starts_with("https://") && !loopback_http {
            return Err(
                "alert webhook URL must use https:// (or loopback http:// for local testing)"
                    .to_string(),
            );
        }
        for ev in &self.events {
            if !matches!(
                ev.as_str(),
                "breach" | "crash_loop" | "hold" | "approval" | "bypass"
            ) {
                return Err(format!("unknown alert event filter `{ev}`"));
            }
        }
        Ok(())
    }

    /// Whether this sink subscribes to `category`.
    pub fn wants(&self, category: &str) -> bool {
        self.events.is_empty() || self.events.iter().any(|e| e == category)
    }
}

/// Resolved runtime sink (with any `secret:NAME` already resolved in memory).
#[derive(Clone)]
pub struct ResolvedAlertSink {
    pub config: AlertSinkConfig,
    pub hmac_secret: Option<String>,
}

/// Normalized alert payload derived from an [`EngineEvent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertNotification {
    pub category: String,
    pub title: String,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    pub timestamp: String,
}

/// Compute `X-Hekma-Signature-256: sha256=<hex>` using `ring::hmac` (NFR-8).
pub fn sign_hmac_sha256(secret: &[u8], body: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret);
    let tag = ring::hmac::sign(&key, body);
    let mut hex = String::with_capacity(7 + tag.as_ref().len() * 2);
    hex.push_str("sha256=");
    for b in tag.as_ref() {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Format an [`AlertNotification`] for the target sink dialect.
pub fn format_payload(kind: &str, alert: &AlertNotification) -> String {
    match kind {
        "slack" => serde_json::json!({
            "text": format!("[Hekma {}] {}: {}", alert.category, alert.title, alert.summary),
        })
        .to_string(),
        "discord" => serde_json::json!({
            "content": format!("**[Hekma {}]** {}: {}", alert.category, alert.title, alert.summary),
        })
        .to_string(),
        _ => serde_json::to_string(alert).unwrap_or_default(),
    }
}

/// Classify a committed [`EngineEvent`] into an [`AlertNotification`], if any.
pub fn classify_event(event: &EngineEvent) -> Option<AlertNotification> {
    match event {
        EngineEvent::BudgetBreach(b) => Some(AlertNotification {
            category: "breach".to_string(),
            title: format!(
                "Budget breach ({}, {}) -> {}",
                b.dimension.as_str(),
                b.scope.as_str(),
                b.action.as_str()
            ),
            summary: format!(
                "run {} reached {} >= {} (action: {})",
                b.run_id,
                b.observed,
                b.limit,
                b.action.as_str()
            ),
            instance: b.instance.clone(),
            run_id: Some(b.run_id.clone()),
            timestamp: b.at.clone(),
        }),
        EngineEvent::Transition(t) if t.new_state.as_str() == "failed" => Some(AlertNotification {
            category: "crash_loop".to_string(),
            title: format!("Agent `{}` failed", t.instance),
            summary: format!(
                "instance `{}` transitioned {} -> failed",
                t.instance,
                t.prior_state.as_str()
            ),
            instance: Some(t.instance.clone()),
            run_id: None,
            timestamp: t.at.clone(),
        }),
        EngineEvent::Run(r) if r.change == RunEventKind::BypassDetected => {
            Some(AlertNotification {
                category: "bypass".to_string(),
                title: "Provider bypass detected".to_string(),
                summary: format!(
                    "run {} contacted direct provider host ({})",
                    r.run_id.as_str(),
                    r.cause.as_deref().unwrap_or("unknown")
                ),
                instance: r.instance.clone(),
                run_id: Some(r.run_id.as_str().to_string()),
                timestamp: r.at.clone(),
            })
        }
        EngineEvent::Run(r)
            if r.change == RunEventKind::StatusChanged
                && r.status == hekma_engine::RunStatus::Held =>
        {
            Some(AlertNotification {
                category: "hold".to_string(),
                title: "Run held".to_string(),
                summary: format!("run {} entered held state", r.run_id.as_str()),
                instance: r.instance.clone(),
                run_id: Some(r.run_id.as_str().to_string()),
                timestamp: r.at.clone(),
            })
        }
        _ => None,
    }
}

/// Running background alert dispatcher handle.
pub struct AlertDispatcher {
    shutdown_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

/// Maximum concurrent outbound alert webhook deliveries.
const MAX_INFLIGHT_ALERTS: usize = 16;

type SharedAlertClient = hyper_util::client::legacy::Client<
    hyper_rustls::HttpsConnector<hyper_util::client::legacy::connect::HttpConnector>,
    http_body_util::Full<bytes::Bytes>,
>;

fn build_alert_http_client() -> Result<SharedAlertClient, String> {
    use hyper_util::client::legacy::connect::HttpConnector;
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;

    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS config error: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let mut http = HttpConnector::new();
    http.enforce_http(false);
    let https = hyper_rustls::HttpsConnectorBuilder::new()
        .with_tls_config(tls)
        .https_or_http()
        .enable_http1()
        .wrap_connector(http);
    Ok(Client::builder(TokioExecutor::new()).build(https))
}

impl AlertDispatcher {
    /// Start background alert dispatching (non-blocking, bounded).
    pub fn start(
        mut rx: broadcast::Receiver<EngineEvent>,
        sinks: Vec<ResolvedAlertSink>,
        notify_desktop: bool,
        diag_sink: DiagnosticSink,
    ) -> Self {
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let notifier = Notifier::over(diag_sink);
        let shared_client = build_alert_http_client().ok().map(std::sync::Arc::new);
        let permits = std::sync::Arc::new(tokio::sync::Semaphore::new(MAX_INFLIGHT_ALERTS));
        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => break,
                    item = rx.recv() => match item {
                        Ok(event) => {
                            let Some(alert) = classify_event(&event) else { continue };
                            if notify_desktop {
                                send_desktop_notification(&alert);
                            }
                            let Some(client) = shared_client.as_ref() else {
                                continue;
                            };
                            for sink in &sinks {
                                if !sink.config.wants(&alert.category) {
                                    continue;
                                }
                                let Ok(permit) = std::sync::Arc::clone(&permits).try_acquire_owned() else {
                                    notifier.note(&format!(
                                        "alert delivery queue saturated ({MAX_INFLIGHT_ALERTS} in flight); dropping {} alert for {}",
                                        alert.category, sink.config.kind
                                    ));
                                    continue;
                                };
                                let sink = sink.clone();
                                let alert = alert.clone();
                                let client = std::sync::Arc::clone(client);
                                let notifier = Notifier::over(notifier.sink.clone());
                                tokio::spawn(async move {
                                    let _permit = permit;
                                    if let Err(err) = deliver_webhook_with_client(&client, &sink, &alert).await {
                                        notifier.note(&format!(
                                            "alert delivery failed for {} ({err})",
                                            sink.config.kind
                                        ));
                                    }
                                });
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        });
        Self { shutdown_tx, task }
    }

    /// Stop the alert dispatcher cleanly within `bound`.
    pub async fn shutdown(self, bound: Duration) {
        let _ = self.shutdown_tx.send(true);
        let _ = tokio::time::timeout(bound, self.task).await;
    }
}

/// Deliver one webhook payload with up to 3 bounded attempts (jittered backoff)
/// over the workspace's `hyper-rustls` + `ring` stack (NFR-8).
pub async fn deliver_webhook(
    sink: &ResolvedAlertSink,
    alert: &AlertNotification,
) -> Result<(), String> {
    let client = build_alert_http_client()?;
    deliver_webhook_with_client(&client, sink, alert).await
}

async fn deliver_webhook_with_client(
    client: &SharedAlertClient,
    sink: &ResolvedAlertSink,
    alert: &AlertNotification,
) -> Result<(), String> {
    use bytes::Bytes;
    use http_body_util::Full;

    let payload = Bytes::from(format_payload(&sink.config.kind, alert));
    let sig = sink
        .hmac_secret
        .as_deref()
        .map(|s| sign_hmac_sha256(s.as_bytes(), &payload));

    let mut last_err = String::new();
    for attempt in 0..3u32 {
        let mut req_builder = hyper::Request::builder()
            .method(hyper::Method::POST)
            .uri(&sink.config.url)
            .header("Content-Type", "application/json")
            .header(
                "User-Agent",
                concat!("hekma-host/", env!("CARGO_PKG_VERSION")),
            );
        if let Some(s) = &sig {
            req_builder = req_builder.header("X-Hekma-Signature-256", s);
        }
        let req = req_builder
            .body(Full::new(payload.clone()))
            .map_err(|e| e.to_string())?;
        match tokio::time::timeout(Duration::from_secs(5), client.request(req)).await {
            Ok(Ok(resp)) if resp.status().is_success() => return Ok(()),
            Ok(Ok(resp)) => last_err = format!("HTTP {}", resp.status().as_u16()),
            Ok(Err(e)) => last_err = e.to_string(),
            Err(_) => last_err = "request timed out after 5s".to_string(),
        }
        if attempt < 2 {
            let base_ms = 250u64 << attempt;
            tokio::time::sleep(Duration::from_millis(base_ms)).await;
        }
    }
    Err(last_err)
}

fn send_desktop_notification(alert: &AlertNotification) {
    match hekma_engine::OsId::current() {
        hekma_engine::OsId::Macos => {
            // Pass title & summary strictly via AppleScript argv so untrusted text
            // can never break out of string literals or inject AppleScript.
            let _ = std::process::Command::new("osascript")
                .args([
                    "-e",
                    "on run argv",
                    "-e",
                    "display notification (item 1 of argv) with title (item 2 of argv)",
                    "-e",
                    "end run",
                    "--",
                    &alert.summary,
                    &alert.title,
                ])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
        hekma_engine::OsId::Linux => {
            let _ = std::process::Command::new("notify-send")
                .args(["--", &alert.title, &alert.summary])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn hmac_signature_is_deterministic_and_formatted_per_github_style() {
        let sig = sign_hmac_sha256(b"top-secret", b"{\"hello\":\"world\"}");
        assert!(sig.starts_with("sha256="));
        assert_eq!(sig.len(), 7 + 64);
        assert_eq!(
            sig,
            sign_hmac_sha256(b"top-secret", b"{\"hello\":\"world\"}")
        );
        assert_ne!(
            sig,
            sign_hmac_sha256(b"other-secret", b"{\"hello\":\"world\"}")
        );
    }

    #[test]
    fn format_payload_adapts_for_webhook_slack_and_discord() {
        let alert = AlertNotification {
            category: "breach".into(),
            title: "Budget breach".into(),
            summary: "exceeded $10".into(),
            instance: Some("coder".into()),
            run_id: Some("run_1".into()),
            timestamp: "2026-12-24T12:00:00Z".into(),
        };
        let slack: serde_json::Value =
            serde_json::from_str(&format_payload("slack", &alert)).unwrap();
        assert!(slack["text"].as_str().unwrap().contains("Budget breach"));
        let discord: serde_json::Value =
            serde_json::from_str(&format_payload("discord", &alert)).unwrap();
        assert!(discord["content"]
            .as_str()
            .unwrap()
            .contains("Budget breach"));
        let raw: serde_json::Value =
            serde_json::from_str(&format_payload("webhook", &alert)).unwrap();
        assert_eq!(raw["category"], "breach");
    }

    #[tokio::test]
    async fn deliver_webhook_signs_and_posts_to_mock_server() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let _ = tx.send(req);
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                );
            }
        });
        let sink = ResolvedAlertSink {
            config: AlertSinkConfig {
                kind: "webhook".into(),
                url: format!("http://{addr}/hook"),
                secret: None,
                events: vec!["breach".into()],
            },
            hmac_secret: Some("whsec_test".into()),
        };
        let alert = AlertNotification {
            category: "breach".into(),
            title: "Budget breach".into(),
            summary: "test".into(),
            instance: Some("bot".into()),
            run_id: Some("run_x".into()),
            timestamp: "2026-12-24T12:00:00Z".into(),
        };
        deliver_webhook(&sink, &alert).await.unwrap();
        let received = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(received
            .to_ascii_lowercase()
            .contains("x-hekma-signature-256: sha256="));
    }

    #[tokio::test]
    async fn sink_validation_event_classification_and_dispatcher_end_to_end() {
        // Validation error arms + wants() filter matching.
        let bad_kind = AlertSinkConfig {
            kind: "pager".into(),
            url: "https://hooks.example/a".into(),
            secret: None,
            events: vec![],
        };
        assert!(bad_kind.validate().is_err());
        let bad_url = AlertSinkConfig {
            kind: "slack".into(),
            url: "http://example.com/hook".into(),
            secret: None,
            events: vec![],
        };
        assert!(bad_url.validate().is_err());
        let bad_ev = AlertSinkConfig {
            kind: "discord".into(),
            url: "https://discord.com/api/webhooks/1".into(),
            secret: None,
            events: vec!["bogus".into()],
        };
        assert!(bad_ev.validate().is_err());

        let good = AlertSinkConfig {
            kind: "webhook".into(),
            url: "http://127.0.0.1:9/hook".into(),
            secret: None,
            events: vec!["breach".into(), "hold".into()],
        };
        assert!(good.validate().is_ok());
        assert!(good.wants("breach"));
        assert!(!good.wants("bypass"));

        // Event classification across breach, failed transition, bypass, held, and ignored.
        let breach_ev = EngineEvent::BudgetBreach(hekma_engine::BudgetBreachEvent {
            schema_version: 1,
            instance: Some("bot".into()),
            run_id: "run_1".into(),
            dimension: hekma_engine::BreachDimension::Tokens,
            scope: hekma_engine::BreachScope::PerRun,
            observed: 500,
            limit: 100,
            dollar_limit: None,
            dollar_observed: None,
            estimate_label: None,
            action: hekma_engine::BreachAction::Block,
            metering_source: "engine-observed".into(),
            at: "2026-12-26T00:00:00Z".into(),
            control_depth: None,
            policy: None,
            labels: Vec::new(),
        });
        assert_eq!(classify_event(&breach_ev).unwrap().category, "breach");

        let failed_ev = EngineEvent::Transition(hekma_engine::TransitionEvent {
            schema_version: 1,
            instance: "bot".into(),
            prior_state: hekma_engine::LifecycleState::Running,
            new_state: hekma_engine::LifecycleState::Failed,
            cause: hekma_engine::TransitionCause::StopGraceful,
            at: "2026-12-26T00:00:00Z".into(),
        });
        assert_eq!(classify_event(&failed_ev).unwrap().category, "crash_loop");

        let make_run_ev =
            |change: RunEventKind, status: hekma_engine::RunStatus, cause: Option<&str>| {
                EngineEvent::Run(hekma_engine::RunEvent {
                    schema_version: 1,
                    change,
                    run_id: hekma_engine::RunId::mint(),
                    parent_run_id: None,
                    instance: Some("bot".into()),
                    control_depth: hekma_engine::ControlDepth::Observed,
                    wire_path: true,
                    status,
                    prior_status: None,
                    prior_control_depth: None,
                    prior_wire_path: None,
                    anomalies: Vec::new(),
                    labels: Vec::new(),
                    prior_labels: None,
                    limits: None,
                    prior_limits: None,
                    limits_layer: None,
                    cause: cause.map(str::to_string),
                    policies: Vec::new(),
                    silent_ends_at: None,
                    at: "2026-12-26T00:00:00Z".into(),
                })
            };
        let bypass_ev = make_run_ev(
            RunEventKind::BypassDetected,
            hekma_engine::RunStatus::Active,
            Some("api.openai.com:443"),
        );
        assert_eq!(classify_event(&bypass_ev).unwrap().category, "bypass");

        let hold_ev = make_run_ev(
            RunEventKind::StatusChanged,
            hekma_engine::RunStatus::Held,
            None,
        );
        assert_eq!(classify_event(&hold_ev).unwrap().category, "hold");

        // AlertDispatcher receives an event over broadcast and delivers to a loopback server.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<String>();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let _ = done_tx.send(String::from_utf8_lossy(&buf[..n]).to_string());
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                );
            }
        });
        let (bcast_tx, bcast_rx) = broadcast::channel(8);
        let sink = ResolvedAlertSink {
            config: AlertSinkConfig {
                kind: "slack".into(),
                url: format!("http://{addr}/slack"),
                secret: None,
                events: vec!["breach".into()],
            },
            hmac_secret: None,
        };
        let diag_sink: DiagnosticSink =
            std::sync::Arc::new(std::sync::Mutex::new(Box::new(std::io::sink())));
        let dispatcher = AlertDispatcher::start(bcast_rx, vec![sink], false, diag_sink);
        // Send an unmatched event (filtered out) and a matched breach event.
        let _ = bcast_tx.send(bypass_ev);
        let _ = bcast_tx.send(breach_ev);
        let body = tokio::time::timeout(Duration::from_secs(5), done_rx)
            .await
            .expect("webhook delivered in time")
            .unwrap();
        assert!(body.contains("Budget breach"), "{body}");
        dispatcher.shutdown(Duration::from_secs(2)).await;
    }
}
