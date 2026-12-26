//! The plain-HTTP OTLP POST client (AD-21): one hyper-util legacy client
//! over an `HttpConnector` — the ~20-line plain-HTTP variant of the metering
//! listener's forward client, rebuilt host-side with types ALREADY in the
//! host's normal dependency closure (hyper / hyper-util / http / bytes —
//! zero new packages in `cargo tree -p hekma-host -e normal`).
//!
//! Wire rules: `POST <endpoint>/v1/metrics`, `Content-Type: application/json`;
//! `200` = delivered; `429`/`502`/`503`/`504`, bounded timeouts, and transient
//! transport errors (connect/reset/broken pipe/EOF/refused, excluding TLS
//! certificate/handshake misconfigurations) are RETRYABLE within the bounded
//! attempt budget; everything else is TERMINAL for the batch — the task layer
//! decides retries, this layer classifies ONE attempt. Every attempt is
//! bounded by an explicit timeout: the export path can never hang supervision
//! (the AD-21 liveness rule).

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::CertificateDer;

/// Story 24-5: the connector both schemes share (`http://` passes through,
/// `https://` dials TLS over the in-tree rustls + ring pair).
type Connector = hyper_rustls::HttpsConnector<HttpConnector>;

/// Story 24-5 (`--otlp-ca-file`): read a PEM file's certificates, to trust
/// beside the vendored public roots. A file that cannot be read or holds no
/// certificate is a refusal naming it.
pub fn load_ca_file(path: &std::path::Path) -> Result<Vec<CertificateDer<'static>>, String> {
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(path)
        .map_err(|err| format!("--otlp-ca-file {} could not be read: {err}", path.display()))?
        .collect::<Result<_, _>>()
        .map_err(|err| format!("--otlp-ca-file {} is not valid PEM: {err}", path.display()))?;
    if certs.is_empty() {
        return Err(format!(
            "--otlp-ca-file {} holds no PEM certificate",
            path.display()
        ));
    }
    Ok(certs)
}

/// The client TLS configuration: the vendored public roots (webpki-roots —
/// no system trust store) plus `extra` roots.
fn tls_config(extra: Vec<CertificateDer<'static>>) -> Result<rustls::ClientConfig, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    for cert in extra {
        roots
            .add(cert)
            .map_err(|err| format!("the --otlp-ca-file certificate is not usable: {err}"))?;
    }
    #[allow(deprecated)]
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|err| format!("could not configure TLS: {err}"))?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

/// The bounded per-attempt POST timeout: a collector that accepts and stalls
/// is classified RETRYABLE when it trips this, never an unbounded hang.
pub const POST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The bounded retry budget for one flush's retryable failures: the FIRST
/// attempt plus at most [`RETRY_ATTEMPTS`] - 1 retries with a small backoff —
/// bounded total work per flush, never a retry storm.
pub const RETRY_ATTEMPTS: u32 = 3;

/// The backoff between retryable attempts (flat and small — a live collector
/// recovers in seconds or the batch is dropped this flush and re-exported
/// with the next cumulative snapshot anyway).
pub const RETRY_BACKOFF: std::time::Duration = std::time::Duration::from_millis(200);

/// Maximum backoff cap when honoring a collector's `Retry-After` header.
const MAX_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

/// Whether an accumulated lowercase error chain looks transient (connect
/// failure, reset, premature EOF, timeout) rather than a permanent TLS
/// certificate/handshake misconfiguration.
fn is_transient_error_text(is_connect: bool, full_lower_msg: &str) -> bool {
    if full_lower_msg.contains("certificate")
        || full_lower_msg.contains("tls")
        || full_lower_msg.contains("handshake")
        || full_lower_msg.contains("unknownissuer")
        || full_lower_msg.contains("invalidcertificate")
    {
        return false;
    }
    is_connect
        || full_lower_msg.contains("connection reset")
        || full_lower_msg.contains("broken pipe")
        || full_lower_msg.contains("timed out")
        || full_lower_msg.contains("closed before message completed")
        || full_lower_msg.contains("unexpected eof")
        || full_lower_msg.contains("connection refused")
}

