//! The Control API's auth layer (story 17-3; story 21-4 made it AD-20's
//! credential resolver): ONE middleware over every route, resolving the
//! presented `Authorization: Bearer` credential against the host's
//! [`CredentialResolver`] and checking the resolved class against the
//! authority matrix ([`CredentialClass::allows`]).
//!
//! The resolver holds NO credential value — only the SHA-256 of each one
//! with its class (AD-22: every credential is looked up by hash). The local
//! operator token (minted per serve, written to `control.json`) and the
//! `--bearer-secret` value (resolved at startup through the engine's
//! `SecretResolver` composite, AD-10) are both operator/Host bearer
//! credentials — the only class issued today; the other AD-20 classes
//! (announce-scoped, Run Key, refresh, proxy-access, Node) land with their
//! stories (22-1, 22-3, 24-2, the Hub story).
//!
//! No-leak discipline (NFR-6): the presented value is hashed and compared in
//! CONSTANT TIME against EVERY entry (no early exit — the number of entries
//! and their order never shape the timing by content); a 401 never echoes
//! it (the body is static — see [`super::error`]); no response, log line or
//! SSE frame carries a credential.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use hekma_engine::{
    AnnounceCredential, AnnounceCredentialState, CredentialMatch, PresentedState, SecretString,
    TokenClass,
};

use super::error::ApiError;
use super::ApiState;

/// The credential classes of AD-20's authority matrix (story 22-1 adds the
/// Run Key, refresh and announce classes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CredentialClass {
    /// The operator/Host bearer: the local operator token and the
    /// `--bearer-secret` value. Never accepted by the Metering Proxy and
    /// never handed to an agent.
    OperatorBearer,
    /// Phase 4B (PR 4.5, `--ro-bearer-secret`): read-only operator bearer.
    /// Permitted on safe `GET`/`HEAD` Operator reads; refused `403` on every
    /// mutation (`POST`/`PUT`/`PATCH`/`DELETE`).
    ReadOnlyBearer,
    /// Phase 4B (PR 4.5, `--scoped-bearer-secret`): label-scoped read-only
    /// operator bearer. Permitted on safe `GET`/`HEAD` reads and constrained
    /// by its bound [`hekma_engine::Selector`].
    ScopedBearer,
    /// A Run's own credential (`hk_run_`): a Caller on its Run's subtree.
    RunKey,
    /// A single-use refresh credential (`hk_ref_`).
    Refresh,
    /// A binding's announce credential (`hk_ann_`, story 23-2): announce
    /// beneath its binding, and heartbeat or close the Runs it created.
    Announce,
    /// A per-binding proxy-access credential (`hk_pxy_`): nothing accepts
    /// one in this release (the authenticated proxy beyond loopback does).
    ProxyAccess,
}

impl CredentialClass {
    /// Every class (the matrix's rows).
    #[cfg(test)]
    pub(crate) const ALL: [CredentialClass; 7] = [
        CredentialClass::OperatorBearer,
        CredentialClass::ReadOnlyBearer,
        CredentialClass::ScopedBearer,
        CredentialClass::RunKey,
        CredentialClass::Refresh,
        CredentialClass::Announce,
        CredentialClass::ProxyAccess,
    ];

    /// The class of an engine-issued token.
    pub(crate) fn of_token(class: TokenClass) -> Self {
        match class {
            TokenClass::RunKey => CredentialClass::RunKey,
            TokenClass::Refresh => CredentialClass::Refresh,
            TokenClass::Announce => CredentialClass::Announce,
            TokenClass::ProxyAccess => CredentialClass::ProxyAccess,
        }
    }
}

/// The route families a credential may be presented on (the matrix's
/// columns, story 22-1). `Proxy` and `OtlpIntake` have no Control API
/// route; their cells are pinned for the stories that add them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // `Proxy`: pinned, no route here.
pub(crate) enum RouteFamily {
    /// Every route that is not one of the Caller families: the fleet,
    /// instances, config, labels, Policies, the listing, a Run's read,
    /// events, export, the set verbs, revoke-keys and keys.
    Operator,
    /// `POST /v0/runs` — open a child Run.
    RunOpen,
    /// `POST /v0/runs/{id}/close` — close a child Run.
    RunClose,
    /// `PATCH /v0/runs/{id}/limits` — set Run-level limits.
    RunLimits,
    /// `POST /v0/runs/refresh` — trade a refresh credential.
    RunRefresh,
    /// The shared Metering Proxy (no consumer until it exists).
    Proxy,
    /// `POST /v0/runs/{id}/heartbeat` — renew a Run's Lease (story 23-2).
    Heartbeat,
    /// `POST /v0/runs/announce` — announce a Run beneath a binding (story
    /// 23-2).
    Announce,
    /// OTLP intake.
    OtlpIntake,
}

impl RouteFamily {
    /// Every family (the matrix's columns).
    #[cfg(test)]
    pub(crate) const ALL: [RouteFamily; 9] = [
        RouteFamily::Operator,
        RouteFamily::RunOpen,
        RouteFamily::RunClose,
        RouteFamily::RunLimits,
        RouteFamily::RunRefresh,
        RouteFamily::Proxy,
        RouteFamily::Heartbeat,
        RouteFamily::OtlpIntake,
        RouteFamily::Announce,
    ];

    /// The family a Control API request belongs to, by method and path.
    pub(crate) fn of(method: &Method, path: &str) -> Self {
        let segments: Vec<&str> = path.trim_end_matches('/').split('/').collect();
        match (method, segments.as_slice()) {
            (&Method::POST, ["", "v0", "runs"]) => RouteFamily::RunOpen,
            (&Method::POST, ["", "v0", "runs", "refresh"]) => RouteFamily::RunRefresh,
            (&Method::POST, ["", "v0", "runs", "announce"]) => RouteFamily::Announce,
            (&Method::POST, ["", "v0", "runs", _, "heartbeat"]) => RouteFamily::Heartbeat,
            (&Method::POST, ["", "v1", "metrics"]) => RouteFamily::OtlpIntake,
            (&Method::POST, ["", "v0", "runs", _, "close"]) => RouteFamily::RunClose,
            (&Method::PATCH, ["", "v0", "runs", _, "limits"]) => RouteFamily::RunLimits,
            _ => RouteFamily::Operator,
        }
    }
}

