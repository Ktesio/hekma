//! The call state machine of the shared Metering Proxy (story 23-1).
//!
//! Per call, before any upstream dial and reading only the published
//! snapshot: refuse a bad target, take a concurrency slot, identify the Run
//! ([`super::identify`]), ensure a new wire Run through the writer (the only
//! hot-path wait on it, bounded), take a record permit, apply the `block`
//! disposition over the Run's ancestor chain, strip every `x-hekma-*`
//! header, add the outbound identity headers, check the outbound URI's
//! authority, forward (never following a redirect), relay the buffered
//! response with the breach header, and submit the call's records.
//!
//! A client that disconnects drops this future: the upstream request is
//! cancelled with it and a drop guard records `client-disconnect` (or
//! `shutdown` while the host stops) with unknown tokens.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::header::{HeaderName, HeaderValue};
use hyper::{HeaderMap, Method, Request, Response, Uri};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::identify::{bearer, identify, Attribution, CallFacts, Identified, Refusal, Target, Via};
use super::records::{new_call_id, RecordPump};
use super::wire::{self, WireError};
use crate::domain::calls::{
    record_model, CallDisposition, CallOutcome, CallRecord, CallStart, StatusClass,
};
use crate::domain::credential::IssuedCredentials;
use crate::domain::pipeline::ProxiedUsage;
use crate::domain::runs::announce::{AnnounceClaim, Claimed};
use crate::domain::runs::snapshot::{Disposition, Effective, SnapshotPublisher};
use crate::domain::runs::wire::{ensure_wire_run, Ensured, WireIdentity};
use crate::domain::RunId;
use crate::metering::relay::{
    drain_request_body, is_sse, strip_hop_by_hop, ForwardClient, MAX_RELAY_BODY_BYTES,
};
use crate::metering::stream::{
    redact_all_opt, redaction_needles, ProxyBody, SlidingRedactor, StreamingRelayBody,
};
use crate::ports::ProcessFingerprint;

/// Wrap a buffered `Full<Bytes>` response in [`ProxyBody::Full`].
fn full_response(resp: Response<Full<Bytes>>) -> Response<ProxyBody> {
    resp.map(ProxyBody::Full)
}

/// Whether a response carries any non-`identity` `Content-Encoding` header.
/// Under key custody, compressed responses are refused because redaction cannot
/// inspect compressed payloads (even though we sent `Accept-Encoding: identity`).
fn has_non_identity_encoding(headers: &HeaderMap) -> bool {
    headers
        .get_all(hyper::header::CONTENT_ENCODING)
        .iter()
        .any(|val| {
            match val.to_str() {
                Ok(s) => s
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .any(|t| !t.eq_ignore_ascii_case("identity")),
                // Non-UTF-8 Content-Encoding cannot be verified as identity: refuse.
                Err(_) => true,
            }
        })
}

/// Counters of calls refused before a Run was identified (noted at most once
/// a minute, never recorded against a Run).
#[derive(Debug, Default)]
pub(crate) struct RefusalCounters {
    pub credential_in_url: AtomicU64,
    pub unknown_credential: AtomicU64,
    pub credential_revoked: AtomicU64,
    pub custody_unavailable: AtomicU64,
    pub out_of_scope: AtomicU64,
    pub no_route: AtomicU64,
    pub bad_target: AtomicU64,
    pub bad_host: AtomicU64,
    pub path_not_allowed: AtomicU64,
    /// Story 22-5: calls beyond loopback with no credential, and
    /// proxy-access credentials presented on another binding's prefix.
    pub authentication_required: AtomicU64,
    pub credential_out_of_scope: AtomicU64,
    /// Story 22-3: unscented calls served under `shadow` and refused under
    /// `enforce`.
    pub unscented_served: AtomicU64,
    pub unscented_refused: AtomicU64,
    pub busy: AtomicU64,
    /// Story 23-4: calls refused because their Run's hold queue was full.
    pub hold_full: AtomicU64,
    pub ignored_hints: AtomicU64,
    pub capped_hints: AtomicU64,
    /// Story 23-2: header announces that created their Run (and minted),
    /// renewed an open one, or could not claim (a cap, a gone parent, a
    /// bound label) and stayed on the parent or binding Run.
    pub announce_created: AtomicU64,
    pub announce_renewed: AtomicU64,
    pub announce_capped: AtomicU64,
    /// Responses buffered past the byte budget: the provider had already
    /// billed the call, so it is recorded and relayed, never refused.
    pub relay_overshoot: AtomicU64,
    /// The minute of the last capped-hint note.
    pub hint_note_minute: AtomicU64,
    /// The minute of the last over-budget relay note.
    pub overshoot_note_minute: AtomicU64,
    /// The minute of the last accept-error note.
    pub accept_note_minute: AtomicU64,
}