/// Whether a hyper client error looks transient (connection reset, connect
/// failure during collector rolling restart, incomplete message, or timeout)
/// and worth retrying within the bounded attempt budget. Walks the full
/// `std::error::Error::source()` chain because `hyper_util`'s outer `Display`
/// omits the underlying TLS/IO cause.
fn is_transient_transport_error(err: &hyper_util::client::legacy::Error) -> bool {
    let mut chain = err.to_string();
    let mut source: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(err);
    while let Some(s) = source {
        chain.push_str(": ");
        chain.push_str(&s.to_string());
        source = s.source();
    }
    is_transient_error_text(err.is_connect(), &chain.to_ascii_lowercase())
}

/// Parse an integer-seconds `Retry-After` header capped at [`MAX_RETRY_AFTER`].
fn parse_retry_after(headers: &http::HeaderMap) -> Option<std::time::Duration> {
    let raw = headers
        .get(http::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim();
    let secs: u64 = raw.parse().ok()?;
    Some(std::time::Duration::from_secs(secs).min(MAX_RETRY_AFTER))
}

/// Compute exponential backoff with light deterministic-jitter spread for retry
/// `attempt` (1-indexed: attempt 1 -> ~200ms, attempt 2 -> ~400ms), never
/// exceeding [`MAX_RETRY_AFTER`].
fn retry_delay(attempt: u32, hint: Option<std::time::Duration>) -> std::time::Duration {
    if let Some(d) = hint {
        return d.min(MAX_RETRY_AFTER);
    }
    let shift = attempt.saturating_sub(1).min(4);
    let base_ms = (RETRY_BACKOFF.as_millis() as u64).saturating_mul(1u64 << shift);
    // Cheap +0..25% additive jitter from sub-second nanos (no extra RNG dep),
    // keeping attempt 1 in [200ms, 250ms] and attempt 2 in [400ms, 500ms] so
    // backoff stays strictly monotonic and never drops below RETRY_BACKOFF.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let spread = (base_ms / 4).max(1);
    let jitter = nanos % (spread + 1);
    let ms = base_ms.saturating_add(jitter);
    std::time::Duration::from_millis(ms).min(MAX_RETRY_AFTER)
}

/// The outcome of ONE POST attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostOutcome {
    /// HTTP 200 with an EMPTY `partialSuccess` — the batch was accepted
    /// whole.
    Delivered,
    /// HTTP 200 whose `partialSuccess` is NON-EMPTY (rejected points and/or
    /// an error message, P3b): the batch landed but the collector rejected
    /// part of it — the task must surface the rejection and count the
    /// points, never swallow a partial loss as a clean `200`.
    DeliveredWithRejections {
        /// The `rejectedMetricPoints` count the collector reported.
        rejected_points: u64,
        /// The collector's `errorMessage` (possibly empty when only the
        /// count was reported).
        error_message: String,
    },
    /// A transient failure worth retrying within the bounded budget
    /// (429 / 502 / 503 / 504, transient transport error, or attempt timed out).
    Retryable(String),
    /// A failure that will not change on retry (client 4xx, invalid request,
    /// TLS config mismatch) — terminal for the batch.
    Terminal(String),
}

/// The configured, ready-to-post exporter client.
pub struct OtlpClient {
    /// The full POST URL (`<endpoint>/v1/metrics`).
    post_url: String,
    /// Hot-reloadable resolved headers (secret references already resolved —
    /// wrapped in a shared `RwLock` so the host's live secret rotation refreshes
    /// OTLP auth headers in place without recreating the HTTP pool; Debug is
    /// manually redacted below).
    headers: std::sync::Arc<std::sync::RwLock<Vec<(String, String)>>>,
    /// The shared legacy client (connection pooling on the host runtime).
    client: Client<Connector, Full<Bytes>>,
}

impl OtlpClient {
    /// Build a client for `endpoint` (validated by [`validate_endpoint`])
    /// with startup-resolved `headers`.
    /// Trusting `ca_file`'s roots beside the vendored public
    /// roots for an `https://` collector (story 24-5).
    pub fn with_ca(
        endpoint: &str,
        headers: Vec<(String, String)>,
        ca_file: Option<&std::path::Path>,
    ) -> Result<Self, String> {
        Self::with_shared_headers(
            endpoint,
            std::sync::Arc::new(std::sync::RwLock::new(headers)),
            ca_file,
        )
    }