impl CredentialClass {
    /// The authority matrix (`class × route family`, R1.11) — ONE table. A
    /// class refused on a family answers `403 forbidden`; a Run Key acting
    /// outside its own subtree is the job's `403 run-out-of-scope`.
    pub(crate) fn allows(self, family: RouteFamily) -> bool {
        use CredentialClass as C;
        use RouteFamily as F;
        match (self, family) {
            (C::OperatorBearer, F::Operator | F::RunOpen | F::RunClose | F::RunLimits) => true,
            (
                C::OperatorBearer,
                F::RunRefresh | F::Proxy | F::Heartbeat | F::OtlpIntake | F::Announce,
            ) => false,
            // Phase 4B (PR 4.5): read-only & label-scoped bearers may only reach
            // the Operator family (and require_bearer additionally restricts
            // them to safe GET/HEAD methods).
            (C::ReadOnlyBearer | C::ScopedBearer, F::Operator) => true,
            (C::ReadOnlyBearer | C::ScopedBearer, _) => false,
            // Story 23-2: a Run Key heartbeats its own subtree (the job
            // checks the subtree).
            (C::RunKey, F::RunOpen | F::RunClose | F::RunLimits | F::Proxy | F::Heartbeat) => true,
            (C::RunKey, F::Operator | F::RunRefresh | F::OtlpIntake | F::Announce) => false,
            (C::Refresh, F::RunRefresh) => true,
            (C::Refresh, _) => false,
            // Story 23-2: announce beneath its binding; heartbeat or close
            // only the Runs it created (the jobs check `created_by_hash`).
            (C::Announce, F::Announce | F::Heartbeat | F::OtlpIntake | F::RunClose) => true,
            (C::Announce, _) => false,
            (C::ProxyAccess, _) => false,
        }
    }
}

/// Who a request acts as (inserted by [`require_bearer`] on every request
/// it lets through).
#[derive(Clone, Debug)]
pub(crate) enum Authority {
    /// The operator/Host bearer (full read/write).
    Operator,
    /// A read-only operator bearer (`--ro-bearer-secret`, PR 4.5).
    ReadOnlyOperator,
    /// A label-scoped read-only operator bearer (`--scoped-bearer-secret`, PR 4.5).
    ScopedOperator(hekma_engine::Selector),
    /// A Run Key: its Run's Caller.
    Caller(CredentialMatch),
    /// A refresh credential, passed to the refresh job (which reads the
    /// store: refresh credentials are never in the snapshot).
    Refresh(Arc<SecretString>),
    /// A binding's announce credential (story 23-2), re-validated by each
    /// job it reaches.
    Announcer(AnnounceCredential),
}

impl Authority {
    /// Optional label scope enforced on Run/Event reads for scoped bearers.
    pub(crate) fn label_scope(&self) -> Option<&hekma_engine::Selector> {
        match self {
            Authority::ScopedOperator(sel) => Some(sel),
            _ => None,
        }
    }

    /// The engine actor this authority acts as: the Operator, or a Run
    /// Key's Caller. A refresh credential, announcer, or read-only/scoped
    /// bearer acts as no mutating actor — refuse with `403 forbidden`.
    pub(crate) fn actor(&self) -> Result<hekma_engine::RunActor, ApiError> {
        match self {
            Authority::Operator => Ok(hekma_engine::RunActor::Operator),
            Authority::Caller(matched) => Ok(matched.actor()),
            Authority::ReadOnlyOperator
            | Authority::ScopedOperator(_)
            | Authority::Refresh(_)
            | Authority::Announcer(_) => Err(ApiError::forbidden()),
        }
    }

    /// The engine actor for a Lease verb (story 23-2: heartbeat, close):
    /// the Operator, a Run Key's Caller, or an announcer.
    pub(crate) fn lease_actor(&self) -> Result<hekma_engine::LeaseActor, ApiError> {
        match self {
            Authority::Announcer(credential) => {
                Ok(hekma_engine::LeaseActor::Announcer(credential.clone()))
            }
            other => other.actor().map(hekma_engine::LeaseActor::Actor),
        }
    }
}

/// The rate-limited count of unresolved presentations (story 22-1, T5.6):
/// never a value, never an event — counts by class prefix, at most one
/// diagnostic line per interval.
#[derive(Clone)]
pub(crate) struct AuthDiagnostics {
    inner: Arc<Mutex<DiagnosticsInner>>,
    notifier: Option<Arc<crate::Notifier>>,
    interval: Duration,
}

struct DiagnosticsInner {
    counts: BTreeMap<&'static str, u64>,
    last: Option<Instant>,
    /// Presentations the engine could not check (a store failure), and when
    /// that was last reported.
    check_failures: u64,
    last_check_failure: Option<Instant>,
    /// Story 23-3: the OTLP intake's skipped points, Caller labels skipped
    /// on bound keys, and counter re-bases, and when they were last
    /// reported.
    intake_skipped: u64,
    intake_labels: u64,
    intake_rebased: u64,
    last_intake: Option<Instant>,
    /// Tokens the URL scan left past its cap (refused with the request, not
    /// revoked), and when that was last reported.
    url_overflow: u64,
    last_url_overflow: Option<Instant>,
}

impl AuthDiagnostics {
    /// One line per minute at most.
    pub(crate) const INTERVAL: Duration = Duration::from_secs(60);

    /// Counting into `notifier` (none: counted, never written).
    pub(crate) fn new(notifier: Option<crate::Notifier>, interval: Duration) -> Self {
        AuthDiagnostics {
            inner: Arc::new(Mutex::new(DiagnosticsInner {
                counts: BTreeMap::new(),
                last: None,
                check_failures: 0,
                last_check_failure: None,
                url_overflow: 0,
                last_url_overflow: None,
                intake_skipped: 0,
                intake_labels: 0,
                intake_rebased: 0,
                last_intake: None,
            })),
            notifier: notifier.map(Arc::new),
            interval,
        }
    }