/// True at most once a minute per `last` (a rate limit for notes that
/// must never be one per call).
fn once_a_minute(last: &AtomicU64) -> bool {
    let minute = crate::time::now_unix_secs() / 60;
    let seen = last.load(Ordering::Relaxed);
    seen != minute
        && last
            .compare_exchange(seen, minute, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
}

/// One pending Run creation per identity: concurrent first calls share it.
pub(crate) type PendingCreations =
    std::sync::Mutex<std::collections::HashMap<(String, String), Arc<tokio::sync::Mutex<()>>>>;

/// Everything a call reads, shared by every connection.
pub(crate) struct ProxyShared {
    pub snapshot: Arc<SnapshotPublisher>,
    pub pump: Arc<RecordPump>,
    pub client: ForwardClient,
    /// Story 21-8: this run's serve-flag override of the stored
    /// identity-header setting (`None` follows the stored setting).
    pub identity_headers_flag: Option<bool>,
    pub inflight: Arc<Semaphore>,
    /// The admission slots' total.
    pub max_calls: usize,
    /// The buffered-byte budget, in KiB permits.
    pub buffered_kib: Arc<Semaphore>,
    pub counters: RefusalCounters,
    /// This proxy's own `127.0.0.1:<port>` (an absolute-form target naming
    /// it is accepted).
    pub authority: String,
    pub owner: Option<ProcessFingerprint>,
    pub stopping: Arc<AtomicBool>,
    /// One pending creation per identity (concurrent first calls share it).
    pub pending: PendingCreations,
    pub diagnostics: Arc<dyn Fn(String) + Send + Sync>,
    /// The minute of the last pre-identification refusal note.
    pub last_note_minute: AtomicU64,
    /// Story 22-2: the custody cache — the swap's value source (in-memory
    /// only; a missing entry means the key was never seeded or its refresh
    /// never succeeded, and the call is refused, never forwarded bare).
    pub custody: Arc<crate::domain::custody::CustodyCache>,
    /// Story 22-2: the Host header values beyond the loopback literals the
    /// guard accepts (`--proxy-allowed-hosts`).
    pub allowed_hosts: Arc<[String]>,
    /// Story 22-2: the `Origin` values the guard accepts
    /// (`--proxy-allowed-origins`); an `Origin` NOT on the list is refused.
    pub allowed_origins: Arc<[String]>,
    /// Story 22-5: the listener binds beyond loopback (TLS on, every call
    /// from a non-loopback peer authenticates, `hk_pxy_` honoured).
    pub beyond_loopback: bool,
    /// Story 23-4: the per-Run hold queues.
    pub holds: Arc<super::hold::HoldQueues>,
    /// Phase 4A (PR 4.2): opt-in pre-flight spend reservations preventing
    /// parallel-burst overshoot past hard dollar Cost Caps.
    pub reservations: Arc<super::reservation::SpendReservations>,
    /// cfg(test) seam: slow each Run creation down inside the writer, so a
    /// creation queued behind it is not taken within the ack bound.
    #[cfg(test)]
    pub ensure_delay: std::sync::Mutex<Option<std::time::Duration>>,
    /// cfg(test) seam: override request/upstream/response body timeouts in ms.
    #[cfg(test)]
    pub timeout_override: std::sync::Mutex<Option<std::time::Duration>>,
}

/// Default request-body idle timeout (slow-loris protection).
const REQUEST_BODY_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Default total request-body collection timeout.
const REQUEST_BODY_TOTAL_TIMEOUT: Duration = Duration::from_secs(120);
/// Default upstream response-header (TTFB) timeout (generous for reasoning
/// models and long prompt evaluations while still bounding hung sockets).
const UPSTREAM_HEADER_TIMEOUT: Duration = Duration::from_secs(300);
/// Default upstream response-body frame idle timeout.
const RESPONSE_BODY_IDLE_TIMEOUT: Duration = Duration::from_secs(180);

impl ProxyShared {
    pub(crate) fn note_accept_error(&self, err: &std::io::Error) {
        if once_a_minute(&self.counters.accept_note_minute) {
            (self.diagnostics)(format!(
                "metering proxy accept error ({err}); backing off 50ms"
            ));
        }
    }

    fn request_body_idle_timeout(&self) -> Duration {
        #[cfg(test)]
        if let Some(d) = *self
            .timeout_override
            .lock()
            .unwrap_or_else(|p| p.into_inner())
        {
            return d;
        }
        REQUEST_BODY_IDLE_TIMEOUT
    }

    fn request_body_total_timeout(&self) -> Duration {
        #[cfg(test)]
        if let Some(d) = *self
            .timeout_override
            .lock()
            .unwrap_or_else(|p| p.into_inner())
        {
            return d.saturating_mul(2);
        }
        REQUEST_BODY_TOTAL_TIMEOUT
    }

    fn upstream_header_timeout(&self) -> Duration {
        #[cfg(test)]
        if let Some(d) = *self
            .timeout_override
            .lock()
            .unwrap_or_else(|p| p.into_inner())
        {
            return d;
        }
        UPSTREAM_HEADER_TIMEOUT
    }

    fn response_body_idle_timeout(&self) -> Duration {
        #[cfg(test)]
        if let Some(d) = *self
            .timeout_override
            .lock()
            .unwrap_or_else(|p| p.into_inner())
        {
            return d;
        }
        RESPONSE_BODY_IDLE_TIMEOUT
    }
    fn count(&self, refusal: Refusal) {
        let counter = match refusal {
            Refusal::CredentialInUrl => &self.counters.credential_in_url,
            Refusal::CustodyUnavailable => &self.counters.custody_unavailable,
            Refusal::UnknownCredential => &self.counters.unknown_credential,
            Refusal::CredentialRevoked | Refusal::ProxyAccessRevoked => {
                &self.counters.credential_revoked
            }
            Refusal::RunOutOfScope => &self.counters.out_of_scope,
            Refusal::NoRoute => &self.counters.no_route,
            Refusal::AuthenticationRequired => &self.counters.authentication_required,
            Refusal::CredentialOutOfScope => &self.counters.credential_out_of_scope,
        };
        counter.fetch_add(1, Ordering::Relaxed);
        self.note_refusals();
    }

    /// At most one note a minute summarising the pre-identification
    /// refusals (never one per call: refused calls must not flood logs).
    fn note_refusals(&self) {
        if !once_a_minute(&self.last_note_minute) {
            return;
        }
        let c = &self.counters;
        (self.diagnostics)(format!(
            "metering proxy refusals so far: {} credential in URL, {} unknown credential, {} \
             revoked credential, {} Run Key in the API-key slot, {} out of scope, {} no route, \
             {} bad target, {} bad host, {} path outside the held key's list, {} busy, {} \
             unscented served (shadow), {} unscented refused (enforce), {} without a credential \
             beyond loopback, {} proxy-access credential out of scope",
            c.credential_in_url.load(Ordering::Relaxed),
            c.unknown_credential.load(Ordering::Relaxed),
            c.credential_revoked.load(Ordering::Relaxed),
            c.custody_unavailable.load(Ordering::Relaxed),
            c.out_of_scope.load(Ordering::Relaxed),
            c.no_route.load(Ordering::Relaxed),
            c.bad_target.load(Ordering::Relaxed),
            c.bad_host.load(Ordering::Relaxed),
            c.path_not_allowed.load(Ordering::Relaxed),
            c.busy.load(Ordering::Relaxed),
            c.unscented_served.load(Ordering::Relaxed),
            c.unscented_refused.load(Ordering::Relaxed),
            c.authentication_required.load(Ordering::Relaxed),
            c.credential_out_of_scope.load(Ordering::Relaxed),
        ));
    }

    /// A hint that could not open its Run (a breadth or nesting cap, or the
    /// parent ended): the call stays on the parent, attributed, and this
    /// says so at most once a minute.
    fn note_capped_hint(&self) {
        let total = self.counters.capped_hints.fetch_add(1, Ordering::Relaxed) + 1;
        if once_a_minute(&self.counters.hint_note_minute) {
            (self.diagnostics)(format!(
                "metering proxy: a split or child hint could not open its own Run (1,000 Runs \
                 are already open beneath its binding, parent or root, it is 8 levels deep, \
                 or the parent ended), so the call was counted on the parent Run ({total} such \
                 calls so far)"
            ));
        }
    }

    /// An announce that could not claim its identity (story 23-2): the call
    /// stays on the parent or binding Run, attributed, never refused
    /// (NFR-9), and this says so at most once a minute.
    fn note_capped_announce(&self) {
        let total = self
            .counters
            .announce_capped
            .fetch_add(1, Ordering::Relaxed)
            + 1;
        if once_a_minute(&self.counters.hint_note_minute) {
            (self.diagnostics)(format!(
                "metering proxy: an x-hekma-announce could not claim its identity (1,000 Runs \
                 are already open beneath its binding, parent or root, its parent ended, or it \
                 named a label the binding sets), so the call was counted on the parent or \
                 binding Run and no Run Key was issued ({total} such calls so far)"
            ));
        }
    }

    /// A response buffered past the byte budget: recorded and relayed,
    /// because the provider already billed it; said at most once a minute.
    fn note_relay_overshoot(&self) {
        let total = self
            .counters
            .relay_overshoot
            .fetch_add(1, Ordering::Relaxed)
            + 1;
        if once_a_minute(&self.counters.overshoot_note_minute) {
            (self.diagnostics)(format!(
                "metering proxy: a response was buffered past the buffered-byte budget and \
                 relayed anyway, because the provider had already billed the call ({total} \
                 such responses so far)"
            ));
        }
    }
}

fn refusal_error(refusal: Refusal) -> WireError {
    match refusal {
        Refusal::CredentialInUrl => WireError::CredentialInUrl,
        Refusal::CustodyUnavailable => WireError::CustodyUnavailable,
        Refusal::UnknownCredential => WireError::UnknownCredential,
        Refusal::CredentialRevoked => WireError::CredentialRevoked,
        Refusal::ProxyAccessRevoked => WireError::ProxyAccessRevoked,
        Refusal::RunOutOfScope => WireError::RunOutOfScope,
        Refusal::NoRoute => WireError::NoRoute,
        Refusal::AuthenticationRequired => WireError::AuthenticationRequired,
        Refusal::CredentialOutOfScope => WireError::CredentialOutOfScope,
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

/// A `Host` header value without its port (`[::1]:80` → `::1`,
/// `name:8478` → `name`, `name` → `name`).
fn host_name_part(host: &str) -> &str {
    let host = host.trim();
    if let Some(rest) = host.strip_prefix('[') {
        return rest.split_once(']').map_or(rest, |(inside, _)| inside);
    }
    match host.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') && port.chars().all(|c| c.is_ascii_digit()) => {
            name
        }
        _ => host,
    }
}

/// Whether a `Host` header value names a loopback literal (`127.0.0.0/8`,
/// `::1`, `localhost` — the port stripped, brackets kept honest) — the DNS
/// rebinding half of the boundary: only the proxy's own loopback addresses
/// are ever acceptable by default.
fn host_is_loopback_literal(host: &str) -> bool {
    let hostname = host_name_part(host);
    if hostname.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if let Ok(ip) = hostname.parse::<std::net::IpAddr>() {
        return ip.is_loopback();
    }
    false
}

/// The Host/Origin guard (story 22-2): `Host` must be a loopback literal or
/// on the Operator's `--proxy-allowed-hosts` list; `Origin`, when present,
/// must be on `--proxy-allowed-origins` (browser pages send `Origin` on
/// cross-site requests; SDKs send none). The refusal precedes
/// identification and any dial, and no `Access-Control-*` header is ever
/// added — a page's read of a response body fails in the browser regardless.
/// The Host/Origin guard for a non-loopback peer on a listener bound
/// beyond loopback (story 22-5): each list applies when configured; an
/// empty list restricts nothing.
fn remote_host_origin_ok(
    headers: &HeaderMap,
    allowed_hosts: &[String],
    allowed_origins: &[String],
) -> bool {
    let listed = |value: &str, list: &[String]| {
        list.iter()
            .any(|allowed| allowed.trim().eq_ignore_ascii_case(value.trim()))
    };
    let host_ok = allowed_hosts.is_empty()
        || header(headers, hyper::header::HOST.as_str()).is_some_and(|host| {
            listed(host, allowed_hosts) || listed(host_name_part(host), allowed_hosts)
        });
    let origin_ok = allowed_origins.is_empty()
        || header(headers, "origin").is_none_or(|origin| listed(origin, allowed_origins));
    host_ok && origin_ok
}

fn host_origin_ok(
    headers: &HeaderMap,
    allowed_hosts: &[String],
    allowed_origins: &[String],
) -> bool {
    let listed = |value: &str, list: &[String]| {
        list.iter()
            .any(|allowed| allowed.trim().eq_ignore_ascii_case(value.trim()))
    };
    let host_ok = match header(headers, hyper::header::HOST.as_str()) {
        Some(host) => {
            host_is_loopback_literal(host)
                || listed(host, allowed_hosts)
                || listed(host_name_part(host), allowed_hosts)
        }
        None => false,
    };
    if !host_ok {
        return false;
    }
    match header(headers, "origin") {
        Some(origin) => listed(origin, allowed_origins),
        None => true,
    }
}

/// Find the first index of `needle` inside `haystack` without allocating.
#[cfg(test)]
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    let first = needle[0];
    let last = haystack.len() - needle.len();
    let mut i = 0;
    while i <= last {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
fn replace_bytes(haystack: &[u8], needle: &[u8], mask: &[u8]) -> Option<Vec<u8>> {
    // Fast path: 99.99% of custodied responses do not echo the key — zero
    // allocation and zero copy when `needle` is absent.
    let first_match = find_bytes(haystack, needle)?;
    let mut out = Vec::with_capacity(haystack.len());
    out.extend_from_slice(&haystack[..first_match]);
    out.extend_from_slice(mask);
    let mut index = first_match + needle.len();
    while index < haystack.len() {
        if let Some(rel) = find_bytes(&haystack[index..], needle) {
            out.extend_from_slice(&haystack[index..index + rel]);
            out.extend_from_slice(mask);
            index += rel + needle.len();
        } else {
            out.extend_from_slice(&haystack[index..]);
            break;
        }
    }
    Some(out)
}

/// Redact every occurrence of any needle (raw, JSON-escaped, percent-encoded)
/// from response headers. A header whose value cannot hold the masked text is
/// dropped rather than relayed with the key.
fn redact_headers(headers: &mut HeaderMap, needles: &[Vec<u8>]) {
    if needles.is_empty() {
        return;
    }
    let mask = wire::REDACTION_MASK.as_bytes();
    let mut drop: Vec<HeaderName> = Vec::new();
    for (name, value) in headers.iter_mut() {
        if let Some(replaced) = redact_all_opt(value.as_bytes(), needles, mask) {
            match HeaderValue::from_bytes(&replaced) {
                Ok(mut masked) => {
                    masked.set_sensitive(value.is_sensitive());
                    *value = masked;
                }
                Err(_) => drop.push(name.clone()),
            }
        }
    }
    for name in drop {
        headers.remove(name);
    }
}

/// Response redaction (story 22-2, extended in Phase 2A): every exact,
/// JSON-escaped, or percent-encoded occurrence of the custodied key in the
/// relayed headers and the buffered body becomes the fixed mask. A header
/// whose value cannot hold the masked text is dropped rather than relayed with
/// the key; a changed body gets its `content-length` rewritten.
fn redact_response(headers: &mut HeaderMap, body: Bytes, needle: &[u8]) -> Bytes {
    let needles = redaction_needles(needle);
    redact_headers(headers, &needles);
    let mask = wire::REDACTION_MASK.as_bytes();
    match redact_all_opt(&body, &needles, mask) {
        Some(masked) => {
            headers.insert(
                hyper::header::CONTENT_LENGTH,
                HeaderValue::from(masked.len()),
            );
            Bytes::from(masked)
        }
        None => body,
    }
}

/// The canonical (scheme, host, port) of a URI: lowercased host, no
/// trailing dot, the effective port.
fn canonical(uri: &Uri) -> Option<(String, String, u16)> {
    let scheme = uri.scheme_str()?.to_ascii_lowercase();
    let host = uri.host()?.trim_end_matches('.').to_ascii_lowercase();
    let port = uri.port_u16().or(match scheme.as_str() {
        "http" => Some(80),
        "https" => Some(443),
        _ => None,
    })?;
    Some((scheme, host, port))
}

/// The outbound URI: `<upstream base> + <rest> + <query>`, refused unless
/// its scheme, host and port equal the upstream's (the `@`-in-path class of
/// tricks cannot move a call to another authority).
pub(crate) fn outbound_uri(upstream: &str, rest: &str, query: Option<&str>) -> Option<Uri> {
    let base = upstream.trim().trim_end_matches('/');
    let built = match query {
        Some(query) => format!("{base}{rest}?{query}"),
        None => format!("{base}{rest}"),
    };
    let uri: Uri = built.parse().ok()?;
    let expected: Uri = base.parse().ok()?;
    (canonical(&uri)? == canonical(&expected)?).then_some(uri)
}

/// Whether the request target is one the proxy forwards: origin-form, or
/// absolute-form naming this proxy itself. `CONNECT` and `*` never are.
fn target_ok(method: &Method, uri: &Uri, authority: &str) -> bool {
    if *method == Method::CONNECT {
        return false;
    }
    if uri.path_and_query().is_some_and(|pq| pq.as_str() == "*") {
        return false;
    }
    match uri.authority() {
        None => true,
        Some(given) => given.as_str().eq_ignore_ascii_case(authority),
    }
}

/// The record pieces a call carries from admission to close.
struct Pending {
    pump: Arc<RecordPump>,
    permit: Option<OwnedSemaphorePermit>,
    call_id: String,
    run_id: RunId,
    token_id: Option<String>,
    depth: &'static str,
    binding: Option<String>,
    started_at: String,
    started: Instant,
    upstream_started: Option<Instant>,
    stopping: Arc<AtomicBool>,
    /// Story 22-3: served unscented under `shadow` (the close raises the
    /// Run's `unscented` Anomaly).
    unscented: bool,
    /// Story 23-4: how the call's hold ended, once it was parked (a
    /// dropped connection while parked records `disconnect`).
    hold_end: Option<&'static str>,
    /// Phase 4A (`budget.strict_reservation`, AI-55 C3): held through upstream
    /// streaming AND store-writer commit so `record_observed_cost` runs before
    /// the in-flight reservation drops.
    reservation: Option<super::reservation::ReservationGuard>,
}

impl Pending {
    fn record(
        &self,
        disposition: CallDisposition,
        outcome: CallOutcome,
        status: Option<u16>,
        status_class: StatusClass,
        model: Option<String>,
        usage: Option<ProxiedUsage>,
    ) -> CallRecord {
        CallRecord {
            call_id: self.call_id.clone(),
            run_id: self.run_id.clone(),
            token_id: self.token_id.clone(),
            control_depth: self.depth.to_string(),
            binding: self.binding.clone(),
            disposition,
            hold_end: self.hold_end.map(str::to_string),
            outcome,
            status,
            status_class,
            model,
            input_tokens: usage.map(|u| u.input),
            output_tokens: usage.map(|u| u.output),
            cached_tokens: usage.map(|u| u.cached),
            started_at: self.started_at.clone(),
            ended_at: crate::time::now_rfc3339_micros(),
            latency_us: self.started.elapsed().as_micros() as u64,
            upstream_us: self
                .upstream_started
                .map(|at| at.elapsed().as_micros() as u64),
        }
    }
}

/// Closes a call's record exactly once: explicitly, or on drop (the client
/// went away, or the host aborted the call while stopping).
struct CloseGuard(Option<Pending>);

impl CloseGuard {
    fn get(&mut self) -> &mut Pending {
        self.0.as_mut().expect("a call closes once")
    }

    fn close(
        &mut self,
        disposition: CallDisposition,
        outcome: CallOutcome,
        status: Option<u16>,
        status_class: StatusClass,
        model: Option<String>,
        usage: Option<ProxiedUsage>,
    ) {
        if let Some(mut pending) = self.0.take() {
            let record = pending.record(disposition, outcome, status, status_class, model, usage);
            let permit = pending.permit.take();
            let reservation = pending.reservation.take();
            pending
                .pump
                .close_call(record, usage, pending.unscented, permit, reservation);
        }
    }
}

impl Drop for CloseGuard {
    fn drop(&mut self) {
        if let Some(pending) = &self.0 {
            let outcome = if pending.stopping.load(Ordering::Acquire) {
                CallOutcome::Shutdown
            } else {
                CallOutcome::ClientDisconnect
            };
            // Story 23-4: a call dropped while parked was a held call.
            let disposition = if pending.hold_end == Some("disconnect") {
                CallDisposition::Hold
            } else {
                CallDisposition::Pass
            };
            self.close(
                disposition,
                outcome,
                None,
                StatusClass::TransportError,
                None,
                None,
            );
        }
    }
}

/// The reject-class refusal for a disposition, if any (story 23-4): a
/// breach latched under `block` or `stop` answers 19-2's 402 byte for byte;
/// an Operator's reject answers `402 hekma_run_reject`.
fn reject_of(over: &Disposition) -> Option<(CallDisposition, u16, Response<Full<Bytes>>)> {
    let refusing = over.refusing_breaches();
    if refusing != 0 {
        let reasons = Disposition::reasons(refusing);
        if let Some(refusal) = crate::domain::fence_refusal(&reasons) {
            return Some((
                CallDisposition::Block,
                refusal.status,
                wire::block_response(&refusal),
            ));
        }
    }
    over.verb_reject.then(|| {
        (
            CallDisposition::Reject,
            402,
            WireError::RunReject.response(),
        )
    })
}

/// Ensure a wire Run through the writer, sharing one pending creation per
/// identity. `Err(())` → the writer did not take it within the ack bound.
async fn ensure(shared: &ProxyShared, identity: WireIdentity) -> Result<Ensured, ()> {
    let key = identity.key();
    let gate = PendingGate::join(&shared.pending, key.clone());
    let _held = gate.gate.lock().await;
    // A concurrent first call may have created it while this one waited.
    if let Some(run) = shared.snapshot.current().identities.get(&key) {
        return Ok(Ensured::Run(run.clone()));
    }
    let Some(handle) = shared
        .pump
        .writer
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
    else {
        return Err(());
    };
    let publisher = Arc::clone(&shared.snapshot);
    #[cfg(test)]
    let delay = *shared
        .ensure_delay
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let result = handle
        .call_async(move |ctx| {
            #[cfg(test)]
            if let Some(delay) = delay {
                std::thread::sleep(delay);
            }
            let at = crate::time::now_rfc3339();
            let (ensured, changes) = ensure_wire_run(ctx.store(), &identity, RunId::mint(), &at)?;
            let committed = crate::domain::runs::ops::commit(ctx, &publisher, changes)?;
            Ok((ensured, committed))
        })
        .await;
    match result {
        // The created events are durable in the outbox; they reach the bus
        // through the Supervisor's inbox like the proxied evaluations.
        Ok((ensured, committed)) => {
            shared.pump.inbox.push_run_events(committed);
            Ok(ensured)
        }
        Err(_) => Err(()),
    }
}

/// Claim an announce through the writer (story 23-2), sharing the
/// identity's pending-creation gate with hints and concurrent announces.
/// The pair is minted here, before the job; the job issues it only when
/// the claim creates the Run, and the cleartext comes back for the
/// response headers. `Err(())` → the writer did not take it within the ack
/// bound.
async fn claim_announce(
    shared: &ProxyShared,
    claim: AnnounceClaim,
) -> Result<(Option<RunId>, Option<IssuedCredentials>), ()> {
    use crate::domain::credential::{mint, TokenClass};
    let key = claim.key();
    let gate = PendingGate::join(&shared.pending, key);
    let _held = gate.gate.lock().await;
    let Some(handle) = shared
        .pump
        .writer
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
    else {
        return Err(());
    };
    // No random source: claim without a pair (a renewal needs none; a
    // creation then issues none and the caller can refresh nothing — it
    // is told nothing, and the Run is still attributed).
    let minted = match (mint(TokenClass::RunKey), mint(TokenClass::Refresh)) {
        (Ok(key), Ok(refresh)) => Some((key, refresh)),
        _ => None,
    };
    let pair = minted
        .as_ref()
        .map(|(key, refresh)| (key.stub(), refresh.stub()));
    let publisher = Arc::clone(&shared.snapshot);
    let leases = shared.pump.leases;
    let result = handle
        .call_async(move |ctx| {
            let now = crate::time::now_unix_secs();
            match crate::domain::runs::announce::announce(
                ctx.store(),
                &claim,
                RunId::mint(),
                pair,
                &leases,
                now,
            ) {
                Ok((claimed, changes)) => {
                    let committed = crate::domain::runs::ops::commit(ctx, &publisher, changes)?;
                    Ok((Some(claimed), committed))
                }
                Err(crate::domain::RunError::Store(err)) => Err(err),
                // A refusal (a bound Caller label): nothing was written.
                Err(_) => Ok((None, Vec::new())),
            }
        })
        .await;
    let Ok((claimed, committed)) = result else {
        return Err(());
    };
    shared.pump.inbox.push_run_events(committed);
    Ok(match claimed {
        Some(Claimed::Created { run, minted: true }) => {
            shared
                .counters
                .announce_created
                .fetch_add(1, Ordering::Relaxed);
            let issued =
                minted.map(|(key, refresh)| IssuedCredentials::new(run.clone(), key, refresh));
            (Some(run), issued)
        }
        Some(Claimed::Created { run, .. }) => (Some(run), None),
        Some(Claimed::Renewed { run }) => {
            shared
                .counters
                .announce_renewed
                .fetch_add(1, Ordering::Relaxed);
            (Some(run), None)
        }
        Some(Claimed::Capped | Claimed::ParentGone) | None => (None, None),
    })
}

/// One call's share of an identity's pending-creation gate. Dropping it, on
/// every return of [`ensure`], removes the map's entry once no other call
/// still holds the gate.
struct PendingGate<'a> {
    pending: &'a PendingCreations,
    key: (String, String),
    gate: Arc<tokio::sync::Mutex<()>>,
}

impl<'a> PendingGate<'a> {
    fn join(pending: &'a PendingCreations, key: (String, String)) -> Self {
        let gate = {
            let mut map = pending.lock().unwrap_or_else(|p| p.into_inner());
            Arc::clone(map.entry(key.clone()).or_default())
        };
        Self { pending, key, gate }
    }
}

impl Drop for PendingGate<'_> {
    fn drop(&mut self) {
        let mut map = self.pending.lock().unwrap_or_else(|p| p.into_inner());
        // The map's handle and this one: no other call is waiting.
        if Arc::strong_count(&self.gate) <= 2 {
            map.remove(&self.key);
        }
    }
}