    /// [`Self::with_ca`] sharing a live-reloaded header table (Phase 3B / PR 3.5).
    pub fn with_shared_headers(
        endpoint: &str,
        headers: std::sync::Arc<std::sync::RwLock<Vec<(String, String)>>>,
        ca_file: Option<&std::path::Path>,
    ) -> Result<Self, String> {
        let post_url = build_post_url(endpoint)?;
        let extra = match ca_file {
            Some(path) => load_ca_file(path)?,
            None => Vec::new(),
        };
        let mut http = HttpConnector::new();
        http.enforce_http(false);
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_tls_config(tls_config(extra)?)
            .https_or_http()
            .enable_http1()
            .wrap_connector(http);
        Ok(OtlpClient {
            post_url,
            headers,
            client: Client::builder(TokioExecutor::new()).build(connector),
        })
    }

    /// The full POST URL (exposed for the startup notice and tests).
    pub fn post_url(&self) -> &str {
        &self.post_url
    }

    /// ONE bounded POST attempt of a rendered JSON body. Never panics, never
    /// blocks past [`POST_TIMEOUT`] (the body drain carries its own bound of
    /// the same shape).
    #[cfg_attr(not(test), allow(dead_code))]
    pub async fn post_once(&self, body: String) -> PostOutcome {
        let (outcome, _) = self.post_once_with_hint(Bytes::from(body)).await;
        outcome
    }

    /// Internal single POST attempt taking a refcounted [`Bytes`] body (zero
    /// buffer clones across retries) and returning an optional `Retry-After`
    /// delay alongside the classified [`PostOutcome`].
    async fn post_once_with_hint(&self, body: Bytes) -> (PostOutcome, Option<std::time::Duration>) {
        let mut builder = http::Request::builder()
            .method(http::Method::POST)
            .uri(&self.post_url)
            .header(http::header::CONTENT_TYPE, "application/json");
        let headers_snapshot = self
            .headers
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        for (name, value) in &headers_snapshot {
            // `Builder::header` is infallible for well-formed values and
            // returns the builder; an INVALID header value flips the
            // builder's error state, surfaced at `body()` below — so the
            // loop carries the builder straight through.
            builder = builder.header(name.as_str(), value.as_str());
        }
        let request = match builder.body(Full::new(body)) {
            Ok(request) => request,
            Err(err) => {
                return (
                    PostOutcome::Terminal(format!("could not build the POST: {err}")),
                    None,
                )
            }
        };
        let attempt = self.client.request(request);
        let response = match tokio::time::timeout(POST_TIMEOUT, attempt).await {
            Ok(Ok(response)) => response,
            Ok(Err(err)) => {
                if is_transient_transport_error(&err) {
                    return (
                        PostOutcome::Retryable(format!("the POST failed transiently: {err}")),
                        None,
                    );
                }
                return (
                    PostOutcome::Terminal(format!("the POST failed: {err}")),
                    None,
                );
            }
            Err(_elapsed) => {
                return (
                    PostOutcome::Retryable(
                        "the POST timed out (retryable within the bounded budget)".to_string(),
                    ),
                    None,
                )
            }
        };
        let status = response.status();
        let retry_after = parse_retry_after(response.headers());
        // Drain the response body to completion, BOUNDED (P3a): an
        // undrained body pins its pooled connection until idle eviction —
        // the "connection pooling on the host runtime" claim above is only
        // true if every response is consumed. The status already decided
        // the classification, so a drain failure or a trickling body is
        // hygiene-only (the connection is dropped, never the batch).
        let body_bytes = match tokio::time::timeout(
            POST_TIMEOUT,
            BodyExt::collect(response.into_body()),
        )
        .await
        {
            Ok(Ok(collected)) => collected.to_bytes(),
            _ => Bytes::new(),
        };
        let outcome = match status.as_u16() {
            200 => match parse_partial_success(&body_bytes) {
                // A non-empty partialSuccess is a PARTIAL loss (P3b):
                // delivered, but the rejected points are named and counted
                // by the task — never a silent swallow.
                Some((rejected_points, error_message)) => PostOutcome::DeliveredWithRejections {
                    rejected_points,
                    error_message,
                },
                None => PostOutcome::Delivered,
            },
            429 | 502 | 503 | 504 => {
                PostOutcome::Retryable(format!("the collector answered {status} (retryable)"))
            }
            other => PostOutcome::Terminal(format!(
                "the collector answered {other} (terminal for this batch)"
            )),
        };
        (outcome, retry_after)
    }
}