    /// The prefix bucket of a presentation (public structure only).
    fn bucket(presented: Option<&str>) -> &'static str {
        match presented {
            None => "none",
            Some(value) => match TokenClass::of_prefix(value) {
                Some(class) => class.prefix(),
                None => "other",
            },
        }
    }

    /// Count one unresolved presentation; emit the line when the interval
    /// has passed. Returns the line emitted, if any (for tests).
    pub(crate) fn unresolved(&self, presented: Option<&str>) -> Option<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        *inner.counts.entry(Self::bucket(presented)).or_default() += 1;
        let due = inner
            .last
            .is_none_or(|last| last.elapsed() >= self.interval);
        if !due {
            return None;
        }
        let total: u64 = inner.counts.values().sum();
        let by_prefix = inner
            .counts
            .iter()
            .map(|(bucket, count)| format!("{bucket} {count}"))
            .collect::<Vec<_>>()
            .join(", ");
        let line = format!(
            "the Control API refused {total} unrecognised credential presentation(s) since the \
             last report ({by_prefix}); no value is recorded"
        );
        inner.counts.clear();
        inner.last = Some(Instant::now());
        drop(inner);
        if let Some(notifier) = &self.notifier {
            notifier.note(&line);
        }
        Some(line)
    }

    /// Count one presentation the engine could not check (`detail` is the
    /// store's error text, for the Operator's diagnostic only — never a
    /// client's body); emit the line when the interval has passed. Returns
    /// the line emitted, if any (for tests).
    pub(crate) fn check_failed(&self, detail: &str) -> Option<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.check_failures += 1;
        let due = inner
            .last_check_failure
            .is_none_or(|last| last.elapsed() >= self.interval);
        if !due {
            return None;
        }
        let line = format!(
            "the Control API could not check {} credential presentation(s) since the last \
             report and answered 500: {detail}",
            inner.check_failures
        );
        inner.check_failures = 0;
        inner.last_check_failure = Some(Instant::now());
        drop(inner);
        if let Some(notifier) = &self.notifier {
            notifier.note(&line);
        }
        Some(line)
    }

    /// Count the OTLP intake's skipped points, skipped Caller labels and
    /// counter re-bases (story 23-3); emit one line when the interval has
    /// passed and anything was counted. Never a value. Returns the line
    /// emitted, if any (for tests).
    pub(crate) fn intake(&self, skipped: u64, labels: u64, rebased: u64) -> Option<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.intake_skipped += skipped;
        inner.intake_labels += labels;
        inner.intake_rebased += rebased;
        let total = inner.intake_skipped + inner.intake_labels + inner.intake_rebased;
        let due = inner
            .last_intake
            .is_none_or(|last| last.elapsed() >= self.interval);
        if total == 0 || !due {
            return None;
        }
        let line = format!(
            "the OTLP intake skipped {} data point(s) and {} Caller label(s) on keys their \
             binding sets, and re-based {} restarted counter(s), since the last report; no \
             value is recorded",
            inner.intake_skipped, inner.intake_labels, inner.intake_rebased
        );
        inner.intake_skipped = 0;
        inner.intake_labels = 0;
        inner.intake_rebased = 0;
        inner.last_intake = Some(Instant::now());
        drop(inner);
        if let Some(notifier) = &self.notifier {
            notifier.note(&line);
        }
        Some(line)
    }

    /// Count the tokens refused URLs carried past the URL scan's cap (an
    /// upper bound on the distinct values: repeats past the cap are not
    /// hashed, so each is counted). The request is refused whatever the
    /// count, but those values are NOT revoked — the Operator learns how
    /// many, at most one line per interval, with the remedy; never a value.
    /// Returns the line emitted, if any (for tests).
    pub(crate) fn url_scan_overflow(&self, overflow: usize) -> Option<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.url_overflow += overflow as u64;
        let due = inner
            .last_url_overflow
            .is_none_or(|last| last.elapsed() >= self.interval);
        if !due {
            return None;
        }
        let count = inner.url_overflow;
        let line = format!(
            "the Control API refused {count} credential(s) in URLs past the scan cap of {} and \
             could not revoke them; if one may be the Run's, revoke its keys with `hekma run \
             revoke-keys`",
            hekma_engine::URL_SCAN_MAX_TOKENS,
        );
        inner.url_overflow = 0;
        inner.last_url_overflow = Some(Instant::now());
        drop(inner);
        if let Some(notifier) = &self.notifier {
            notifier.note(&line);
        }
        Some(line)
    }
}

type CredentialEntries = Vec<([u8; 32], CredentialClass, Option<hekma_engine::Selector>)>;

/// The host's credential resolver: `(sha256(credential), class, optional scope)` entries,
/// shared by every listener (the local endpoint and `--listen`). Wrapped in an
/// `RwLock` so `--bearer-secret` rotations take effect live (30s poll / SIGHUP)
/// without restarting the host (Phase 3B / PR 3.5).
#[derive(Clone, Default)]
pub(crate) struct CredentialResolver {
    entries: std::sync::Arc<std::sync::RwLock<CredentialEntries>>,
}

impl CredentialResolver {
    /// A resolver over `(credential, class)` pairs — each credential is
    /// hashed here and its value is never kept.
    #[cfg(test)]
    pub(crate) fn new<'a>(
        credentials: impl IntoIterator<Item = (&'a str, CredentialClass)>,
    ) -> Self {
        Self::new_with_scopes(credentials.into_iter().map(|(v, c)| (v, c, None)))
    }

    /// A resolver over `(credential, class, optional_selector)` triples.
    pub(crate) fn new_with_scopes<'a>(
        credentials: impl IntoIterator<
            Item = (&'a str, CredentialClass, Option<hekma_engine::Selector>),
        >,
    ) -> Self {
        let entries = credentials
            .into_iter()
            .map(|(value, class, scope)| (sha256(value.as_bytes()), class, scope))
            .collect();
        CredentialResolver {
            entries: std::sync::Arc::new(std::sync::RwLock::new(entries)),
        }
    }