/// Resolve an attribution to an open Run id (creating it when needed), and
/// the credentials a first announce minted (story 23-2).
async fn resolve(
    shared: &ProxyShared,
    attribution: Attribution,
) -> Result<(Option<RunId>, Option<IssuedCredentials>), ()> {
    match attribution {
        Attribution::Announce {
            claim,
            fallback,
            fallback_identity,
        } => match claim_announce(shared, claim).await? {
            (Some(run), issued) => Ok((Some(run), issued)),
            (None, _) => {
                shared.note_capped_announce();
                if let Some(run) = fallback {
                    return Ok((Some(run), None));
                }
                match fallback_identity {
                    Some(identity) => match ensure(shared, identity).await? {
                        Ensured::Run(run) => Ok((Some(run), None)),
                        _ => Ok((None, None)),
                    },
                    None => Ok((None, None)),
                }
            }
        },
        other => resolve_wire(shared, other).await.map(|run| (run, None)),
    }
}

/// Resolve a Run or hint attribution to an open Run id.
async fn resolve_wire(shared: &ProxyShared, attribution: Attribution) -> Result<Option<RunId>, ()> {
    match attribution {
        // Announces resolve in [`resolve`].
        Attribution::Announce { .. } => Ok(None),
        Attribution::Run(run) => Ok(Some(run)),
        Attribution::Ensure {
            identity,
            fallback,
            fallback_identity,
        } => match ensure(shared, identity).await? {
            Ensured::Run(run) => Ok(Some(run)),
            Ensured::Capped | Ensured::ParentGone => {
                shared.note_capped_hint();
                if let Some(run) = fallback {
                    return Ok(Some(run));
                }
                match fallback_identity {
                    Some(identity) => match ensure(shared, identity).await? {
                        Ensured::Run(run) => Ok(Some(run)),
                        _ => Ok(None),
                    },
                    None => Ok(None),
                }
            }
        },
    }
}