/// Parse a 200 body's `partialSuccess` (P3b): `Some((rejected_points,
/// error_message))` when the collector reports a NON-EMPTY partial success —
/// rejected metric points > 0 and/or an error message. An empty object, an
/// absent field, or a non-JSON body is a clean acceptance (`None`) — the
/// standard's shape, not a guess.
fn parse_partial_success(body: &[u8]) -> Option<(u64, String)> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let partial = value.get("partialSuccess")?;
    let rejected_points = partial
        .get("rejectedMetricPoints")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let error_message = partial
        .get("errorMessage")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_string();
    if rejected_points > 0 || !error_message.is_empty() {
        Some((rejected_points, error_message))
    } else {
        None
    }
}

/// One flush's delivery: up to [`RETRY_ATTEMPTS`] bounded attempts with
/// [`RETRY_BACKOFF`] between retryable failures. Returns the LAST outcome
/// when the budget runs out (the task surfaces it and counts the batch).
/// A `200` — clean or with rejections — and a terminal failure both return
/// immediately: only the RETRYABLE class consumes budget.
pub async fn deliver(client: &OtlpClient, body: impl Into<Bytes>) -> PostOutcome {
    let body: Bytes = body.into();
    let (mut outcome, mut hint) = client.post_once_with_hint(body.clone()).await;
    for attempt in 1..RETRY_ATTEMPTS {
        match outcome {
            PostOutcome::Delivered
            | PostOutcome::DeliveredWithRejections { .. }
            | PostOutcome::Terminal(_) => return outcome,
            PostOutcome::Retryable(_) => {
                tokio::time::sleep(retry_delay(attempt, hint)).await;
                let next = client.post_once_with_hint(body.clone()).await;
                outcome = next.0;
                hint = next.1;
            }
        }
    }
    outcome
}

/// Strict `--otlp-endpoint` VALIDATION (P3c) — the refusal surface
/// [`OtlpOptions::from_flags`]/[`OtlpOptions::validate`](super::OtlpOptions::validate)
/// consults BEFORE anything is built or dialed, so a malformed endpoint is a
/// rejected INVOCATION (usage class), never a runtime surprise:
///
/// * the URL shape must already pass [`build_post_url`] (http-only scheme,
///   usable authority);
/// * NO query string or fragment (`?`/`#`) — the POST URL is not a template
///   and silently dropping either would POST somewhere the operator did not
///   name;
/// * the authority's port, when present, must be NUMERIC (an unparseable
///   port would die at dial time inside the export loop instead of at flag
///   parse);
/// * the endpoint must NOT already end in `/v1/metrics` — the path is
///   APPENDED by [`build_post_url`], and a doubled
///   `/v1/metrics/v1/metrics` is a collector 404 the operator would have to
///   debug from the export loop.
pub fn validate_endpoint(endpoint: &str) -> Result<(), String> {
    // Shape first (scheme + authority sanity, shared with the builder).
    build_post_url(endpoint).map(|_| ())?;
    if endpoint.contains(['?', '#']) {
        return Err(format!(
            "the OTLP endpoint must not carry a query string or fragment (got \
             {endpoint:?}) — pass the base URL only; the exporter appends the \
             OTLP path itself"
        ));
    }
    let authority = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"))
        .unwrap_or(endpoint)
        .split('/')
        .next()
        .unwrap_or("");
    if !port_is_numeric(authority) {
        return Err(format!(
            "the OTLP endpoint's port must be numeric (got {endpoint:?}) — an \
             unparseable port would only fail later, inside the export loop"
        ));
    }
    if endpoint.trim_end_matches('/').ends_with("/v1/metrics") {
        return Err(format!(
            "the OTLP endpoint must be the BASE URL, not the full metrics path \
             (got {endpoint:?}) — the exporter appends /v1/metrics itself"
        ));
    }
    Ok(())
}