    /// Atomically replace the resolver's static credential hashes (used by
    /// live `--bearer-secret` hot-reload while preserving the local operator
    /// token, read-only bearer, and scoped bearers). Returns `true` if the set
    /// actually changed.
    pub(crate) fn replace_with_scopes<'a>(
        &self,
        credentials: impl IntoIterator<
            Item = (&'a str, CredentialClass, Option<hekma_engine::Selector>),
        >,
    ) -> bool {
        let next: CredentialEntries = credentials
            .into_iter()
            .map(|(value, class, scope)| (sha256(value.as_bytes()), class, scope))
            .collect();
        let mut guard = self.entries.write().unwrap_or_else(|p| p.into_inner());
        if *guard == next {
            return false;
        }
        *guard = next;
        true
    }

    /// Resolve a presented credential to its `(class, optional_scope)`. `None`
    /// (nothing presented) never resolves. The presented value is hashed once
    /// and compared in constant time against EVERY entry — the loop never exits
    /// early on a match.
    pub(crate) fn resolve_with_scope(
        &self,
        presented: Option<&str>,
    ) -> Option<(CredentialClass, Option<hekma_engine::Selector>)> {
        let presented = presented?;
        let digest = sha256(presented.as_bytes());
        let guard = self.entries.read().unwrap_or_else(|p| p.into_inner());
        let mut found: Option<(CredentialClass, Option<hekma_engine::Selector>)> = None;
        for (hash, class, scope) in guard.iter() {
            if constant_time_eq(&digest, hash) && found.is_none() {
                found = Some((*class, scope.clone()));
            }
        }
        found
    }

    /// Resolve a presented credential to its class.
    #[cfg(test)]
    pub(crate) fn resolve(&self, presented: Option<&str>) -> Option<CredentialClass> {
        self.resolve_with_scope(presented).map(|(c, _)| c)
    }

    #[cfg(test)]
    pub(crate) fn replace<'a>(
        &self,
        credentials: impl IntoIterator<Item = (&'a str, CredentialClass)>,
    ) -> bool {
        self.replace_with_scopes(credentials.into_iter().map(|(v, c)| (v, c, None)))
    }
}

impl std::fmt::Debug for CredentialResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never a hash, never a value — the count is a configuration fact.
        let count = self.entries.read().unwrap_or_else(|p| p.into_inner()).len();
        write!(f, "CredentialResolver({count} credentials)")
    }
}

/// The SHA-256 of `bytes` (the vendored ring digest — no new package).
fn sha256(bytes: &[u8]) -> [u8; 32] {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(digest.as_ref());
    out
}

/// Byte-equal in time independent of WHERE the first difference is (fold-XOR
/// over the full extent; the only early signal a caller could observe is
/// length, which the HTTP header framing already discloses — content never
/// influences control flow).
pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    let bound = a.len().max(b.len());
    for index in 0..bound {
        let left = a.get(index).copied().unwrap_or(0);
        let right = b.get(index).copied().unwrap_or(0);
        diff |= (left ^ right) as usize;
    }
    diff == 0
}

/// Extract the bearer value from an `Authorization: Bearer <value>` header —
/// `None` when the header is absent, non-UTF-8, not the Bearer scheme, or
/// presented AMBIGUOUSLY (more than one `Authorization` field — RFC 9110's
/// recipient rule: several credentials cannot be disambiguated, so the
/// request is refused, never first-wins).
fn presented_bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    let mut values = headers.get_all(AUTHORIZATION).iter();
    let value = match (values.next(), values.next()) {
        (Some(one), None) => one,
        // Zero or multiple Authorization fields: not a presentation.
        _ => return None,
    };
    let value = value.to_str().ok()?;
    // The auth-scheme token is CASE-INSENSITIVE (RFC 9110 §11): `bearer`,
    // `BEARER`, and `Bearer` are the same scheme.
    let (scheme, rest) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    // Extra SP between scheme and token is legal (1*SP); an EMPTY token is
    // not a presentation.
    let token = rest.trim_start_matches(' ');
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// The ONE auth gate over every route (`middleware::from_fn_with_state`):
/// a request whose credential does not resolve is answered 401 (a static
/// body and `WWW-Authenticate: Bearer`) WITHOUT reaching any handler; a
/// resolved credential whose class the route family does not allow is the
/// typed 403. Story 22-1: an `hk_`-shaped bearer resolves through the
/// engine's lock-free snapshot ([`hekma_engine::Engine::authenticate`]),
/// with one store read on a miss to tell a revoked credential (`401
/// credential-revoked`) from an unknown one (`401 unauthorized`); a
/// supervised Run's key is refused beyond loopback; a refresh credential
/// passes to the refresh route's job. The resolved [`Authority`] rides the
/// request. An authenticated request is counted as host activity.
pub(crate) async fn require_bearer(
    State(state): State<ApiState>,
    mut request: Request,
    next: Next,
) -> Response {
    // A presented credential is a sensitive header value from here on.
    if let Some(value) = request.headers_mut().get_mut(AUTHORIZATION) {
        value.set_sensitive(true);
    }
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let family = RouteFamily::of(&method, &path);
    let presented = presented_bearer(request.headers()).map(str::to_string);
    let authority = match authorize(&state, &method, &path, presented.as_deref(), family).await {
        Ok(authority) => authority,
        Err(refusal) => return refusal.into_response(),
    };
    // Story 21-6: the presented credential's HASH rides the request (never
    // the value) — a set token is bound to the credential that minted it.
    let credential = Credential(sha256(presented.unwrap_or_default().as_bytes()));
    request.extensions_mut().insert(credential);
    request.extensions_mut().insert(authority);
    // A passive read (`hekma top`'s polling, since 0.13.0) is not activity:
    // only its event stream, inside the stream's cap, holds the host (D8).
    let _active =
        counts_as_activity(request.method(), request.headers()).then(|| state.activity.enter());
    next.run(request).await
}