/// Serve one request (never panics, never fabricates success).
pub(crate) async fn serve(
    shared: Arc<ProxyShared>,
    req: Request<Incoming>,
    peer_loopback: bool,
) -> Response<ProxyBody> {
    // Story 22-2: the Host/Origin guard runs FIRST — before the target
    // check, before identification, before any dial — so a rebinding-shaped
    // request never reaches the key. `OPTIONS` preflights meet the same
    // guard (never a permissive answer, never a CORS header). Story 22-5:
    // from a non-loopback peer on a listener bound beyond loopback, the
    // lists apply when configured and an empty list restricts nothing (TLS
    // and the per-call credential carry that boundary).
    let remote = shared.beyond_loopback && !peer_loopback;
    if !(if remote {
        remote_host_origin_ok(
            req.headers(),
            &shared.allowed_hosts,
            &shared.allowed_origins,
        )
    } else {
        host_origin_ok(
            req.headers(),
            &shared.allowed_hosts,
            &shared.allowed_origins,
        )
    }) {
        shared.counters.bad_host.fetch_add(1, Ordering::Relaxed);
        drain_request_body(req.into_body()).await;
        shared.note_refusals();
        return full_response(WireError::BadHost.response());
    }
    if !target_ok(req.method(), req.uri(), &shared.authority) {
        shared.counters.bad_target.fetch_add(1, Ordering::Relaxed);
        drain_request_body(req.into_body()).await;
        return full_response(WireError::BadTarget.response());
    }
    let Ok(slot) = Arc::clone(&shared.inflight).try_acquire_owned() else {
        shared.counters.busy.fetch_add(1, Ordering::Relaxed);
        return full_response(WireError::ProxyBusy.response());
    };
    serve_admitted(&shared, req, peer_loopback, slot).await
}

async fn serve_admitted(
    shared: &Arc<ProxyShared>,
    req: Request<Incoming>,
    peer_loopback: bool,
    slot: OwnedSemaphorePermit,
) -> Response<ProxyBody> {
    let started = Instant::now();
    let snapshot = shared.snapshot.current();
    let path = req.uri().path().to_string();
    let query = req.uri().query().map(str::to_string);
    let identified = {
        let headers = req.headers();
        identify(
            &snapshot,
            &CallFacts {
                path: &path,
                query: query.as_deref(),
                run_key: header(headers, wire::RUN_KEY_HEADER),
                authorization: header(headers, hyper::header::AUTHORIZATION.as_str()),
                // Story 22-2: every provider's API-key header is a slot
                // (Anthropic's, Google's, Azure's), so a Run Key placed in
                // any of them is read — never forwarded as if it were a key.
                api_key: header(headers, "x-api-key")
                    .or_else(|| header(headers, "x-goog-api-key"))
                    .or_else(|| header(headers, "api-key")),
                hint: header(headers, wire::RUN_HINT_HEADER),
                hint_labels: header(headers, wire::LABELS_HEADER),
                announce: header(headers, wire::ANNOUNCE_HEADER),
                beyond_loopback: shared.beyond_loopback,
                peer_loopback,
            },
        )
    };
    let (target, attribution, hint_ignored) = match identified {
        // Story 22-5: an unauthenticated call from the network is answered
        // without reading its body, and its connection closes — a large
        // body is never buffered for a caller with no credential.
        Identified::Refused(Refusal::AuthenticationRequired) => {
            shared.count(Refusal::AuthenticationRequired);
            let mut response = WireError::AuthenticationRequired.response();
            response
                .headers_mut()
                .insert(hyper::header::CONNECTION, HeaderValue::from_static("close"));
            return full_response(response);
        }
        Identified::Refused(refusal) => {
            shared.count(refusal);
            drain_request_body(req.into_body()).await;
            return full_response(refusal_error(refusal).response());
        }
        Identified::Call {
            target,
            attribution,
            hint_ignored,
        } => (target, attribution, hint_ignored),
    };
    if hint_ignored {
        shared
            .counters
            .ignored_hints
            .fetch_add(1, Ordering::Relaxed);
    }
    let announcing = matches!(attribution, Attribution::Announce { .. });
    let (run_id, issued) = match resolve(shared, attribution).await {
        Ok((Some(run), issued)) => (run, issued),
        Ok((None, _)) => {
            shared.count(Refusal::NoRoute);
            drain_request_body(req.into_body()).await;
            return full_response(WireError::NoRoute.response());
        }
        Err(()) => {
            drain_request_body(req.into_body()).await;
            return full_response(WireError::RunUnavailable.response());
        }
    };
    let mut response = serve_resolved(
        shared, req, started, &path, query, target, run_id, announcing, slot,
    )
    .await;
    // Story 23-2: a first announce's credentials ride the call's response —
    // whatever status it answers (a fenced call's 402 too) — once, after
    // the claim's publish, as sensitive headers.
    if let Some(issued) = issued {
        wire::set_announce_headers(&mut response, &issued);
    }
    response
}