/// Whether `authority`'s port segment (when present) is numeric — handles
/// the bracketed IPv6 literal form (`[::1]:4318`) as well as `host:port`.
fn port_is_numeric(authority: &str) -> bool {
    let port = if let Some(rest) = authority.strip_prefix('[') {
        match rest.split_once(']') {
            Some((_host, tail)) => tail.strip_prefix(':'),
            None => None,
        }
    } else {
        authority.rsplit_once(':').map(|(_, port)| port)
    };
    match port {
        None => true,
        Some(port) => !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()),
    }
}

/// Validate an `--otlp-endpoint` value and derive the POST URL: an
/// `http://` or (story 24-5) `https://` `host[:port][/base]` URL; anything
/// else is a typed refusal. The strict
/// flag-time refusals live in [`validate_endpoint`]; this builder only
/// APPENDS the `/v1/metrics` path when the base does not already end in it
/// (P3c — a library caller reaching here directly cannot mint a doubled
/// path).
pub fn build_post_url(endpoint: &str) -> Result<String, String> {
    let (scheme, rest) = match endpoint
        .strip_prefix("http://")
        .map(|rest| ("http://", rest))
        .or_else(|| {
            endpoint
                .strip_prefix("https://")
                .map(|rest| ("https://", rest))
        }) {
        Some((scheme, rest)) if !rest.is_empty() => (scheme, rest),
        _ => {
            return Err(format!(
                "the OTLP endpoint must be an http:// or https:// URL like \
                 http://127.0.0.1:4318 (got {endpoint:?})"
            ));
        }
    };
    let (authority, base) = match rest.split_once('/') {
        Some((authority, base)) => (authority, Some(base)),
        None => (rest, None),
    };
    if authority.is_empty() || authority.contains(['@', ' ']) {
        return Err(format!(
            "the OTLP endpoint's host:port is not usable (got {authority:?})"
        ));
    }
    let base = match base {
        None => String::new(),
        Some(base) => {
            if base.is_empty() {
                String::new()
            } else {
                format!("/{}", base.trim_end_matches('/'))
            }
        }
    };
    // Append the OTLP path ONLY when the base does not already carry it.
    if base == "/v1/metrics" {
        return Ok(format!("{scheme}{authority}{base}"));
    }
    Ok(format!("{scheme}{authority}{base}/v1/metrics"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_post_url_appends_v1_metrics_to_the_endpoint() {
        assert_eq!(
            build_post_url("http://127.0.0.1:4318").unwrap(),
            "http://127.0.0.1:4318/v1/metrics"
        );
        assert_eq!(
            build_post_url("http://127.0.0.1:4318/").unwrap(),
            "http://127.0.0.1:4318/v1/metrics"
        );
        assert_eq!(
            build_post_url("http://collector.internal:4318/otel").unwrap(),
            "http://collector.internal:4318/otel/v1/metrics"
        );
    }

    #[test]
    fn https_is_accepted_and_keeps_its_scheme() {
        // Story 24-5: https:// collectors are supported.
        assert_eq!(
            build_post_url("https://collector.example.com").unwrap(),
            "https://collector.example.com/v1/metrics"
        );
        assert_eq!(
            build_post_url("https://collector.example.com:4318/base/").unwrap(),
            "https://collector.example.com:4318/base/v1/metrics"
        );
        assert!(validate_endpoint("https://collector.example.com:x").is_err());
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("empty.pem");
        std::fs::write(&empty, "").unwrap();
        assert!(load_ca_file(&empty)
            .unwrap_err()
            .contains("no PEM certificate"));
        assert!(load_ca_file(&dir.path().join("missing.pem"))
            .unwrap_err()
            .contains("could not be read"));
    }

    #[test]
    fn non_http_shapes_are_typed_refusals() {
        assert!(build_post_url("ftp://collector").is_err());
        assert!(build_post_url("collector:4318").is_err());
        assert!(build_post_url("http://").is_err());
        assert!(build_post_url("http:///path").is_err());
    }

    #[test]
    fn the_retry_budget_is_bounded_and_the_classes_are_named() {
        assert_eq!(RETRY_ATTEMPTS, 3);
        assert_eq!(POST_TIMEOUT, std::time::Duration::from_secs(5));
    }

    #[test]
    fn the_post_url_appends_v1_metrics_only_when_absent() {
        // P3c: a base already carrying the path is built VERBATIM (defense
        // in depth for a library caller bypassing validate) — never doubled.
        assert_eq!(
            build_post_url("http://127.0.0.1:4318/v1/metrics").unwrap(),
            "http://127.0.0.1:4318/v1/metrics"
        );
        assert_eq!(
            build_post_url("http://127.0.0.1:4318/v1/metrics/").unwrap(),
            "http://127.0.0.1:4318/v1/metrics"
        );
    }

    #[test]
    fn strict_endpoint_validation_refuses_query_fragments_ports_and_paths() {
        // P3c: the flag-time refusals — each names the offending value.
        let err = validate_endpoint("http://127.0.0.1:4318?token=x").unwrap_err();
        assert!(err.contains("query string"), "{err}");
        let err = validate_endpoint("http://127.0.0.1:4318#fragment").unwrap_err();
        assert!(err.contains("fragment"), "{err}");
        let err = validate_endpoint("http://127.0.0.1:otlp").unwrap_err();
        assert!(err.contains("numeric"), "{err}");
        let err = validate_endpoint("http://127.0.0.1:4318/v1/metrics").unwrap_err();
        assert!(err.contains("BASE URL"), "{err}");
        // The healthy shapes pass.
        assert!(validate_endpoint("http://127.0.0.1:4318").is_ok());
        assert!(validate_endpoint("http://collector.internal:4318/otel").is_ok());
        assert!(validate_endpoint("http://[::1]:4318").is_ok());
    }

    #[test]
    fn partial_success_parsing_names_rejected_points_and_messages() {
        // P3b: an empty/absent partialSuccess is a clean acceptance.
        assert_eq!(parse_partial_success(b""), None);
        assert_eq!(parse_partial_success(b"{}"), None);
        assert_eq!(parse_partial_success(br#"{"partialSuccess":{}}"#), None);
        // Rejected points, with and without a message.
        assert_eq!(
            parse_partial_success(br#"{"partialSuccess":{"rejectedMetricPoints":7}}"#),
            Some((7, "".to_string()))
        );
        assert_eq!(
            parse_partial_success(
                br#"{"partialSuccess":{"rejectedMetricPoints":3,"errorMessage":"unknown metric"}}"#
            ),
            Some((3, "unknown metric".to_string()))
        );
        // A message alone (count absent) is still a surfaced rejection.
        assert_eq!(
            parse_partial_success(br#"{"partialSuccess":{"errorMessage":"quota"}}"#),
            Some((0, "quota".to_string()))
        );
    }

    #[test]
    fn unclosed_bracketed_authorities_carry_no_port_constraint() {
        // The bracketed-IPv6 parser: an UNCLOSED bracket yields no port
        // segment at all, so the numeric-port rule cannot apply (`true` —
        // malformed-shape refusals belong to the URL shape checks, and a
        // missing port is the "use the default port" case like a bare host).
        assert!(port_is_numeric("[2001:db8::1"));
        // The sane bracketed forms around it: a numeric port passes and a
        // non-numeric (or empty) one is refused.
        assert!(port_is_numeric("[::1]:4318"));
        assert!(!port_is_numeric("[::1]:x"));
        assert!(!port_is_numeric("[::1]:"));
    }

    #[tokio::test]
    async fn an_invalid_header_value_surfaces_terminal_named_at_the_builder() {
        // A header VALUE the HTTP builder rejects (a CR/LF is
        // response-splitting material): the flag-time P4b parse refuses
        // such values on the CLI path, but `OtlpClient::with_ca` is a public
        // lib surface taking arbitrary pairs — for a library caller the
        // builder's own error state is the defense, and the failure is
        // TERMINAL for the batch, named at the builder, BEFORE anything is
        // dialed (port 1 is never contacted: the request build fails
        // first; a non-ASCII letter such as é is legal obs-text and
        // passes the builder).
        let client = OtlpClient::with_ca(
            "http://127.0.0.1:1",
            vec![("x-tenant".to_string(), "bad\r\nvalue".to_string())],
            None,
        )
        .expect("the endpoint itself is valid");
        match client.post_once("{}".to_string()).await {
            PostOutcome::Terminal(msg) => assert!(
                msg.starts_with("could not build the POST:"),
                "the builder fault is named: {msg}"
            ),
            other => panic!("an invalid header value is terminal, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_stalling_collector_trips_the_bounded_post_timeout_as_retryable() {
        // A collector that ACCEPTS and then never answers: the attempt is
        // classified RETRYABLE when the explicit POST_TIMEOUT bound trips —
        // never an unbounded hang (the AD-21 liveness rule). The listener
        // holds every accepted connection open for its whole life.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming().flatten() {
                held.push(stream);
            }
        });
        let client = OtlpClient::with_ca(&format!("http://{addr}"), Vec::new(), None).unwrap();
        let start = std::time::Instant::now();
        let outcome = client.post_once("{}".to_string()).await;
        assert_eq!(
            outcome,
            PostOutcome::Retryable(
                "the POST timed out (retryable within the bounded budget)".to_string()
            )
        );
        assert!(
            start.elapsed() >= POST_TIMEOUT,
            "the explicit bound decided the outcome"
        );
    }

    #[test]
    fn the_port_rule_finds_no_port_in_an_unterminated_ipv6_literal() {
        // The numeric-port rule only judges a port it can find, and an
        // unterminated IPv6 literal carries none. Whether the endpoint as a
        // whole is refused is the other checks' business, not this rule's.
        assert!(port_is_numeric("[::1"));
        // A terminated literal with a non-numeric port is still refused.
        assert!(!port_is_numeric("[::1]:otlp"));
    }

    /// A loopback collector that answers each scripted raw response on its
    /// own connection, in order, after reading the full request. Resolves to
    /// how many requests it answered.
    async fn scripted_collector(
        responses: Vec<&'static str>,
    ) -> (String, tokio::task::JoinHandle<usize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let mut answered = 0;
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let read = stream.read(&mut chunk).await.unwrap();
                    assert!(read > 0, "the client closed before sending its request");
                    request.extend_from_slice(&chunk[..read]);
                    let text = String::from_utf8_lossy(&request).to_string();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text[..end]
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                name.eq_ignore_ascii_case("content-length")
                                    .then(|| value.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if request.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                stream.write_all(response.as_bytes()).await.unwrap();
                stream.shutdown().await.unwrap();
                answered += 1;
            }
            answered
        });
        (format!("http://{addr}"), task)
    }

    #[tokio::test]
    async fn a_header_value_that_cannot_ride_http_is_terminal_before_any_dial() {
        // Nothing listens at this endpoint: the attempt fails while BUILDING
        // the request, so it never dials.
        let client = OtlpClient::with_ca(
            "http://127.0.0.1:9",
            vec![("x-tenant".to_string(), "line\nbreak".to_string())],
            None,
        )
        .unwrap();
        match client.post_once("{}".to_string()).await {
            PostOutcome::Terminal(message) => {
                assert!(message.contains("could not build the POST"), "{message}");
                assert!(
                    !message.contains("line\nbreak"),
                    "the header value is never echoed: {message}"
                );
            }
            other => panic!("expected a terminal build failure, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_response_body_cut_short_still_counts_as_delivered_by_its_status() {
        // The status decides the class; a body that ends before its declared
        // length is drain hygiene only, never a lost batch.
        let (endpoint, collector) = scripted_collector(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 64\r\nConnection: close\r\n\r\n{}",
        ])
        .await;
        let client = OtlpClient::with_ca(&endpoint, Vec::new(), None).unwrap();
        assert_eq!(
            client.post_once("{}".to_string()).await,
            PostOutcome::Delivered
        );
        assert_eq!(collector.await.unwrap(), 1);
    }

    #[tokio::test]
    async fn a_collector_that_accepts_and_never_answers_is_retryable_at_the_post_bound() {
        // The listener is bound but never accepts: the connection lands in
        // the kernel's backlog, the request is written, and no answer ever
        // comes. The attempt ends at its own bound as a RETRYABLE outcome,
        // never a hang.
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", silent.local_addr().unwrap());
        let client = OtlpClient::with_ca(&endpoint, Vec::new(), None).unwrap();
        match client.post_once("{}".to_string()).await {
            PostOutcome::Retryable(message) => {
                assert!(message.contains("timed out"), "{message}");
            }
            other => panic!("expected a retryable timeout, got {other:?}"),
        }
        drop(silent);
    }

    #[tokio::test]
    async fn a_collector_that_stays_unavailable_spends_the_whole_retry_budget() {
        let unavailable = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\
                           Connection: close\r\n\r\n";
        let (endpoint, collector) =
            scripted_collector(vec![unavailable; RETRY_ATTEMPTS as usize]).await;
        let client = OtlpClient::with_ca(&endpoint, Vec::new(), None).unwrap();
        match deliver(&client, "{}".to_string()).await {
            PostOutcome::Retryable(message) => {
                assert!(
                    message.contains("503"),
                    "the last outcome names it: {message}"
                );
            }
            other => panic!("expected the last retryable outcome, got {other:?}"),
        }
        assert_eq!(
            collector.await.unwrap(),
            RETRY_ATTEMPTS as usize,
            "every attempt in the budget reached the collector, and no more"
        );
    }

    #[tokio::test]
    async fn a_502_bad_gateway_recovers_on_retry_and_honors_retry_after() {
        let bad_gateway = "HTTP/1.1 502 Bad Gateway\r\nRetry-After: 0\r\nContent-Length: 0\r\n\
                           Connection: close\r\n\r\n";
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
        let (endpoint, collector) = scripted_collector(vec![bad_gateway, ok]).await;
        let client = OtlpClient::with_ca(&endpoint, Vec::new(), None).unwrap();
        assert_eq!(
            deliver(&client, "{}".to_string()).await,
            PostOutcome::Delivered
        );
        assert_eq!(collector.await.unwrap(), 2);
    }

    #[test]
    fn tls_cert_errors_stay_terminal_while_resets_are_retryable_and_backoff_scales() {
        assert!(!is_transient_error_text(
            true,
            "client error (connect): invalid peer certificate: unknownissuer"
        ));
        assert!(!is_transient_error_text(
            true,
            "client error (connect): tls handshake eof"
        ));
        assert!(is_transient_error_text(
            false,
            "client error (sendrequest): connection reset by peer"
        ));
        assert!(is_transient_error_text(
            true,
            "client error (connect): tcp connect error: connection refused"
        ));
        let d1 = retry_delay(1, None);
        let d2 = retry_delay(2, None);
        assert!(d1 >= RETRY_BACKOFF && d1 <= MAX_RETRY_AFTER, "{d1:?}");
        assert!(d2 > d1 && d2 <= MAX_RETRY_AFTER, "{d1:?} vs {d2:?}");
        assert_eq!(
            retry_delay(1, Some(std::time::Duration::from_secs(1))),
            std::time::Duration::from_secs(1)
        );
    }

    #[tokio::test]
    async fn connection_refused_is_classified_retryable() {
        // Bind and immediately drop so the port refuses connections.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let client = OtlpClient::with_ca(&format!("http://{addr}"), Vec::new(), None).unwrap();
        match client.post_once("{}".to_string()).await {
            PostOutcome::Retryable(msg) => {
                assert!(msg.contains("transiently"), "{msg}");
            }
            other => panic!("expected retryable connect error, got {other:?}"),
        }
    }

    #[test]
    fn load_ca_file_and_retry_after_validate_inputs() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.pem");
        assert!(load_ca_file(&missing).is_err());

        let empty = dir.path().join("empty.pem");
        std::fs::write(&empty, "").unwrap();
        assert!(load_ca_file(&empty).unwrap_err().contains("holds no PEM"));

        let malformed = dir.path().join("bad.pem");
        std::fs::write(
            &malformed,
            "-----BEGIN CERTIFICATE-----\n!!!bad!!!\n-----END CERTIFICATE-----\n",
        )
        .unwrap();
        assert!(load_ca_file(&malformed)
            .unwrap_err()
            .contains("not valid PEM"));

        let unusable = vec![CertificateDer::from(vec![0u8, 1, 2, 3])];
        assert!(tls_config(unusable).unwrap_err().contains("not usable"));

        let mut headers = http::HeaderMap::new();
        assert_eq!(parse_retry_after(&headers), None);
        headers.insert(
            http::header::RETRY_AFTER,
            http::HeaderValue::from_static("99"),
        );
        assert_eq!(parse_retry_after(&headers), Some(MAX_RETRY_AFTER));
        headers.insert(
            http::header::RETRY_AFTER,
            http::HeaderValue::from_static("not-a-number"),
        );
        assert_eq!(parse_retry_after(&headers), None);
    }
}