/// Whether a request keeps the auto-started host from idling out: every
/// request but a `GET` marked [`crate::PASSIVE_READ_HEADER`].
fn counts_as_activity(method: &Method, headers: &axum::http::HeaderMap) -> bool {
    !(method == Method::GET && headers.contains_key(crate::PASSIVE_READ_HEADER))
}

fn scoped_bearer_path_allowed(path: &str) -> bool {
    if matches!(
        path,
        "/v0/version" | "/healthz" | "/readyz" | "/v0/runs" | "/v0/events"
    ) {
        return true;
    }
    if let Some(rest) = path.strip_prefix("/v0/runs/") {
        return !rest.is_empty() && !rest.contains('/');
    }
    false
}

fn static_authority(
    class: CredentialClass,
    scope: Option<hekma_engine::Selector>,
    method: &Method,
    path: &str,
    family: RouteFamily,
) -> Result<Authority, ApiError> {
    if !class.allows(family) {
        return Err(ApiError::forbidden());
    }
    match class {
        CredentialClass::OperatorBearer => Ok(Authority::Operator),
        CredentialClass::ReadOnlyBearer => {
            if matches!(*method, Method::GET | Method::HEAD) {
                Ok(Authority::ReadOnlyOperator)
            } else {
                Err(ApiError::forbidden())
            }
        }
        CredentialClass::ScopedBearer => {
            if matches!(*method, Method::GET | Method::HEAD) && scoped_bearer_path_allowed(path) {
                match scope {
                    Some(sel) => Ok(Authority::ScopedOperator(sel)),
                    None => Err(ApiError::forbidden()),
                }
            } else {
                Err(ApiError::forbidden())
            }
        }
        _ => Err(ApiError::forbidden()),
    }
}

/// Resolve and authorize one presentation for `family`.
async fn authorize(
    state: &ApiState,
    method: &Method,
    path: &str,
    presented: Option<&str>,
    family: RouteFamily,
) -> Result<Authority, ApiError> {
    let Some((class, secret)) = presented.and_then(hekma_engine::parse_presented) else {
        return match state.resolver.resolve_with_scope(presented) {
            Some((class, scope)) => static_authority(class, scope, method, path, family),
            None => {
                state.auth_diagnostics.unresolved(presented);
                Err(ApiError::unauthorized())
            }
        };
    };
    let presented = presented.unwrap_or_default();
    if class == TokenClass::Announce {
        return authorize_announcer(state, method, path, presented, family).await;
    }
    // Resolve before anything is locked or written: the lock-free snapshot,
    // then one read on the engine's credential reader. Only a credential
    // that resolves goes further.
    let matched = match state.engine.credential_state(presented).await {
        Ok(PresentedState::Active(matched)) => matched,
        // A used refresh credential presented on the refresh route is reuse:
        // the refresh job acts on it. Anywhere else it is simply revoked.
        Ok(PresentedState::Used(matched))
            if matched.class == TokenClass::Refresh && family == RouteFamily::RunRefresh =>
        {
            matched
        }
        Ok(PresentedState::Used(_) | PresentedState::Revoked) => {
            return Err(ApiError::credential_revoked())
        }
        Ok(PresentedState::Unknown) => {
            // An operator secret that happens to have a token's shape still
            // resolves as the static bearer.
            if let Some((class, scope)) = state.resolver.resolve_with_scope(Some(presented)) {
                return static_authority(class, scope, method, path, family);
            }
            state.auth_diagnostics.unresolved(Some(presented));
            return Err(ApiError::unauthorized());
        }
        // The engine could not check it (a store failure). The client is
        // unauthenticated: it gets a static 500, and the store's text goes
        // to the Operator's diagnostic only.
        Err(err) => {
            state.auth_diagnostics.check_failed(&err.to_string());
            return Err(ApiError::credential_check_failed());
        }
    };
    let gated = gate(matched, state.loopback, family).map(|authority| match authority {
        // A refresh credential rides to the refresh job as its value (the
        // job re-reads the row; refresh credentials are never indexed).
        Authority::Caller(matched) if matched.class == TokenClass::Refresh => {
            Authority::Refresh(Arc::new(secret))
        }
        other => other,
    });
    if gated.as_ref().is_err_and(ApiError::is_unauthorized) {
        state.auth_diagnostics.unresolved(Some(presented));
    }
    gated
}

/// Resolve and authorize an announce credential (story 23-2): one read on
/// the engine's credential reader — never a lock or a writer job.
async fn authorize_announcer(
    state: &ApiState,
    method: &Method,
    path: &str,
    presented: &str,
    family: RouteFamily,
) -> Result<Authority, ApiError> {
    match state.engine.announce_credential(presented).await {
        Ok(AnnounceCredentialState::Active(credential)) => {
            if CredentialClass::Announce.allows(family) {
                Ok(Authority::Announcer(credential))
            } else {
                Err(ApiError::forbidden())
            }
        }
        Ok(AnnounceCredentialState::Revoked) => Err(ApiError::credential_revoked()),
        Ok(AnnounceCredentialState::Unknown) => {
            if let Some((class, scope)) = state.resolver.resolve_with_scope(Some(presented)) {
                return static_authority(class, scope, method, path, family);
            }
            state.auth_diagnostics.unresolved(Some(presented));
            Err(ApiError::unauthorized())
        }
        Err(err) => {
            state.auth_diagnostics.check_failed(&err.to_string());
            Err(ApiError::credential_check_failed())
        }
    }
}

/// The decision over a recognised engine credential (pure): P5 first — a
/// supervised Run's key has no legitimate network use, so beyond loopback
/// it is answered as unrecognised — then the matrix.
fn gate(
    matched: CredentialMatch,
    loopback: bool,
    family: RouteFamily,
) -> Result<Authority, ApiError> {
    if matched.supervised && !loopback {
        return Err(ApiError::unauthorized());
    }
    if !CredentialClass::of_token(matched.class).allows(family) {
        return Err(ApiError::forbidden());
    }
    Ok(Authority::Caller(matched))
}