/// The rest of a call once its Run is known: the fence, the Scent-Check
/// Mode, the dial and the relay.
#[allow(clippy::too_many_arguments)]
async fn serve_resolved(
    shared: &Arc<ProxyShared>,
    req: Request<Incoming>,
    started: Instant,
    path: &str,
    query: Option<String>,
    mut target: Target,
    run_id: RunId,
    announcing: bool,
    slot: OwnedSemaphorePermit,
) -> Response<ProxyBody> {
    // Re-read after a creation (its publish preceded the ack).
    let snapshot = shared.snapshot.current();
    // A pending Run route (the launch job has not committed yet) has no
    // entry: the Run is supervised and carries no label yet.
    let entry = snapshot.run(&run_id).cloned();
    if entry.is_none() && !snapshot.pending_routes.contains_key(&run_id) {
        drain_request_body(req.into_body()).await;
        return full_response(WireError::NoRoute.response());
    }
    let depth = entry
        .as_ref()
        .map(|entry| entry.record.control_depth.as_str())
        .unwrap_or("supervised");

    // The permit: none within 1 s → refused before any dial.
    let Some(permit) = shared.pump.permit().await else {
        drain_request_body(req.into_body()).await;
        return full_response(WireError::LedgerUnavailable.response());
    };
    let binding = match &target.via {
        Via::Binding(name) => Some(name.clone()),
        Via::RunRoute | Via::LegacyRoot => None,
    };
    let mut guard = CloseGuard(Some(Pending {
        pump: Arc::clone(&shared.pump),
        permit: Some(permit),
        call_id: new_call_id(),
        run_id: run_id.clone(),
        // Story 22-5: a proxy-access credential's token id is recorded in
        // the same field (it never makes the call scented).
        token_id: target
            .token_id
            .clone()
            .or_else(|| target.proxy_access.clone()),
        depth,
        binding: binding.clone(),
        started_at: crate::time::now_rfc3339_micros(),
        started,
        upstream_started: None,
        stopping: Arc::clone(&shared.stopping),
        unscented: false,
        hold_end: None,
        reservation: None,
    }));

    // The disposition over the whole ancestor chain (story 23-4: AD-25's
    // precedence — a reject-class reason refuses first; safe methods pass
    // a reject as they pass the fence).
    let over: Disposition = snapshot.disposition_over(&run_id);
    let exempt = wire::is_block_exempt(req.method());
    if !exempt {
        if let Some((disposition, status, response)) = reject_of(&over) {
            let awaits_continue = req
                .headers()
                .get(hyper::header::EXPECT)
                .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"100-continue"));
            if !awaits_continue {
                drain_request_body(req.into_body()).await;
            }
            guard.close(
                disposition,
                CallOutcome::Refused,
                Some(status),
                StatusClass::Refused,
                None,
                None,
            );
            return full_response(response);
        }
    }

    // Story 22-3 — the Scent-Check Mode, after the fence (a fenced Run's
    // 402 wins) and before the call-start record and any dial. A call is
    // SCENTED when a valid Run Key identified it; everything else (a
    // binding's Run, a split, the unattributed Run, a Run route reached
    // with no key) is unscented. The effective mode is the strictest over
    // the attribution Run's ancestor chain. No safe-method exemption:
    // identity does not depend on the method.
    if target.token_id.is_none() {
        match snapshot.scent_over(&run_id) {
            crate::domain::runs::policy::ScentCheckMode::Off => {}
            crate::domain::runs::policy::ScentCheckMode::Shadow => {
                guard.get().unscented = true;
                shared
                    .counters
                    .unscented_served
                    .fetch_add(1, Ordering::Relaxed);
            }
            // Story 23-2: an announcing call is SERVED under `enforce` —
            // announcing is how a caller obtains the identity the mode
            // demands (attribution, not authentication); its later calls
            // present the minted key and are scented.
            crate::domain::runs::policy::ScentCheckMode::Enforce if announcing => {
                shared
                    .counters
                    .unscented_served
                    .fetch_add(1, Ordering::Relaxed);
            }
            crate::domain::runs::policy::ScentCheckMode::Enforce => {
                let awaits_continue = req
                    .headers()
                    .get(hyper::header::EXPECT)
                    .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"100-continue"));
                if !awaits_continue {
                    drain_request_body(req.into_body()).await;
                }
                guard.close(
                    CallDisposition::Enforce,
                    CallOutcome::Refused,
                    Some(401),
                    StatusClass::Refused,
                    None,
                    None,
                );
                shared
                    .counters
                    .unscented_refused
                    .fetch_add(1, Ordering::Relaxed);
                shared.note_refusals();
                return full_response(WireError::UnscentedCall.response());
            }
        }
    }

    // The call-start record.
    {
        let pending = guard.get();
        pending.pump.start(CallStart {
            call_id: pending.call_id.clone(),
            run_id: pending.run_id.clone(),
            token_id: pending.token_id.clone(),
            control_depth: pending.depth,
            binding: pending.binding.clone(),
            started_at: pending.started_at.clone(),
            owner: shared.owner,
        });
    }

    // Story 23-4 — the hold. A held call takes a ticket in its Run's queue
    // (the per-Run cap answers the retryable hold-full refusal past it)
    // and waits, re-reading the snapshot, until its Run is no longer held
    // and its ticket is at the front (arrival order). It is then
    // re-validated against the CURRENT snapshot (R1.7): a revoked key, an
    // ended Run, an `enforce` mode it fails or a reject reason refuses it,
    // never a forward. The body is read only after the hold, so a held
    // call costs a connection, not buffered bytes.
    let mut disposition_now = CallDisposition::Pass;
    if !exempt && matches!(over.effective(), Effective::Hold) {
        let started_at = guard.get().started_at.clone();
        let Some(ticket) = shared.holds.enter(&run_id, &started_at) else {
            drain_request_body(req.into_body()).await;
            guard.close(
                CallDisposition::Hold,
                CallOutcome::Refused,
                Some(503),
                StatusClass::Refused,
                None,
                None,
            );
            shared.counters.hold_full.fetch_add(1, Ordering::Relaxed);
            shared.note_refusals();
            return full_response(WireError::HoldFull.response());
        };
        guard.get().hold_end = Some("disconnect");
        // Story 24-3: durable, so a crash closes it as a held call.
        shared.pump.mark_held(guard.get().call_id.clone());
        loop {
            // Register BOTH snapshot and queue-handoff notifications BEFORE
            // checking current state so no publish or front-ticket handoff
            // between check and await can be missed.
            let snap_notified = shared.snapshot.notified();
            let hold_notified = shared.holds.changed_notified();
            tokio::pin!(snap_notified);
            tokio::pin!(hold_notified);
            snap_notified.as_mut().enable();
            hold_notified.as_mut().enable();
            if shared.stopping.load(Ordering::Acquire) {
                drop(ticket);
                guard.get().hold_end = Some("shutdown");
                drain_request_body(req.into_body()).await;
                guard.close(
                    CallDisposition::Hold,
                    CallOutcome::Shutdown,
                    Some(503),
                    StatusClass::Refused,
                    None,
                    None,
                );
                return full_response(WireError::HoldInterrupted.response());
            }
            let now = shared.snapshot.current().disposition_over(&run_id);
            if !matches!(now.effective(), Effective::Hold) && ticket.is_front() {
                break;
            }
            super::hold::HoldQueues::wait_with_snapshot(
                hold_notified.as_mut(),
                snap_notified.as_mut(),
            )
            .await;
        }
        drop(ticket);
        let snap = shared.snapshot.current();
        let revoked = target
            .token_id
            .as_ref()
            .is_some_and(|token_id| !snap.keys.values().any(|entry| entry.token_id == *token_id));
        let unscented = target.token_id.is_none()
            && !announcing
            && snap.scent_over(&run_id) == crate::domain::runs::policy::ScentCheckMode::Enforce;
        let refusal = if revoked || snap.run(&run_id).is_none() {
            Some((
                CallDisposition::Hold,
                401,
                WireError::CredentialRevoked.response(),
            ))
        } else if unscented {
            Some((
                CallDisposition::Enforce,
                401,
                WireError::UnscentedCall.response(),
            ))
        } else {
            reject_of(&snap.disposition_over(&run_id))
        };
        if let Some((disposition, status, response)) = refusal {
            guard.get().hold_end = Some("rejected");
            drain_request_body(req.into_body()).await;
            guard.close(
                disposition,
                CallOutcome::Refused,
                Some(status),
                StatusClass::Refused,
                None,
                None,
            );
            return full_response(response);
        }
        guard.get().hold_end = Some("released");
        // No longer parked: from here a crash ends an in-flight call.
        shared.pump.clear_held(guard.get().call_id.clone());
    }
    // Story 23-4 — the reroute: the call goes to the route's upstream, with
    // the call's own rest and query; a route's own custodied key replaces
    // the Run's (validated at set time: a key never leaves its origin).
    if let Effective::Reroute(route) = shared
        .snapshot
        .current()
        .disposition_over(&run_id)
        .effective()
    {
        target.upstream = Arc::clone(&route.upstream);
        if let (Some(key), Some(custody)) = (&route.custodied_key, target.custody.as_mut()) {
            custody.key_ref = Arc::from(key.as_str());
            custody.origin = Arc::clone(&route.upstream);
        }
        disposition_now = CallDisposition::Reroute;
        if guard.get().hold_end.is_some() {
            guard.get().hold_end = Some("rerouted");
        }
    }

    let Some(uri) = outbound_uri(&target.upstream, &target.rest, query.as_deref()) else {
        drain_request_body(req.into_body()).await;
        guard.close(
            disposition_now.clone(),
            CallOutcome::Refused,
            None,
            StatusClass::Refused,
            None,
            None,
        );
        shared.counters.bad_target.fetch_add(1, Ordering::Relaxed);
        return full_response(WireError::BadTarget.response());
    };

    // Story 22-2 — the custody swap's gates, before the body is buffered
    // and before any dial: the outbound scheme is `https` with certificate
    // verification on (the client is built with the webpki store and no
    // bypass exists), the outbound ORIGIN equals the origin frozen on the
    // Run (canonical equality: scheme, lowercased host, effective port),
    // and the outbound PATH is on the key's allow-list. A failure refuses
    // with nothing forwarded and the upstream seeing nothing.
    let mut custody = None;
    if let Some(info) = target.custody.clone() {
        let name = crate::domain::config::secret_name(&info.key_ref)
            .unwrap_or_default()
            .to_string();
        let entry = match shared.custody.get(&name) {
            Some(entry) => Some(entry),
            // A miss (a binding's key, a custodied Run adopted after a
            // restart): resolve once, off the async threads.
            None => {
                let cache = Arc::clone(&shared.custody);
                let lookup = name.clone();
                tokio::task::spawn_blocking(move || cache.resolve_now(&lookup))
                    .await
                    .ok()
                    .flatten()
            }
        };
        let Some(entry) = entry else {
            drain_request_body(req.into_body()).await;
            guard.close(
                disposition_now.clone(),
                CallOutcome::Refused,
                None,
                StatusClass::Refused,
                None,
                None,
            );
            shared.count(Refusal::CustodyUnavailable);
            return full_response(WireError::CustodyUnavailable.response());
        };
        let allow_insecure_http = entry
            .declared
            .as_ref()
            .is_some_and(|pin| pin.allow_insecure_http);
        let uri_str = uri.to_string();
        let origin_pinned =
            crate::domain::custody::origin_scheme_allowed(&uri_str, allow_insecure_http)
                && crate::domain::custody::origins_equal(&uri_str, &info.origin);
        if !origin_pinned {
            drain_request_body(req.into_body()).await;
            guard.close(
                disposition_now.clone(),
                CallOutcome::Refused,
                None,
                StatusClass::Refused,
                None,
                None,
            );
            shared.counters.bad_target.fetch_add(1, Ordering::Relaxed);
            return full_response(WireError::BadTarget.response());
        }
        let paths = crate::domain::custody::allowed_paths(entry.declared.as_ref(), &info.origin);
        if !crate::domain::custody::path_allowed(&paths, uri.path()) {
            drain_request_body(req.into_body()).await;
            guard.close(
                disposition_now.clone(),
                CallOutcome::Refused,
                None,
                StatusClass::Refused,
                None,
                None,
            );
            shared
                .counters
                .path_not_allowed
                .fetch_add(1, Ordering::Relaxed);
            shared.note_refusals();
            return full_response(WireError::PathNotAllowed.response());
        }
        custody = Some((info, entry));
    }

    // The request body (capped), and the byte budget.
    let declared = req
        .headers()
        .get(hyper::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|len| len > MAX_RELAY_BODY_BYTES as u64) {
        guard.close(
            disposition_now.clone(),
            CallOutcome::Refused,
            Some(413),
            StatusClass::Refused,
            None,
            None,
        );
        return full_response(WireError::BodyTooLarge.response());
    }
    let (mut parts, body) = req.into_parts();
    // The budget is taken as the bytes arrive, so a body the budget cannot
    // hold is refused before it is buffered, and before any dial.
    let (collected, request_budget) = match collect_budgeted(body, shared, false).await {
        Ok(Budgeted { bytes, permit, .. }) => (bytes, permit),
        Err(CollectError::Busy) => {
            guard.close(
                disposition_now.clone(),
                CallOutcome::Refused,
                Some(503),
                StatusClass::Refused,
                None,
                None,
            );
            shared.counters.busy.fetch_add(1, Ordering::Relaxed);
            return full_response(WireError::ProxyBusy.response());
        }
        Err(CollectError::TooLarge) => {
            guard.close(
                disposition_now.clone(),
                CallOutcome::Refused,
                None,
                StatusClass::Refused,
                None,
                None,
            );
            return full_response(WireError::BodyTooLarge.response());
        }
        Err(CollectError::Timeout) => {
            guard.close(
                disposition_now.clone(),
                CallOutcome::ClientDisconnect,
                Some(408),
                StatusClass::TransportError,
                None,
                None,
            );
            let mut response = Response::new(Full::new(Bytes::from_static(
                br#"{"type":"error","error":{"type":"hekma_request_timeout","code":"request_timeout","message":"Request body timed out before completing.","param":null,"proxy_wire":"v1"}}"#,
            )));
            *response.status_mut() = hyper::StatusCode::REQUEST_TIMEOUT;
            response.headers_mut().insert(
                hyper::header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            response.headers_mut().insert(
                HeaderName::from_static("x-should-retry"),
                HeaderValue::from_static("true"),
            );
            return full_response(response);
        }
        Err(CollectError::Body) => {
            guard.close(
                disposition_now.clone(),
                CallOutcome::ClientDisconnect,
                None,
                StatusClass::TransportError,
                None,
                None,
            );
            return full_response(WireError::UpstreamError.response());
        }
    };
    let mut req_bytes = collected;
    let request_model = crate::metering::relay::inspect_and_prepare_request(
        &parts.method,
        &target.rest_or_path(path),
        &parts.headers,
        &mut req_bytes,
    );

    // The outbound headers: hop-by-hop, Host and every `x-hekma-*` header
    // stripped; credential values marked sensitive; identity headers added.
    strip_hop_by_hop(&mut parts.headers);
    wire::strip_hekma_headers(&mut parts.headers);
    parts.headers.remove(hyper::header::HOST);
    for name in [
        hyper::header::AUTHORIZATION,
        hyper::header::PROXY_AUTHORIZATION,
        HeaderName::from_static("x-api-key"),
        HeaderName::from_static("x-goog-api-key"),
        HeaderName::from_static("api-key"),
    ] {
        // Story 22-5: an `hk_` token (a proxy-access credential, which
        // authenticated the call and is never a provider key) never reaches
        // the upstream, with or without a custodied key.
        if parts.headers.get(&name).is_some_and(|value| {
            value.to_str().is_ok_and(|raw| {
                let raw = raw.trim();
                let raw = bearer(raw).unwrap_or(raw);
                raw.len() >= 3 && raw.as_bytes()[..3].eq_ignore_ascii_case(b"hk_")
            })
        }) {
            parts.headers.remove(&name);
            continue;
        }
        if let Some(value) = parts.headers.get_mut(&name) {
            value.set_sensitive(true);
        }
    }
    // Story 22-2 — the swap: under custody the presented credential
    // headers LEAVE (the Run Key itself, or a client's own key — a
    // custodied Run spends only its custodied key, which is what makes
    // attribution total) and the custodied key is inserted ONCE, in the
    // provider's scheme for the frozen origin, its `HeaderValue` marked
    // sensitive so no `Debug` path ever prints it.
    if let Some((info, entry)) = &custody {
        for name in [
            hyper::header::AUTHORIZATION,
            hyper::header::PROXY_AUTHORIZATION,
            HeaderName::from_static("x-api-key"),
            HeaderName::from_static("x-goog-api-key"),
            HeaderName::from_static("api-key"),
        ] {
            parts.headers.remove(&name);
        }
        // The response must be readable to be redacted: ask for it
        // uncompressed (a key echoed inside a gzip body would pass the
        // byte scan unseen).
        parts.headers.insert(
            hyper::header::ACCEPT_ENCODING,
            HeaderValue::from_static("identity"),
        );
        let scheme = crate::domain::custody::scheme_for(&info.origin);
        match scheme.header_value(&entry.value) {
            Some((name, value)) => {
                parts.headers.insert(name, value);
            }
            None => {
                guard.close(
                    disposition_now.clone(),
                    CallOutcome::Refused,
                    None,
                    StatusClass::Refused,
                    None,
                    None,
                );
                shared.counters.bad_target.fetch_add(1, Ordering::Relaxed);
                return full_response(WireError::BadTarget.response());
            }
        }
    }
    // Story 21-8: the switch resolves per call from the snapshot current
    // at the forward (a released or rerouted call reads the setting and
    // labels of its forward): zero allocation when identity headers are off,
    // and always consistent after holds or label edits.
    let forward_snap = shared.snapshot.current();
    if forward_snap
        .bindings
        .identity_headers_for(shared.identity_headers_flag, binding.as_deref())
    {
        if let Ok(value) = HeaderValue::from_str(run_id.as_str()) {
            parts
                .headers
                .insert(HeaderName::from_static(wire::RUN_ID_HEADER), value);
        }
        let labels: Vec<(String, String)> = forward_snap
            .run(&run_id)
            .map(|entry| {
                entry
                    .labels
                    .iter()
                    .map(|label| (label.key.clone(), label.value.clone()))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(value) = wire::labels_header_value(&labels) {
            parts
                .headers
                .insert(HeaderName::from_static(wire::LABELS_HEADER), value);
        }
    }
    // Phase 4A (PR 4.2 / AI-55 C3): opt-in pre-flight spend reservation
    // (`budget.strict_reservation`) reads the live RunSnapshot cap, rate, and
    // committed cost baseline, atomically reserves upper-bound spend, and
    // attaches the guard to `Pending` so it stays held across streaming AND
    // store-writer commit until `record_observed_cost` runs in `after_commit`.
    {
        let snap_now = shared.snapshot.current();
        let strict_target = snap_now.chain(&run_id).into_iter().find_map(|entry| {
            if !entry.strict_reservation {
                return None;
            }
            let cap = entry
                .policy
                .as_ref()
                .and_then(|p| p.dollars.per_run.or(p.dollars.cumulative))
                .or(entry.limits.dollar_per_run_micros)?;
            let rate = entry.policy.as_ref().and_then(|p| p.rate)?;
            Some((
                entry.record.run_id.as_str().to_string(),
                cap,
                rate,
                entry.strict_observed_cost,
            ))
        });
        if let Some((strict_run_id, cap, rate, observed_baseline)) = strict_target {
            match shared.reservations.try_reserve_with_budget(
                &strict_run_id,
                cap,
                rate,
                observed_baseline,
                &req_bytes,
            ) {
                Ok(res_guard) => {
                    guard.get().reservation = Some(res_guard);
                }
                Err((_cap_micros, _projected_micros)) => {
                    guard.close(
                        disposition_now.clone(),
                        CallOutcome::Refused,
                        Some(crate::domain::FENCE_REFUSAL_STATUS),
                        StatusClass::Refused,
                        None,
                        None,
                    );
                    let reasons = [crate::domain::LatchKey::new(
                        crate::domain::BreachDimension::Dollars,
                        crate::domain::BreachScope::PerRun,
                    )];
                    let refusal = crate::domain::fence_refusal(&reasons)
                        .expect("non-empty reasons always produce a FenceRefusal");
                    return full_response(wire::block_response(&refusal));
                }
            }
        }
    }
    let mut builder = Request::builder().method(parts.method.clone()).uri(uri);
    if let Some(headers) = builder.headers_mut() {
        *headers = parts.headers;
    }
    let Ok(outbound) = builder.body(Full::new(req_bytes)) else {
        guard.close(
            disposition_now.clone(),
            CallOutcome::UpstreamError,
            None,
            StatusClass::TransportError,
            None,
            None,
        );
        return full_response(WireError::UpstreamError.response());
    };

    guard.get().upstream_started = Some(Instant::now());
    let upstream = match tokio::time::timeout(
        shared.upstream_header_timeout(),
        shared.client.request(outbound),
    )
    .await
    {
        Ok(Ok(response)) => response,
        Ok(Err(_)) | Err(_) => {
            guard.close(
                disposition_now.clone(),
                CallOutcome::UpstreamError,
                None,
                StatusClass::TransportError,
                None,
                None,
            );
            return full_response(WireError::UpstreamError.response());
        }
    };
    drop(request_budget);
    let (mut res_parts, res_body) = upstream.into_parts();
    let status = res_parts.status.as_u16();

    // Custody compression guard: even though we requested `Accept-Encoding:
    // identity`, a misbehaving upstream returning a compressed body could
    // conceal an echoed custodied key from byte-wise redaction. Refuse it
    // cleanly rather than relaying uninspectable compressed bytes.
    if custody.is_some() && has_non_identity_encoding(&res_parts.headers) {
        guard.close(
            disposition_now.clone(),
            CallOutcome::UpstreamError,
            Some(status),
            StatusClass::TransportError,
            None,
            None,
        );
        return full_response(WireError::UpstreamError.response());
    }

    // Phase 2A — True incremental streaming SSE relay: forward chunks as they
    // arrive (<1 ms TTFT, O(1) memory) while tapping multi-provider usage and
    // redacting custodied secrets through a sliding window.
    // Bodyless responses (`HEAD`, `204`, `304`, `1xx`) never have their body
    // polled by hyper's HTTP/1.1 server, so keep them on the buffered path so
    // dropping an unpolled stream cannot misrecord them as `ClientDisconnect`.
    let has_response_body = parts.method != Method::HEAD
        && !matches!(
            res_parts.status,
            hyper::StatusCode::NO_CONTENT | hyper::StatusCode::NOT_MODIFIED
        )
        && !res_parts.status.is_informational();
    if has_response_body && is_sse(&res_parts.headers) {
        strip_hop_by_hop(&mut res_parts.headers);
        let redactor = match &custody {
            Some((_, entry)) => {
                let secret = entry.value.expose_secret().as_bytes();
                let needles = redaction_needles(secret);
                redact_headers(&mut res_parts.headers, &needles);
                SlidingRedactor::for_secret(secret)
            }
            None => SlidingRedactor::none(),
        };
        let latched = shared.snapshot.current().disposition_over(&run_id);
        if let Some(value) =
            wire::breach_header_value(&Disposition::reasons(latched.breach_latched))
        {
            res_parts
                .headers
                .insert(HeaderName::from_static(wire::BREACH_HEADER), value);
        }
        let stopping = Arc::clone(&shared.stopping);
        let idle_timeout = shared.response_body_idle_timeout();
        let stream_body = StreamingRelayBody::new(
            res_body,
            redactor,
            idle_timeout,
            slot,
            Box::new(move |outcome| {
                // `guard` owns any pre-flight spend reservation and forwards it
                // into `RecordPump::close_call` so it releases only after
                // `commit_proxied_call` updates observed spend (AI-55 C3).
                let usage = outcome.usage.map(|(input, output, cached)| ProxiedUsage {
                    input,
                    output,
                    cached,
                    cache_write: outcome.cache_write,
                    reasoning: outcome.reasoning,
                });
                let model = outcome
                    .model
                    .or(request_model)
                    .as_deref()
                    .and_then(record_model);
                let (call_outcome, status_class) = if outcome.completed {
                    (CallOutcome::Completed, StatusClass::of_status(status))
                } else if outcome.upstream_error {
                    (CallOutcome::UpstreamError, StatusClass::TransportError)
                } else if stopping.load(Ordering::Acquire) {
                    (CallOutcome::Shutdown, StatusClass::TransportError)
                } else {
                    (CallOutcome::ClientDisconnect, StatusClass::TransportError)
                };
                guard.close(
                    disposition_now,
                    call_outcome,
                    Some(status),
                    status_class,
                    model,
                    usage,
                );
            }),
        );
        let mut response = Response::new(ProxyBody::Stream(Box::new(stream_body)));
        *response.status_mut() = res_parts.status;
        *response.headers_mut() = res_parts.headers;
        return response;
    }

    // Non-SSE response (JSON / error / binary): buffer under the byte budget
    // so usage is parsed and redaction is applied before relaying.
    // The provider has billed the call by now: a response the budget cannot
    // hold is still buffered (up to the body cap), recorded and relayed, and
    // the overshoot is said, never a refusal that drops the usage.
    let (res_bytes, _response_budget) = match collect_budgeted(res_body, shared, true).await {
        Ok(Budgeted {
            bytes,
            permit,
            overshot,
        }) => {
            if overshot {
                shared.note_relay_overshoot();
            }
            (bytes, permit)
        }
        Err(_) => {
            guard.close(
                disposition_now.clone(),
                CallOutcome::UpstreamError,
                Some(status),
                StatusClass::TransportError,
                None,
                None,
            );
            return full_response(WireError::UpstreamError.response());
        }
    };
    let (parsed_usage, response_model) =
        crate::metering::parse::parse_response_usage_and_model(&res_bytes, false);
    let (cache_write, reasoning) = crate::metering::parse::parse_extended_usage_tiers(&res_bytes);
    let usage = parsed_usage.map(|(input, output, cached)| ProxiedUsage {
        input,
        output,
        cached,
        cache_write,
        reasoning,
    });
    let model = response_model
        .or(request_model)
        .as_deref()
        .and_then(record_model);
    guard.close(
        disposition_now.clone(),
        CallOutcome::Completed,
        Some(status),
        StatusClass::of_status(status),
        model,
        usage,
    );

    // Relay the buffered response, with the breach header when the Run or
    // an ancestor holds a latched breach of any action.
    strip_hop_by_hop(&mut res_parts.headers);
    // Story 22-2 — response redaction: exact, JSON-escaped, and
    // percent-encoded occurrences of the custodied key in the relayed headers
    // and body are replaced with the fixed mask.
    let relay_bytes = match &custody {
        Some((_, entry)) => redact_response(
            &mut res_parts.headers,
            res_bytes,
            entry.value.expose_secret().as_bytes(),
        ),
        None => res_bytes,
    };
    let latched = shared.snapshot.current().disposition_over(&run_id);
    if let Some(value) = wire::breach_header_value(&Disposition::reasons(latched.breach_latched)) {
        res_parts
            .headers
            .insert(HeaderName::from_static(wire::BREACH_HEADER), value);
    }
    let mut response = Response::new(ProxyBody::Full(Full::new(relay_bytes)));
    *response.status_mut() = res_parts.status;
    *response.headers_mut() = res_parts.headers;
    drop(slot);
    response
}

/// A body collected under the buffered-byte budget.
struct Budgeted {
    bytes: Bytes,
    /// The budget the bytes hold (`None` only for an overshot response
    /// whose first frame already found the budget full).
    permit: Option<OwnedSemaphorePermit>,
    /// Some of the bytes are buffered past the budget (responses only).
    overshot: bool,
}

enum CollectError {
    /// The budget cannot hold the next frame (requests only).
    Busy,
    /// Over the relay body cap.
    TooLarge,
    /// The body read exceeded its idle or total deadline.
    Timeout,
    /// The body failed (the peer went away or broke the framing).
    Body,
}

/// Collect `body` up to [`MAX_RELAY_BODY_BYTES`], taking the buffered-byte
/// budget (KiB permits) as each frame arrives, never after the bytes are
/// already held. A request (`overshoot` false) that finds the budget full
/// fails with [`CollectError::Busy`]; a response (`overshoot` true) keeps
/// buffering past it and reports that it did.
async fn collect_budgeted<B>(
    body: B,
    shared: &ProxyShared,
    overshoot: bool,
) -> Result<Budgeted, CollectError>
where
    B: hyper::body::Body<Data = Bytes> + Unpin,
{
    let mut body = body;
    let mut buf = bytes::BytesMut::new();
    let mut permit: Option<OwnedSemaphorePermit> = None;
    let mut held_kib: usize = 0;
    let mut overshot = false;
    let idle_timeout = if overshoot {
        shared.response_body_idle_timeout()
    } else {
        shared.request_body_idle_timeout()
    };
    let total_deadline = if overshoot {
        None
    } else {
        Some(tokio::time::Instant::now() + shared.request_body_total_timeout())
    };
    loop {
        let next_frame = match total_deadline {
            Some(deadline) => {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                if remaining.is_zero() {
                    return Err(CollectError::Timeout);
                }
                tokio::time::timeout(idle_timeout.min(remaining), body.frame()).await
            }
            None => tokio::time::timeout(idle_timeout, body.frame()).await,
        };
        let Some(frame) = (match next_frame {
            Ok(opt) => opt,
            Err(_) => return Err(CollectError::Timeout),
        }) else {
            break;
        };
        let frame = frame.map_err(|_| CollectError::Body)?;
        let Ok(data) = frame.into_data() else {
            continue;
        };
        if buf.len() + data.len() > MAX_RELAY_BODY_BYTES {
            return Err(CollectError::TooLarge);
        }
        buf.extend_from_slice(&data);
        let want_kib = buf.len().div_ceil(1024).max(1);
        if !overshot && want_kib > held_kib {
            match take_budget(shared, want_kib - held_kib) {
                Some(more) => {
                    held_kib = want_kib;
                    match &mut permit {
                        Some(held) => held.merge(more),
                        None => permit = Some(more),
                    }
                }
                None if overshoot => overshot = true,
                None => return Err(CollectError::Busy),
            }
        }
    }
    if permit.is_none() && !overshot {
        // An empty body still holds one KiB, like any other call.
        match take_budget(shared, 1) {
            Some(one) => permit = Some(one),
            None if overshoot => overshot = true,
            None => return Err(CollectError::Busy),
        }
    }
    Ok(Budgeted {
        bytes: buf.freeze(),
        permit,
        overshot,
    })
}

/// Take `kib` KiB permits from the buffered-byte budget.
fn take_budget(shared: &ProxyShared, kib: usize) -> Option<OwnedSemaphorePermit> {
    let kib = u32::try_from(kib).ok()?;
    Arc::clone(&shared.buffered_kib)
        .try_acquire_many_owned(kib)
        .ok()
}

impl super::identify::Target {
    /// The path the `stream_options` injection gates on: the path after the
    /// route prefix (the provider's own path).
    fn rest_or_path(&self, path: &str) -> String {
        if self.rest.is_empty() {
            path.to_string()
        } else {
            self.rest.clone()
        }
    }
}

/// Story 22-2: the pure pieces of the custody swap — response redaction and
/// the Host/Origin guard.
#[cfg(test)]
mod custody_tests {
    use super::*;

    #[test]
    fn beyond_loopback_a_configured_list_applies_and_an_empty_one_restricts_nothing() {
        // Story 22-5: the guard for a remote peer on a wide bind.
        let headers = |host: &str, origin: Option<&str>| {
            let mut headers = HeaderMap::new();
            headers.insert("host", HeaderValue::from_str(host).unwrap());
            if let Some(origin) = origin {
                headers.insert("origin", HeaderValue::from_str(origin).unwrap());
            }
            headers
        };
        let none: Vec<String> = Vec::new();
        let hosts = vec!["proxy.example".to_string()];
        let origins = vec!["https://app.example".to_string()];
        assert!(remote_host_origin_ok(
            &headers("anything:8400", Some("https://x")),
            &none,
            &none
        ));
        assert!(remote_host_origin_ok(
            &headers("proxy.example:8400", None),
            &hosts,
            &none
        ));
        assert!(remote_host_origin_ok(
            &headers("proxy.example", None),
            &hosts,
            &none
        ));
        assert!(!remote_host_origin_ok(
            &headers("other.example", None),
            &hosts,
            &none
        ));
        assert!(remote_host_origin_ok(
            &headers("x", Some("https://app.example")),
            &none,
            &origins
        ));
        assert!(!remote_host_origin_ok(
            &headers("x", Some("https://evil.example")),
            &none,
            &origins
        ));
        assert!(remote_host_origin_ok(&headers("x", None), &none, &origins));
        // The TLS wrapper's identity comparison, and a Debug that prints
        // nothing of the configuration.
        #[allow(deprecated)]
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let certified = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![certified.cert.der().clone()],
                rustls::pki_types::PrivateKeyDer::Pkcs8(
                    certified.signing_key.serialize_der().into(),
                ),
            )
            .unwrap();
        let one = super::super::ProxyTls(Arc::new(config));
        assert_eq!(one, one.clone());
        assert_eq!(format!("{one:?}"), "ProxyTls(..)");
        // An unreadable file is named, never read. Not on Windows: there the
        // owner-only check is a documented no-op (a profile's default access
        // control applies), so it answers Ok for any path. Data-driven, not
        // a cfg, per the boundary gate.
        if hekma_adapter_api::OsId::current() != hekma_adapter_api::OsId::Windows {
            let missing = std::path::Path::new("/nonexistent/hekma/key.pem");
            assert!(crate::check_owner_only_file(missing)
                .unwrap_err()
                .contains("key.pem"));
        }
    }

    const KEY: &str = "sk-live-0123456789abcdef";

    #[test]
    fn redaction_masks_every_occurrence_byte_wise_and_fixes_the_length() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-echo",
            HeaderValue::from_static("key=sk-live-0123456789abcdef!"),
        );
        headers.insert("content-length", HeaderValue::from_static("999"));
        headers.insert("x-other", HeaderValue::from_static("untouched"));
        // A non-UTF-8 body: the bytes around the key survive exactly.
        let mut body = vec![0xff, 0xfe];
        body.extend_from_slice(KEY.as_bytes());
        body.extend_from_slice(b" and again ");
        body.extend_from_slice(KEY.as_bytes());
        body.push(0x80);
        let out = redact_response(&mut headers, Bytes::from(body), KEY.as_bytes());
        let mut expected = vec![0xff, 0xfe];
        expected.extend_from_slice(wire::REDACTION_MASK.as_bytes());
        expected.extend_from_slice(b" and again ");
        expected.extend_from_slice(wire::REDACTION_MASK.as_bytes());
        expected.push(0x80);
        assert_eq!(out.as_ref(), expected.as_slice());
        assert_eq!(
            headers["content-length"],
            HeaderValue::from(expected.len()),
            "a changed body carries its new length"
        );
        assert_eq!(headers["x-echo"], "key=hekma_redacted_key!");
        assert_eq!(headers["x-other"], "untouched");
    }

    #[test]
    fn a_body_without_the_key_is_relayed_untouched() {
        let mut headers = HeaderMap::new();
        headers.insert("content-length", HeaderValue::from_static("5"));
        let out = redact_response(&mut headers, Bytes::from_static(b"hello"), KEY.as_bytes());
        assert_eq!(out.as_ref(), b"hello");
        assert_eq!(headers["content-length"], "5");
        assert_eq!(replace_bytes(b"", KEY.as_bytes(), b"x"), None);
        assert_eq!(replace_bytes(b"abc", b"", b"x"), None);
    }

    #[test]
    fn a_header_that_cannot_hold_the_mask_is_dropped_never_relayed_with_the_key() {
        let mut headers = HeaderMap::new();
        // An obs-text header value: valid on the wire, and the mask still
        // fits; a value whose replacement would be invalid is dropped.
        let raw = [b"\x80".as_slice(), KEY.as_bytes()].concat();
        headers.insert("x-raw", HeaderValue::from_bytes(&raw).unwrap());
        redact_response(&mut headers, Bytes::new(), KEY.as_bytes());
        let kept = headers.get("x-raw").map(|v| v.as_bytes().to_vec());
        assert!(
            kept.as_deref()
                .is_none_or(|v| !v.windows(KEY.len()).any(|w| w == KEY.as_bytes())),
            "the key never survives in a header"
        );
    }

    #[test]
    fn the_host_name_part_strips_ports_and_brackets() {
        assert_eq!(host_name_part("127.0.0.1:8478"), "127.0.0.1");
        assert_eq!(host_name_part("[::1]:80"), "::1");
        assert_eq!(host_name_part("[::1]"), "::1");
        assert_eq!(host_name_part("localhost"), "localhost");
        assert_eq!(host_name_part("proxy.internal:8478"), "proxy.internal");
        // A bare IPv6 literal (no brackets) is not split on its colons.
        assert_eq!(host_name_part("::1"), "::1");
    }

    fn guard(host: Option<&str>, origin: Option<&str>, hosts: &[&str], origins: &[&str]) -> bool {
        let mut headers = HeaderMap::new();
        if let Some(host) = host {
            headers.insert(hyper::header::HOST, HeaderValue::from_str(host).unwrap());
        }
        if let Some(origin) = origin {
            headers.insert("origin", HeaderValue::from_str(origin).unwrap());
        }
        let hosts: Vec<String> = hosts.iter().map(|h| h.to_string()).collect();
        let origins: Vec<String> = origins.iter().map(|o| o.to_string()).collect();
        host_origin_ok(&headers, &hosts, &origins)
    }

    #[test]
    fn the_guard_admits_loopback_literals_and_listed_names_only() {
        for host in [
            "127.0.0.1",
            "127.0.0.1:8478",
            "127.9.9.9:1",
            "[::1]:8478",
            "localhost:1",
        ] {
            assert!(guard(Some(host), None, &[], &[]), "{host}");
        }
        // Rebinding-shaped names, a missing Host, a routable address.
        for host in [
            "evil.example",
            "localhost.evil.example",
            "127.0.0.1.nip.io",
            "10.0.0.5:8478",
        ] {
            assert!(!guard(Some(host), None, &[], &[]), "{host}");
        }
        assert!(!guard(None, None, &[], &[]), "no Host");
        // An Operator-listed name, with or without its port.
        assert!(guard(
            Some("proxy.internal"),
            None,
            &["proxy.internal"],
            &[]
        ));
        assert!(guard(
            Some("proxy.internal:8478"),
            None,
            &["proxy.internal"],
            &[]
        ));
        assert!(guard(
            Some("PROXY.internal:8478"),
            None,
            &["proxy.internal"],
            &[]
        ));
    }

    #[test]
    fn any_origin_is_refused_unless_listed() {
        assert!(!guard(
            Some("127.0.0.1"),
            Some("https://evil.example"),
            &[],
            &[]
        ));
        assert!(!guard(Some("127.0.0.1"), Some("null"), &[], &[]));
        assert!(guard(
            Some("127.0.0.1"),
            Some("https://app.example"),
            &[],
            &["https://app.example"]
        ));
    }

    #[test]
    fn replace_bytes_zero_allocs_on_miss_and_replaces_all_occurrences() {
        assert_eq!(
            replace_bytes(b"hello world", b"secret", b"[REDACTED]"),
            None
        );
        assert_eq!(replace_bytes(b"short", b"longer-needle", b"x"), None);
        assert_eq!(replace_bytes(b"abc", b"", b"x"), None);
        assert_eq!(
            replace_bytes(b"key=sk-1 and key=sk-1!", b"sk-1", b"[REDACTED]").as_deref(),
            Some(&b"key=[REDACTED] and key=[REDACTED]!"[..])
        );
    }
}