/// Refuse a credential in a URL (story 22-1, R1.12): BEFORE
/// authentication, a request whose path or query (raw, or percent-decoded)
/// carries an `hk_run_`/`hk_ref_`/`hk_ann_` token is answered `400
/// credential-in-url` with a static body. A complete token so exposed has
/// reached someone's access log, so an active one is revoked
/// (`exposed-in-url`).
pub(crate) async fn refuse_credential_in_url(
    State(state): State<ApiState>,
    request: Request,
    next: Next,
) -> Response {
    let target = request
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str().to_string())
        .unwrap_or_default();
    let scan = hekma_engine::scan_url(&target);
    if !scan.found {
        return next.run(request).await;
    }
    // Past the scan's cap the tokens are refused with the request but not
    // revoked: that is the Operator's to know (rate-limited), never the
    // client's — the refusal body stays static.
    if scan.overflow > 0 {
        state.auth_diagnostics.url_scan_overflow(scan.overflow);
    }
    drop(request);
    if !scan.tokens.is_empty() {
        // Best-effort: the refusal stands whatever the revocation's fate
        // (a read-only engine, a store error).
        let _ = state.engine.revoke_exposed(scan.tokens).await;
    }
    ApiError::credential_in_url().into_response()
}

/// The SHA-256 of the credential that authenticated a request (story 21-6:
/// the set-token binding). Inserted by [`require_bearer`]; never a value.
#[derive(Clone, Copy)]
pub(crate) struct Credential(pub(crate) [u8; 32]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_get_marked_passive_is_not_activity() {
        let mut passive = axum::http::HeaderMap::new();
        passive.insert(crate::PASSIVE_READ_HEADER, "1".parse().unwrap());
        let plain = axum::http::HeaderMap::new();
        assert!(!counts_as_activity(&Method::GET, &passive));
        assert!(counts_as_activity(&Method::GET, &plain));
        // A write is activity whatever it carries.
        for method in [Method::POST, Method::PATCH, Method::PUT, Method::DELETE] {
            assert!(counts_as_activity(&method, &passive), "{method}");
        }
    }

    #[test]
    fn a_presented_credential_resolves_to_its_class_and_nothing_else_does() {
        let resolver = CredentialResolver::new([
            ("local-token", CredentialClass::OperatorBearer),
            ("correct-horse", CredentialClass::OperatorBearer),
        ]);
        assert_eq!(
            resolver.resolve(Some("local-token")),
            Some(CredentialClass::OperatorBearer)
        );
        assert_eq!(
            resolver.resolve(Some("correct-horse")),
            Some(CredentialClass::OperatorBearer)
        );
        assert_eq!(resolver.resolve(Some("wrong-horse")), None);
        assert_eq!(resolver.resolve(Some("correct-horse ")), None);
        assert_eq!(resolver.resolve(Some("")), None);
        // No presentation at all never resolves.
        assert_eq!(resolver.resolve(None), None);
        // An empty resolver resolves nothing.
        assert_eq!(CredentialResolver::default().resolve(Some("x")), None);
    }

    #[test]
    fn the_authority_matrix_pins_every_cell() {
        use CredentialClass as C;
        use RouteFamily as F;
        // The whole table, cell by cell (R1.11): (class, family, allowed).
        let table = [
            (C::OperatorBearer, F::Operator, true),
            (C::OperatorBearer, F::RunOpen, true),
            (C::OperatorBearer, F::RunClose, true),
            (C::OperatorBearer, F::RunLimits, true),
            (C::OperatorBearer, F::RunRefresh, false),
            (C::OperatorBearer, F::Proxy, false),
            (C::OperatorBearer, F::Heartbeat, false),
            (C::OperatorBearer, F::OtlpIntake, false),
            (C::OperatorBearer, F::Announce, false),
            (C::ReadOnlyBearer, F::Operator, true),
            (C::ReadOnlyBearer, F::RunOpen, false),
            (C::ReadOnlyBearer, F::RunClose, false),
            (C::ReadOnlyBearer, F::RunLimits, false),
            (C::ReadOnlyBearer, F::RunRefresh, false),
            (C::ReadOnlyBearer, F::Proxy, false),
            (C::ReadOnlyBearer, F::Heartbeat, false),
            (C::ReadOnlyBearer, F::OtlpIntake, false),
            (C::ReadOnlyBearer, F::Announce, false),
            (C::ScopedBearer, F::Operator, true),
            (C::ScopedBearer, F::RunOpen, false),
            (C::ScopedBearer, F::RunClose, false),
            (C::ScopedBearer, F::RunLimits, false),
            (C::ScopedBearer, F::RunRefresh, false),
            (C::ScopedBearer, F::Proxy, false),
            (C::ScopedBearer, F::Heartbeat, false),
            (C::ScopedBearer, F::OtlpIntake, false),
            (C::ScopedBearer, F::Announce, false),
            (C::RunKey, F::Operator, false),
            (C::RunKey, F::RunOpen, true),
            (C::RunKey, F::RunClose, true),
            (C::RunKey, F::RunLimits, true),
            (C::RunKey, F::RunRefresh, false),
            (C::RunKey, F::Proxy, true),
            // Story 23-2: a Run Key heartbeats its own subtree.
            (C::RunKey, F::Heartbeat, true),
            (C::RunKey, F::OtlpIntake, false),
            (C::RunKey, F::Announce, false),
            (C::Refresh, F::Operator, false),
            (C::Refresh, F::RunOpen, false),
            (C::Refresh, F::RunClose, false),
            (C::Refresh, F::RunLimits, false),
            (C::Refresh, F::RunRefresh, true),
            (C::Refresh, F::Proxy, false),
            (C::Refresh, F::Heartbeat, false),
            (C::Refresh, F::OtlpIntake, false),
            (C::Refresh, F::Announce, false),
            (C::Announce, F::Operator, false),
            (C::Announce, F::RunOpen, false),
            // Story 23-2: an announcer closes the Runs it created.
            (C::Announce, F::RunClose, true),
            (C::Announce, F::RunLimits, false),
            (C::Announce, F::RunRefresh, false),
            (C::Announce, F::Proxy, false),
            (C::Announce, F::Heartbeat, true),
            (C::Announce, F::OtlpIntake, true),
            (C::Announce, F::Announce, true),
            (C::ProxyAccess, F::Operator, false),
            (C::ProxyAccess, F::RunOpen, false),
            (C::ProxyAccess, F::RunClose, false),
            (C::ProxyAccess, F::RunLimits, false),
            (C::ProxyAccess, F::RunRefresh, false),
            (C::ProxyAccess, F::Proxy, false),
            (C::ProxyAccess, F::Heartbeat, false),
            (C::ProxyAccess, F::OtlpIntake, false),
            (C::ProxyAccess, F::Announce, false),
        ];
        assert_eq!(table.len(), C::ALL.len() * F::ALL.len());
        for (class, family, allowed) in table {
            assert_eq!(class.allows(family), allowed, "{class:?} x {family:?}");
        }
    }

    #[test]
    fn a_supervised_key_is_refused_beyond_loopback_and_every_class_meets_the_matrix() {
        let matched = |class: TokenClass, supervised: bool| CredentialMatch {
            class,
            run_id: hekma_engine::RunId::from_wire("run_x"),
            token_id: "0123456789ab".to_string(),
            supervised,
            hash: hekma_engine::TokenHash::of_token("hk_run_x"),
        };
        // A supervised Run's key: fine on loopback, unrecognised beyond.
        assert!(gate(
            matched(TokenClass::RunKey, true),
            true,
            RouteFamily::RunOpen
        )
        .is_ok());
        let refused = gate(
            matched(TokenClass::RunKey, true),
            false,
            RouteFamily::RunOpen,
        )
        .unwrap_err();
        assert!(refused.is_unauthorized());
        // A Control-API-opened Run's key is accepted beyond loopback.
        assert!(gate(
            matched(TokenClass::RunKey, false),
            false,
            RouteFamily::RunOpen
        )
        .is_ok());
        // Every class × family cell through the gate agrees with the table;
        // the announce credential is refused on every Control API family but
        // its own (announce, heartbeat, close — story 23-2).
        for class in [
            TokenClass::RunKey,
            TokenClass::Refresh,
            TokenClass::Announce,
            TokenClass::ProxyAccess,
        ] {
            for family in RouteFamily::ALL {
                let allowed = gate(matched(class, false), true, family).is_ok();
                assert_eq!(
                    allowed,
                    CredentialClass::of_token(class).allows(family),
                    "{class:?} x {family:?}"
                );
            }
        }
        for family in [
            RouteFamily::Operator,
            RouteFamily::RunOpen,
            RouteFamily::RunLimits,
            RouteFamily::RunRefresh,
        ] {
            assert!(gate(matched(TokenClass::Announce, false), true, family).is_err());
        }
        // The Caller authority acts as its Run's Caller.
        let authority = Authority::Caller(matched(TokenClass::RunKey, false));
        assert!(matches!(
            authority.actor(),
            Ok(hekma_engine::RunActor::Caller { .. })
        ));
        assert_eq!(
            Authority::Operator.actor().unwrap(),
            hekma_engine::RunActor::Operator
        );
        // A refresh credential acts as no one: never the Operator.
        let refresh = Authority::Refresh(Arc::new(SecretString::new("hk_ref_x")));
        assert!(refresh.actor().unwrap_err().is_forbidden());
        assert!(refresh.lease_actor().unwrap_err().is_forbidden());
        // Story 23-2: an announcer is no Run actor, but is a Lease actor.
        let announcer = Authority::Announcer(hekma_engine::AnnounceCredential {
            binding: "openai".to_string(),
            token_id: "0123456789ab".to_string(),
            hash: hekma_engine::TokenHash::of_token("hk_ann_x"),
        });
        assert!(announcer.actor().unwrap_err().is_forbidden());
        assert!(matches!(
            announcer.lease_actor(),
            Ok(hekma_engine::LeaseActor::Announcer(_))
        ));
        assert!(matches!(
            Authority::Operator.lease_actor(),
            Ok(hekma_engine::LeaseActor::Actor(
                hekma_engine::RunActor::Operator
            ))
        ));
        // A supervised launch's refresh credential follows the same
        // loopback-only rule as its Run Key.
        assert!(gate(
            matched(TokenClass::Refresh, true),
            true,
            RouteFamily::RunRefresh
        )
        .is_ok());
        assert!(gate(
            matched(TokenClass::Refresh, true),
            false,
            RouteFamily::RunRefresh
        )
        .unwrap_err()
        .is_unauthorized());
    }

    #[test]
    fn requests_map_to_their_route_family() {
        use RouteFamily as F;
        let cases = [
            (Method::POST, "/v0/runs", F::RunOpen),
            (Method::GET, "/v0/runs", F::Operator),
            (Method::POST, "/v0/runs/refresh", F::RunRefresh),
            (Method::POST, "/v0/runs/announce", F::Announce),
            (Method::POST, "/v1/metrics", F::OtlpIntake),
            (Method::GET, "/v1/metrics", F::Operator),
            (Method::GET, "/v0/runs/announce", F::Operator),
            (Method::POST, "/v0/runs/run_1/heartbeat", F::Heartbeat),
            (Method::GET, "/v0/runs/run_1/heartbeat", F::Operator),
            (Method::POST, "/v0/runs/run_1/close", F::RunClose),
            (Method::POST, "/v0/runs/close", F::Operator),
            (Method::PATCH, "/v0/runs/run_1/limits", F::RunLimits),
            (Method::GET, "/v0/runs/run_1/limits", F::Operator),
            (Method::POST, "/v0/runs/limits", F::Operator),
            (Method::GET, "/v0/runs/run_1", F::Operator),
            (Method::GET, "/v0/runs/run_1/keys", F::Operator),
            (Method::POST, "/v0/runs/run_1/revoke-keys", F::Operator),
            (Method::POST, "/v0/runs/run_1/stop", F::Operator),
            (Method::GET, "/v0/fleet", F::Operator),
            (Method::GET, "/v0/events", F::Operator),
            (Method::POST, "/v0/runs/", F::RunOpen),
            // The calls routes sit in the Operator family: the operator
            // bearer reads, every other class (a Run Key — including the
            // Run's own — refresh, announce, proxy-access) answers 403.
            (Method::GET, "/v0/calls", F::Operator),
            (
                Method::GET,
                "/v0/calls/call_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
                F::Operator,
            ),
        ];
        for (method, path, family) in cases {
            assert_eq!(RouteFamily::of(&method, path), family, "{method} {path}");
        }
    }

    #[test]
    fn unresolved_presentations_are_counted_and_reported_at_most_once_per_interval() {
        let diagnostics = AuthDiagnostics::new(None, Duration::from_secs(3600));
        let first = diagnostics
            .unresolved(Some("hk_run_ABC"))
            .expect("the first reports");
        assert!(
            first.contains("refused 1") && first.contains("hk_run_ 1"),
            "{first}"
        );
        for _ in 0..1000 {
            assert!(diagnostics
                .unresolved(Some("hk_ref_SENTINELVALUE"))
                .is_none());
        }
        // A zero interval reports again, carrying the counts since.
        let quick = AuthDiagnostics::new(None, Duration::ZERO);
        let line = quick.unresolved(Some("secret-sentinel-value")).unwrap();
        assert!(
            line.contains("other 1") && !line.contains("sentinel"),
            "{line}"
        );
        let line = quick.unresolved(None).unwrap();
        assert!(line.contains("none 1"), "{line}");
    }

    #[test]
    fn url_scan_overflow_is_counted_and_reported_at_most_once_per_interval() {
        let diagnostics = AuthDiagnostics::new(None, Duration::from_secs(3600));
        let first = diagnostics.url_scan_overflow(1).expect("the first reports");
        assert!(
            first.contains("refused 1 credential(s) in URLs past the scan cap of")
                && first.contains("hekma run revoke-keys"),
            "{first}"
        );
        // Within the interval nothing more is written, but the count grows.
        for _ in 0..100 {
            assert!(diagnostics.url_scan_overflow(2).is_none());
        }
        // A zero interval reports again, carrying the count since.
        let quick = AuthDiagnostics::new(None, Duration::ZERO);
        let line = quick.url_scan_overflow(3).unwrap();
        assert!(line.contains("refused 3 credential(s)"), "{line}");
    }

    #[test]
    fn length_differences_never_match_but_are_compared_in_constant_content_time() {
        assert!(!constant_time_eq(b"short", b"a-much-longer-attacker-token"));
        assert!(!constant_time_eq(b"a-much-longer-attacker-token", b"short"));
        assert!(constant_time_eq(b"same", b"same"));
        assert!(!constant_time_eq(b"same", b"same!"));
        assert!(constant_time_eq(b"", b""));
        assert!(!constant_time_eq(b"", b"x"));
    }

    #[test]
    fn the_debug_form_never_carries_a_value_or_a_hash() {
        let resolver =
            CredentialResolver::new([("super-secret-value", CredentialClass::OperatorBearer)]);
        let rendered = format!("{resolver:?}");
        assert!(!rendered.contains("super-secret-value"), "{rendered}");
        assert_eq!(rendered, "CredentialResolver(1 credentials)");
    }

    #[test]
    fn the_hash_is_sha256() {
        // The FIPS 180-2 "abc" vector.
        let digest = sha256(b"abc");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn the_bearer_header_parse_accepts_only_the_bearer_scheme_with_a_value() {
        let mut headers = axum::http::HeaderMap::new();
        assert_eq!(presented_bearer(&headers), None);

        headers.insert(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer tok-1"),
        );
        assert_eq!(presented_bearer(&headers), Some("tok-1"));

        // A wrong scheme is not a presentation.
        headers.insert(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("Basic dXNlcjpwYXNz"),
        );
        assert_eq!(presented_bearer(&headers), None);

        // A bare `Bearer` with no value is not a presentation either.
        headers.insert(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer "),
        );
        assert_eq!(presented_bearer(&headers), None);

        // RFC 9110 §11: the scheme is CASE-INSENSITIVE.
        headers.insert(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("bearer tok-2"),
        );
        assert_eq!(presented_bearer(&headers), Some("tok-2"));
        headers.insert(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("BEARER tok-3"),
        );
        assert_eq!(presented_bearer(&headers), Some("tok-3"));

        // MULTIPLE Authorization fields are ambiguous — refused (never
        // first-wins).
        headers.insert(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer tok-4"),
        );
        headers.append(
            AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer tok-5"),
        );
        assert_eq!(presented_bearer(&headers), None);
    }

    #[test]
    fn credential_resolver_replace_rotates_bearer_live_and_reports_change() {
        let resolver = CredentialResolver::new([
            ("local-tok", CredentialClass::OperatorBearer),
            ("old-bearer", CredentialClass::OperatorBearer),
        ]);
        assert_eq!(
            resolver.resolve(Some("old-bearer")),
            Some(CredentialClass::OperatorBearer)
        );
        // No-op replace reports false.
        assert!(!resolver.replace([
            ("local-tok", CredentialClass::OperatorBearer),
            ("old-bearer", CredentialClass::OperatorBearer),
        ]));
        // Rotating to a new bearer swaps atomically and invalidates the old bearer.
        assert!(resolver.replace([
            ("local-tok", CredentialClass::OperatorBearer),
            ("new-bearer", CredentialClass::OperatorBearer),
        ]));
        assert_eq!(resolver.resolve(Some("old-bearer")), None);
        assert_eq!(
            resolver.resolve(Some("new-bearer")),
            Some(CredentialClass::OperatorBearer)
        );
        assert_eq!(
            resolver.resolve(Some("local-tok")),
            Some(CredentialClass::OperatorBearer)
        );
    }
}
