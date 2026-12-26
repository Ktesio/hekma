//! The Control API's route handlers (story 17-3): thin projections of
//! `hekma-engine`'s PUBLIC async facade — every handler calls one engine
//! method and renders the mapped response, with error conversion delegated
//! entirely to the [`ApiError`](super::error::ApiError) mapper (`?`).
//!
//! Projection discipline (AD-20 / the frozen route table): only the named
//! facade methods appear here. Story 21-4 projects the setters the 17-3 table
//! had excluded "by design" because no CLI path needed them — every CLI write
//! now routes through this API (AD-20's one data-path owner): `send_input`,
//! the memory verbs, the restart-policy setter, `remove`'s disposition/force
//! and `start`'s detach. Still NOT projected: the log/raw-output reads (FR-41
//! forbids raw agent output unless explicitly enabled) and `reveal_secrets` —
//! NEVER, on any route, in any shape (the config read renders masked values
//! only).

use std::collections::HashSet;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Extension, Path, Query, RawQuery, State};
use axum::http::{header, HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hekma_engine::{
    AdapterRef, BreachAction, ChildRunRequest, ConfigLayer, FleetListing, LabelChange,
    RegistryError, RemoveDisposition, ResyncCursor, RunLimits, RunParent,
};
use serde::Deserialize;

use super::dto;
use super::error::{ApiError, ApiJson, ApiResult};
use super::ApiState;

/// `GET /v0/version` — the self-description (routes, auth, and stability
/// discovery all start here).
pub(crate) async fn version(State(state): State<ApiState>) -> Json<dto::VersionDocument> {
    // Story 17-4 (review finding 21): the capture posture rides the version
    // self-description — an off engine says so HERE, on the surface a Host
    // reads first, not only in a failed read round-trip. Story 21-4: read
    // at bind, so this probe never waits on an engine lock.
    let log_capture = state.log_capture;
    Json(dto::VersionDocument {
        api: dto::API_ID,
        version: dto::API_VERSION,
        stability: dto::STABILITY,
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        host_version: env!("CARGO_PKG_VERSION"),
        engine: dto::EngineVersions {
            event: hekma_engine::EVENT_SCHEMA_VERSION,
            fleet: hekma_engine::FLEET_SCHEMA_VERSION,
            usage: hekma_engine::USAGE_SCHEMA_VERSION,
            budget: hekma_engine::BUDGET_SCHEMA_VERSION,
            log: hekma_engine::LOG_SCHEMA_VERSION,
            run: hekma_engine::RUN_EVENT_SCHEMA_VERSION,
        },
        log_capture: log_capture.as_str(),
        features: &super::insight::FEATURES,
    })
}

/// `GET /v0/fleet` — the Fleet listing document, the engine's OWN versioned
/// shape (`FleetListing::new` stamps the schema version and computes the
/// fleet-wide totals from the same rows).
pub(crate) async fn fleet(State(state): State<ApiState>) -> ApiResult<Json<FleetListing>> {
    let entries = state.engine.fleet().await?;
    Ok(Json(FleetListing::new(entries)))
}

/// `GET /v0/instances/{name}` — the single-instance Fleet read (`kt agent
/// show --json`'s shape).
pub(crate) async fn show(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::ShowDocument>> {
    let entry = state.engine.fleet_entry(&name).await?;
    Ok(Json(dto::ShowDocument {
        schema_version: hekma_engine::FLEET_SCHEMA_VERSION,
        instance: entry,
        still_parked: None,
        config_warnings: None,
        run_id: None,
        acp_session_id: None,
    }))
}

/// `GET /v0/instances/{name}/status` — the runtime status read.
pub(crate) async fn status(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::StatusDocument>> {
    let status = state.engine.instance_status(&name).await?;
    let live_capture = state.engine.has_live_capture(&name).await;
    Ok(Json(dto::StatusDocument {
        // ONE schema-version discipline for the whole 0.x API (review item
        // 11) — the status family carries the API-level stamp, no separate
        // counter.
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        status: status.into(),
        live_capture: Some(live_capture),
    }))
}

/// Reject any unknown query parameter name in `raw` with a versioned JSON
/// `400 unknown-query-param` envelope (Phase 4B / PR 4.5).
pub(crate) fn reject_unknown_query_params(raw: Option<&str>, allowed: &[&str]) -> ApiResult<()> {
    let Some(raw) = raw else {
        return Ok(());
    };
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let key = pair.split_once('=').map_or(pair, |(k, _)| k);
        if !key.is_empty() && !allowed.contains(&key) {
            return Err(ApiError::invalid_query_param(
                "unknown-query-param",
                format!(
                    "unknown query parameter `{key}` (allowed: {})",
                    allowed.join(", ")
                ),
            ));
        }
    }
    Ok(())
}

/// Intersect an optional caller `Selector` with a scoped bearer token's
/// mandatory label scope (`--scoped-bearer-secret`, Phase 4B / PR 4.5).
/// Conflicting values for a scoped key return `403 forbidden`.
pub(crate) fn enforce_scoped_selector(
    caller: Option<hekma_engine::Selector>,
    scope: Option<&hekma_engine::Selector>,
) -> ApiResult<Option<hekma_engine::Selector>> {
    let Some(scope) = scope else {
        return Ok(caller);
    };
    let mut terms: std::collections::BTreeMap<String, String> = scope
        .terms()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if let Some(caller_sel) = caller {
        for (k, v) in caller_sel.terms() {
            if let Some(bound) = terms.get(k) {
                if bound != v {
                    return Err(ApiError::forbidden());
                }
            } else {
                terms.insert(k.clone(), v.clone());
            }
        }
    }
    let expr = terms
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(",");
    let combined = expr.parse::<hekma_engine::Selector>().map_err(|err| {
        ApiError::invalid_query_param("invalid-selector", format!("selector: {err}"))
    })?;
    Ok(Some(combined))
}

/// `GET /healthz` — lightweight liveness probe (Phase 4B / PR 4.5, Ruling A4).
/// Returns `200 {"status":"ok"}` while healthy, or `503` if the engine entered
/// a fatal state.
pub(crate) async fn healthz(State(state): State<ApiState>) -> Response {
    if let Some(reason) = state.engine.fatal_health().borrow().clone() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "unhealthy",
                "reason": reason,
            })),
        )
            .into_response();
    }
    (StatusCode::OK, Json(serde_json::json!({ "status": "ok" }))).into_response()
}

/// `GET /readyz` — readiness probe verifying the SQLite store is responsive
/// and the engine has not tripped a fatal state (Phase 4B / PR 4.5, Ruling A4).
pub(crate) async fn readyz(State(state): State<ApiState>) -> Response {
    if let Some(reason) = state.engine.fatal_health().borrow().clone() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "reason": reason,
            })),
        )
            .into_response();
    }
    match state.engine.policies().await {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({ "status": "ready" })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "reason": err.to_string(),
            })),
        )
            .into_response(),
    }
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct InstanceLogsQuery {
    pub tail: Option<String>,
}

/// `GET /v0/instances/{name}/logs?tail=N` — bounded agent log tail over HTTP
/// for `hekma top --host` and remote operators (Phase 4B / PR 4.5). Respects
/// `log_capture != Off` and never exposes secrets.
pub(crate) async fn instance_logs(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    RawQuery(raw_query): RawQuery,
    Query(query): Query<InstanceLogsQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    reject_unknown_query_params(raw_query.as_deref(), &["tail"])?;
    hekma_engine::InstanceName::new(&name)
        .map_err(|err| ApiError::new(super::error::ApiErrorKind::InvalidName, err.to_string()))?;
    if state.log_capture == hekma_engine::LogCaptureMode::Off {
        return Err(ApiError::new(
            super::error::ApiErrorKind::Conflict,
            "agent log capture is disabled (--log-capture off)",
        )
        .with_code("log-capture-off"));
    }
    let tail = match query.tail.as_deref() {
        None => 200,
        Some(raw) => raw
            .parse::<usize>()
            .map_err(|_| {
                ApiError::invalid_query_param(
                    "invalid-tail",
                    format!("tail `{raw}` must be a positive integer"),
                )
            })?
            .clamp(1, 2000),
    };
    let (lines, total_bytes) = state.engine.read_agent_log(&name).await?;
    let total_lines = lines.len();
    let skip = total_lines.saturating_sub(tail);
    let kept: Vec<hekma_engine::LogLine> = lines.into_iter().skip(skip).collect();
    Ok(Json(serde_json::json!({
        "schema_version": dto::CONTROL_API_SCHEMA_VERSION,
        "instance": name,
        "lines": kept,
        "truncated": skip > 0,
        "total_bytes": total_bytes,
    })))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ApplyRequest {
    pub toml: String,
    #[serde(default)]
    pub dry_run: bool,
}

/// `POST /v0/apply` — idempotently reconcile a declarative `hekma.toml`
/// document against this host's Engine (Phase 4B / PR 4.4, Operator only).
pub(crate) async fn apply_declarative_route(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    ApiJson(req): ApiJson<ApplyRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if !matches!(authority, super::auth::Authority::Operator) {
        return Err(ApiError::forbidden());
    }
    let cfg = crate::declarative::DeclarativeConfig::parse_toml(&req.toml)
        .map_err(ApiError::invalid_body)?;
    let report = crate::declarative::apply_declarative(&state.engine, &cfg, req.dry_run)
        .await
        .map_err(|msg| ApiError::new(super::error::ApiErrorKind::Conflict, msg))?;
    Ok(Json(serde_json::json!({
        "schema_version": dto::CONTROL_API_SCHEMA_VERSION,
        "dry_run": report.dry_run,
        "actions": report.actions,
    })))
}

/// `GET /v0/instances/{name}/capabilities` — the effective Capability
/// Declaration projected onto the current OS.
pub(crate) async fn capabilities(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::CapabilitiesDocument>> {
    let capabilities = state.engine.effective_capabilities(&name).await?;
    Ok(Json(dto::CapabilitiesDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        capabilities,
    }))
}

/// `GET /v0/instances/{name}/config` — the effective config, the CLI
/// `config get --json` document (masked values; no reveal path exists here).
pub(crate) async fn config_get(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::ConfigDocument>> {
    let effective = state
        .engine
        .effective_config(&name, ConfigLayer::empty())
        .await?;
    Ok(Json(dto::ConfigDocument {
        schema_version: dto::CONFIG_GET_SCHEMA_VERSION,
        entries: render_leaves(&effective),
    }))
}

/// `POST /v0/instances/{name}/config/revealed` (story 22-2) — record that
/// the instance's custodied provider key is about to be revealed: one
/// `secret_revealed` event naming the secret, committed and published
/// before the answer. `hekma agent config get --reveal` calls it before it
/// prints a custodied key, and prints nothing when it fails. Operator
/// bearer only (the Operator route family).
pub(crate) async fn config_revealed(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::RevealedDocument>> {
    let event = state.engine.note_secret_revealed(&name).await?;
    Ok(Json(dto::RevealedDocument {
        schema_version: hekma_engine::SECRET_REVEALED_SCHEMA_VERSION,
        secrets: event.map(|event| event.secrets).unwrap_or_default(),
    }))
}

/// `PUT /v0/instances/{name}/config` — one key write, acknowledged with the
/// post-write read-back PLUS the engine's zero-or-more WARN-ONLY steering
/// warnings (AI-18: they ride the body — the host's stderr is not the
/// client's). The WRITE is serialized per host through
/// [`ApiState::config_write`](super::ApiState) — the lock is held across the
/// engine write AND its read-back, so a concurrent PUT can never interleave
/// between them and every response's read-back reflects the value ITS
/// request wrote (review item 8). Reads (`GET`) stay lock-free snapshots.
pub(crate) async fn config_put(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(request): ApiJson<dto::ConfigPutRequest>,
) -> ApiResult<Json<dto::ConfigPutDocument>> {
    // Serialize write+read-back per host (see the doc comment).
    let _write_guard = state.config_write.lock().await;
    let warnings = state
        .engine
        .set_config(&name, &request.key, &request.value)
        .await?;
    // The read-back is the acknowledgment's payload: the config the instance
    // ACTUALLY has after the write (a put that silently returned nothing
    // would leave the client guessing what won).
    let effective = state
        .engine
        .effective_config(&name, ConfigLayer::empty())
        .await?;
    Ok(Json(dto::ConfigPutDocument {
        schema_version: dto::CONFIG_GET_SCHEMA_VERSION,
        entries: render_leaves(&effective),
        warnings,
    }))
}

#[derive(Deserialize, Default)]
pub(crate) struct ApprovalsQuery {
    pub instance: Option<String>,
}

/// `GET /v0/approvals` — list pending interactive ACP permission approvals.
pub(crate) async fn approvals_list(
    State(state): State<ApiState>,
    Query(query): Query<ApprovalsQuery>,
) -> Json<dto::ApprovalsDocument> {
    let approvals = state
        .engine
        .list_pending_approvals(query.instance.as_deref())
        .await;
    Json(dto::ApprovalsDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        approvals,
    })
}

/// `POST /v0/approvals/{id}/decide` — resolve one pending interactive ACP
/// permission approval (`decision`: `"allow"` or `"deny"`, optional `always`).
pub(crate) async fn approval_decide(
    State(state): State<ApiState>,
    Path(id): Path<String>,
    ApiJson(request): ApiJson<dto::ApprovalDecideRequest>,
) -> ApiResult<Json<dto::ApprovalDecideDocument>> {
    let allow = match request.decision.trim().to_ascii_lowercase().as_str() {
        "allow" => true,
        "deny" => false,
        other => {
            return Err(ApiError::new(
                super::error::ApiErrorKind::InvalidBody,
                format!("decision must be 'allow' or 'deny', got '{other}'"),
            ));
        }
    };
    let result = state
        .engine
        .decide_approval(&id, allow, request.always)
        .await?;
    Ok(Json(dto::ApprovalDecideDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        id: result.id,
        instance: result.instance,
        decision: result.decision,
        option_id: result.option_id,
    }))
}

/// Render the effective config into the CLI-mirroring leaf list (the ONE
/// display path — masked secrets — and the winning layer tag, read from the
/// engine, never re-derived; the exact `config_json` projection of
/// `crates/hekma/src/cli/agent.rs`).
fn render_leaves(effective: &hekma_engine::EffectiveConfig) -> Vec<dto::ConfigLeaf> {
    effective
        .iter()
        .map(|(key, resolved)| dto::ConfigLeaf {
            key: key.clone(),
            value: resolved.display(),
            source: resolved.source.as_str().to_string(),
            unvalidated: effective.is_unvalidated(key),
        })
        .collect()
}

/// `POST /v0/instances` — register a new instance from exactly one adapter
/// source. `201` ALWAYS on a committed registration, with the `Location:
/// /v0/instances/{name}` header (review item 13): the Fleet-row read-back is
/// the courtesy payload, but if a concurrent removal wins the race between
/// the commit and the read-back, the committed truth still answers `201`
/// (with an empty body — the client `GET`s the `Location`) rather than a
/// self-contradicting `404` for a request that SUCCEEDED.
pub(crate) async fn register(
    State(state): State<ApiState>,
    ApiJson(request): ApiJson<dto::RegisterRequest>,
) -> ApiResult<Response> {
    // Exactly-one-of, enforced HERE (the body shape's rule): both sources is
    // an ambiguous invocation, neither is no source — both 400s naming the
    // rule, the body-level mirror of the CLI's mutually-exclusive flags.
    let reference = match (request.kind.as_deref(), request.manifest.as_deref()) {
        (Some(_), Some(_)) => {
            return Err(ApiError::invalid_body(
                "exactly one adapter source is required: pass \"kind\" (a native kind) \
                 or \"manifest\" (an adapter.toml path), never both",
            ));
        }
        (None, None) => {
            return Err(ApiError::invalid_body(
                "exactly one adapter source is required: pass \"kind\" (a native kind) \
                 or \"manifest\" (an adapter.toml path)",
            ));
        }
        (Some(kind), None) => AdapterRef::Native(kind.to_string()),
        (None, Some(manifest)) => {
            // A RELATIVE manifest path would resolve against the HOST
            // process's working directory — an invisible dependency the API
            // contract does not define (review item 7): the request is
            // refused, naming the rule, instead of resolving by accident.
            if !std::path::Path::new(manifest).is_absolute() {
                return Err(ApiError::invalid_body(format!(
                    "manifest must be an ABSOLUTE path (a relative path would resolve \
                     against the host's working directory, which the API contract does \
                     not define): {manifest}"
                )));
            }
            AdapterRef::Manifest(std::path::PathBuf::from(manifest))
        }
    };
    let sent_config = request.config.is_some();
    let entries: Vec<(String, String)> = request
        .config
        .unwrap_or_default()
        .into_iter()
        .map(|entry| (entry.key, entry.value))
        .collect();
    let (_, warnings) = state
        .engine
        .register_with_config(&request.name, &reference, &entries)
        .await?;
    // The acknowledgment a client needs to know the entries were applied (a
    // host that does not know `config` ignores it and answers without this).
    let config_warnings = sent_config.then_some(warnings);
    // The registration COMMITTED — `201` is now the committed truth, whatever
    // the read-back says (review item 13).
    let location = format!("/v0/instances/{}", request.name);
    match state.engine.fleet_entry(&request.name).await {
        Ok(entry) => Ok((
            StatusCode::CREATED,
            [(header::LOCATION, location)],
            Json(dto::ShowDocument {
                schema_version: hekma_engine::FLEET_SCHEMA_VERSION,
                instance: entry,
                still_parked: None,
                config_warnings,
                run_id: None,
                acp_session_id: None,
            }),
        )
            .into_response()),
        Err(RegistryError::NotFound { .. }) => {
            // The race window: removed between the commit and this read. The
            // 201 + `Location` stand; the body is empty (nothing to show —
            // the client resolves the truth at the `Location`).
            Ok((StatusCode::CREATED, [(header::LOCATION, location)]).into_response())
        }
        Err(err) => Err(ApiError::from(err)),
    }
}

/// The `DELETE /v0/instances/{name}` query (story 21-4): RAW strings parsed
/// in [`remove`] so every malformed value stays inside the versioned
/// envelope (the export `limit` discipline).
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RemoveQuery {
    /// `retain` (the default — the Agent Home stays on disk) or `delete`.
    pub disposition: Option<String>,
    /// `true` removes even a running instance (the CLI's `--force`).
    pub force: Option<String>,
}

/// `DELETE /v0/instances/{name}?disposition=&force=` — remove the instance
/// from the Fleet. The default retains its Agent Home (the CLI `remove`
/// default); `disposition=delete` deletes it too. DELETE of a RUNNING
/// instance without `force=true` is a 409 naming the stop-first remediation.
pub(crate) async fn remove(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    Query(query): Query<RemoveQuery>,
) -> ApiResult<StatusCode> {
    let disposition = match query.disposition.as_deref() {
        None | Some("retain") => RemoveDisposition::Retain,
        Some("delete") => RemoveDisposition::Delete,
        Some(other) => {
            return Err(ApiError::invalid_body(format!(
                "the disposition query parameter must be \"retain\" or \"delete\": {other}"
            )))
        }
    };
    let force = match query.force.as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        Some(other) => {
            return Err(ApiError::invalid_body(format!(
                "the force query parameter must be \"true\" or \"false\": {other}"
            )))
        }
    };
    state.engine.remove(&name, disposition, force).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Control-route bodies are JSON OBJECTS (`{"detach":true}`,
/// `{"window_secs":30}`, `{"timeout_ms":1500}`) — but serde's derive also
/// accepts each DTO's bare SEQUENCE form (`[true]`, `[30]`, and `[1500]`
/// all deserialize into the request structs), which would let an array
/// silently act with position semantics. Parse to `Value` and refuse the
/// non-object shapes BEFORE the typed read — the same shape the refusal
/// message has always named.
fn object_body<T: serde::de::DeserializeOwned>(body: &[u8], expected: &str) -> Result<T, ApiError> {
    // Shape-check through `Value` (refuses the sequence forms serde's derive
    // would otherwise accept), then deserialize the typed struct from the
    // ORIGINAL bytes: the derived field visitor still rejects duplicate keys
    // ("duplicate field `timeout_ms`"), which a `Value` re-read would
    // silently collapse — last one wins. The body is tiny, so the second
    // parse of the same bytes costs almost nothing.
    let value: serde_json::Value = serde_json::from_slice(body)
        .map_err(|err| ApiError::invalid_body(format!("{expected}: {err}")))?;
    if !value.is_object() {
        return Err(ApiError::invalid_body(expected.to_string()));
    }
    serde_json::from_slice(body).map_err(|err| ApiError::invalid_body(format!("{expected}: {err}")))
}

/// `POST /v0/instances/{name}/start` — the lifecycle verbs, each acknowledged
/// with the post-transition Fleet-row read-back (the state the instance
/// ACTUALLY reached, not the state the request hoped for). Story 21-4: the
/// optional body `{"detach": true}` is the engine's detached start (the
/// handle is disarmed at spawn, so the agent also survives this host's crash
/// or kill);
/// an absent body is a supervised start. A PRESENT body must parse — and
/// must be the OBJECT shape (a bare array is refused even where serde's
/// derive could read it).
pub(crate) async fn start(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult<Json<dto::ShowDocument>> {
    let request = if body.is_empty() {
        dto::StartRequest::default()
    } else {
        object_body(
            &body,
            "the start body must be a JSON object like {\"detach\":true}, or no \
             body at all for a supervised start",
        )?
    };
    if request.detach {
        state.engine.start_detached(&name).await?;
    } else {
        state.engine.start(&name).await?;
    }
    let Json(mut document) = read_back_show(&state, &name).await?;
    document.run_id = state
        .engine
        .instance_run(&name)
        .await
        .ok()
        .map(|run| run.record.run_id.as_str().to_string());
    document.acp_session_id = state.engine.acp_session_id(&name).await.ok().flatten();
    Ok(Json(document))
}

/// `POST /v0/instances/{name}/send` (story 21-4) — deliver text to the
/// running agent's native input channel (`send_input`). `204` on delivery;
/// the host holds the pipe of every agent it started, so a send reaches an
/// agent another CLI command started.
pub(crate) async fn send(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(request): ApiJson<dto::SendRequest>,
) -> ApiResult<StatusCode> {
    state.engine.send_input(&name, &request.text).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /v0/instances/{name}/memory` (story 21-4) — attach a Memory Backing
/// (`{"kind":"filesystem"|"native"}`), answered with the managed directory
/// and the attachment read back. The attach is the committed truth: a
/// read-back failure after it still answers `200`, naming the failure in
/// `readback_error` (the backing REMAINS attached).
pub(crate) async fn memory_put(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(request): ApiJson<dto::MemoryPutRequest>,
) -> ApiResult<Json<dto::MemoryDocument>> {
    let kind = hekma_engine::MemoryBackingKind::from_wire(&request.kind).ok_or_else(|| {
        ApiError::invalid_body(format!(
            "unknown Memory Backing kind {:?}: this release accepts \"filesystem\" or \
             \"native\"",
            request.kind
        ))
    })?;
    let dir = state.engine.attach_memory(&name, kind).await?;
    let dir = dir.to_string_lossy().into_owned();
    // The attach committed; the read-back fills the attachment fields, or
    // names why it could not (the backing stays attached either way).
    let (status, readback_error) = match state.engine.memory_status(&name).await {
        Ok(Some(status)) => (Some(status), None),
        Ok(None) => (
            None,
            Some("the engine reports no attachment after the attach".to_string()),
        ),
        Err(err) => (None, Some(err.to_string())),
    };
    let document = dto::MemoryDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        instance: name,
        dir,
        kind: status.as_ref().map(|s| s.kind.as_str().to_string()),
        guarantee: status.as_ref().map(|s| s.guarantee.as_str().to_string()),
        declared: status.as_ref().map(|s| s.declared),
        readback_error,
    };
    Ok(Json(document))
}

/// `DELETE /v0/instances/{name}/memory` (story 21-4) — detach the Memory
/// Backing (metadata only: the managed directory stays on disk). `204`.
pub(crate) async fn memory_delete(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<StatusCode> {
    state.engine.detach_memory(&name).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /v0/instances/{name}/restart-policy` (story 21-4) — set the Restart
/// Policy (`{"policy":"never"|"on-failure"}`), acknowledged with the runtime
/// status read back (the policy it now carries).
pub(crate) async fn restart_policy_put(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(request): ApiJson<dto::RestartPolicyRequest>,
) -> ApiResult<Json<dto::StatusDocument>> {
    let policy = hekma_engine::RestartPolicy::from_wire(&request.policy).ok_or_else(|| {
        ApiError::invalid_body(format!(
            "unknown Restart Policy {:?}: this release accepts \"never\" or \"on-failure\"",
            request.policy
        ))
    })?;
    state.engine.set_restart_policy(&name, policy).await?;
    let status = state.engine.instance_status(&name).await?;
    Ok(Json(dto::StatusDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        status: status.into(),
        live_capture: None,
    }))
}

/// `POST /v0/instances/{name}/pause`.
pub(crate) async fn pause(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::ShowDocument>> {
    state.engine.pause(&name).await?;
    read_back_show(&state, &name).await
}

/// `POST /v0/instances/{name}/resume`.
pub(crate) async fn resume(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::ShowDocument>> {
    if let Err(refusal) = state.engine.resume(&name).await {
        // A running agent has nothing to resume; say so when a budget
        // `pause` still parks its calls, and what lifts them.
        let parked = state
            .engine
            .parked_when_resume_refused(&name, &refusal)
            .await;
        return Err(ApiError::from(refusal).with_still_parked(parked));
    }
    let Json(mut document) = read_back_show(&state, &name).await?;
    document.still_parked = state.engine.parked_after_resume(&name).await;
    Ok(Json(document))
}

/// `POST /v0/instances/{name}/stop` — the optional `window_secs` body bounds
/// the graceful ladder (the SAME `Engine::stop` call the host's SIGTERM
/// drain uses). A body that is PRESENT must parse — a malformed body is an
/// envelope `400`, never a silent "no body" (review item 10: silently
/// treating garbage as the engine default would hide the client's mistake
/// behind a stop that LOOKS fine). Only a truly ABSENT body (zero bytes)
/// selects the engine's default window.
pub(crate) async fn stop(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult<Json<dto::ShowDocument>> {
    let window = if body.is_empty() {
        // Absent body → the engine default.
        None
    } else {
        let request: dto::StopRequest = object_body(
            &body,
            "the stop body must be a JSON object like {\"window_secs\":30}, \
             or no body at all for the engine's default window",
        )?;
        match request.window_secs {
            // `{}` / `{"window_secs":null}` → the default too.
            None => None,
            Some(secs) => {
                // The same bounds the `--stop-window` flag enforces (an
                // out-of-bounds window is a rejected REQUEST, not a
                // zero-second "graceful" kill).
                if !(crate::MIN_STOP_WINDOW_SECS..=crate::MAX_STOP_WINDOW_SECS).contains(&secs) {
                    return Err(ApiError::invalid_body(format!(
                        "window_secs must be a whole number of seconds from {} to {}",
                        crate::MIN_STOP_WINDOW_SECS,
                        crate::MAX_STOP_WINDOW_SECS
                    )));
                }
                Some(Duration::from_secs(secs))
            }
        }
    };
    state.engine.stop(&name, window).await?;
    read_back_show(&state, &name).await
}

/// `POST /v0/instances/{name}/drain` (story 18-4) — the DRAIN composite:
/// pause via the adapter's declared `[lifecycle.pause]` COMMAND (cooperative,
/// no signal), wait — bounded — for the declared idle signal, then stop. The
/// optional `timeout_ms` body overrides the manifest tier (the three-tier
/// rule); out-of-bounds (zero, or past the 600_000 ceiling) is a rejected
/// REQUEST (400), the same shape as `stop`'s `window_secs` — never a
/// zero-millisecond "drain". BOTH outcomes are a `200` with the outcome
/// carried honestly in the body (`completed: false` = the bound burned
/// first; the stop still happened).
pub(crate) async fn drain(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    body: Bytes,
) -> ApiResult<Json<dto::DrainDocument>> {
    let bound = if body.is_empty() {
        // Absent body → the manifest tier (then the engine default).
        None
    } else {
        let request: dto::DrainRequest = object_body(
            &body,
            "the drain body must be a JSON object like {\"timeout_ms\":1500}, \
             or no body at all for the manifest tier",
        )?;
        match request.timeout_ms {
            // `{}` / `{"timeout_ms":null}` → the manifest tier too.
            None => None,
            Some(ms) => {
                // The same 1..=600_000 ceiling the adapter contract pins for
                // the manifest tier (an out-of-bounds bound is a rejected
                // REQUEST, not a zero-timeout drain).
                if ms == 0 || ms > 600_000 {
                    return Err(ApiError::invalid_body(
                        "timeout_ms must be a whole number of milliseconds from 1 to 600000"
                            .to_string(),
                    ));
                }
                Some(Duration::from_millis(ms))
            }
        }
    };
    let report = state.engine.drain(&name, bound).await?;
    let entry = state.engine.fleet_entry(&name).await?;
    Ok(Json(dto::DrainDocument {
        schema_version: hekma_engine::FLEET_SCHEMA_VERSION,
        instance: entry,
        completed: report.outcome.completed,
        waited_ms: report.outcome.waited_ms,
    }))
}

/// The post-mutation read-back (`fleet_entry` → the show document): one
/// keyed O(1) read after a COMMITTED mutation. A read-back failure after the
/// engine already committed is an honest `500` (never a fabricated success
/// body) — the mutation itself stands, the acknowledgment failed.
async fn read_back_show(state: &ApiState, name: &str) -> ApiResult<Json<dto::ShowDocument>> {
    let entry = state.engine.fleet_entry(name).await?;
    Ok(Json(dto::ShowDocument {
        schema_version: hekma_engine::FLEET_SCHEMA_VERSION,
        instance: entry,
        still_parked: None,
        config_warnings: None,
        run_id: None,
        acp_session_id: None,
    }))
}

/// The `?cursor=` query parameter: a JSON-encoded
/// [`ResyncCursor`](hekma_engine::ResyncCursor) (`{"transitions":n,
/// "breaches":n,"usage":n}`); absent means [`ResyncCursor::START`] (the full
/// backfill — the crash-window heal's entry point).
#[derive(Debug, Default, Deserialize)]
pub(crate) struct EventsQuery {
    /// The JSON-encoded per-family consume position.
    pub cursor: Option<String>,
}

/// `GET /v0/instances/{name}/events?cursor=` — the committed-truth pull:
/// `resync_events` verbatim (family-major events, the lossless next cursor,
/// `torn_tail_skipped` surfaced). A cursor past a family's committed count
/// is a typed 409 (`cursor_invalid`) — NEVER a clamp (the engine's guard,
/// mapped in [`super::error`]).
pub(crate) async fn events_pull(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    Query(query): Query<EventsQuery>,
) -> ApiResult<Json<hekma_engine::ResyncBatch>> {
    let cursor = match query.cursor.as_deref() {
        None => ResyncCursor::START,
        Some(text) => serde_json::from_str(text).map_err(|err| {
            ApiError::invalid_body(format!(
                "the cursor query parameter must be a JSON-encoded resync cursor \
                 ({{\"transitions\":n,\"breaches\":n,\"usage\":n}}): {err}"
            ))
        })?,
    };
    let batch = state.engine.resync_events(&name, cursor).await?;
    Ok(Json(batch))
}

/// The `?cursor=`/`?limit=` query parameters of the export pull (story
/// 17-4). `cursor` is a JSON-encoded [`OutboxCursor`](hekma_engine::OutboxCursor)
/// (`{"seq":n}`); ABSENT means "resume from the durable ACK cursor" — the
/// common give-me-whats-new pull (NOT `OutboxCursor::START`, which would
/// re-deliver the whole retained journal; a from-zero backfill is explicit:
/// `?cursor={"seq":0}`). `limit` bounds the batch (`None` = the engine's
/// default max). It is a RAW STRING parsed in [`export_pull`] (review
/// finding 16): a typed `Option<u32>` would let axum's `Query` extractor
/// reject a non-numeric or oversized value OUTSIDE the versioned envelope
/// (a plain-text rejection, not a `400` error document) — manual parsing
/// keeps EVERY query-parameter failure inside the envelope.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct ExportQuery {
    /// The JSON-encoded export resume cursor.
    pub cursor: Option<String>,
    /// The batch-size bound (raw — parsed in [`export_pull`]).
    pub limit: Option<String>,
}

/// `GET /v0/export?cursor=&limit=` — the outbox pull (story 17-4): ONE
/// bounded batch of committed events in ONE global order (journal order ==
/// commit order), the engine's `export_events` verbatim. A cursor below the
/// journal's retained floor or past its committed tail is a typed 409
/// (`cursor_invalid`) — the engine's guard, mapped in [`super::error`] by
/// the stable refusal sentences.
pub(crate) async fn export_pull(
    State(state): State<ApiState>,
    Query(query): Query<ExportQuery>,
) -> ApiResult<Json<dto::ExportBody>> {
    let cursor = match query.cursor.as_deref() {
        None => None,
        Some(text) => Some(serde_json::from_str(text).map_err(|err| {
            ApiError::invalid_body(format!(
                "the cursor query parameter must be a JSON-encoded export cursor \
                 ({{\"seq\":n}}): {err}"
            ))
        })?),
    };
    // Review finding 16: the limit is parsed INSIDE the handler so every
    // failure is a versioned `400` envelope — never axum's plain-text
    // extractor rejection. `0` is refused outright: a zero batch is
    // meaningless, and silently delivering the default batch would lie
    // about the request (the ABSENT parameter, not `0`, means "default").
    let max = match query.limit.as_deref() {
        None => 0u32,
        Some(text) => match text.parse::<u32>() {
            Ok(0) => {
                return Err(ApiError::invalid_body(
                    "the limit query parameter must be >= 1 (omit it for the engine's \
                     default batch size)"
                        .to_string(),
                ))
            }
            Ok(n) => n,
            Err(err) => {
                return Err(ApiError::invalid_body(format!(
                    "the limit query parameter must be a positive whole number (u32): \
                     {err}"
                )))
            }
        },
    };
    let batch = state.engine.export_events(cursor, max).await?;
    Ok(Json(batch))
}

/// `POST /v0/export/ack` — advance the durable export ack cursor (story
/// 17-4): everything with `seq <= ack` is consumed and compaction-eligible.
/// Monotonic (`max(current, given)`); the response returns the cursor AS
/// PERSISTED so a re-ack reads back its own idempotence. An ack past the
/// journal's committed tail is a typed 409 (`cursor_invalid`).
pub(crate) async fn export_ack(
    State(state): State<ApiState>,
    body: axum::Json<dto::ExportAckRequest>,
) -> ApiResult<Json<dto::ExportAckDocument>> {
    let persisted = state.engine.ack_export(body.seq).await?;
    Ok(Json(dto::ExportAckDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        seq: persisted,
    }))
}

/// The `?selector=&view=&limit=&cursor=` query of the Run listing (story
/// 21-5). RAW strings parsed in [`runs_list`] (the export `limit`
/// discipline): every malformed value stays inside the versioned envelope.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RunsListQuery {
    /// `key=value[,key=value…]` — bound and caller labels alike.
    pub selector: Option<String>,
    /// `exceptions` (the default) or `all`.
    pub view: Option<String>,
    /// The page size (raw — parsed in [`runs_list`]; `0` = the maximum).
    pub limit: Option<String>,
    /// The cursor the previous page printed.
    pub cursor: Option<String>,
    /// `verbs,rate,latched` (since 0.13.0): per-Run keys added to each
    /// item; absent, the document is byte-identical to `hekma ps --json`.
    pub include: Option<String>,
}

/// `GET /v0/runs?selector=&view=&limit=&cursor=` — the Run listing (story
/// 21-5, PRD FR-50): the engine's own document, byte-shape-equal to
/// `hekma ps --json`. Operator bearer (the auth layer); a malformed
/// Selector, limit or view is a `400` with its own machine code, a cursor
/// that is not the codec's form a `400 invalid-cursor` (the engine's typed
/// refusal), everything else the engine's mapped error.
pub(crate) async fn runs_list(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    RawQuery(raw_query): RawQuery,
    Query(query): Query<RunsListQuery>,
) -> ApiResult<Response> {
    reject_unknown_query_params(
        raw_query.as_deref(),
        &["selector", "view", "limit", "cursor", "include"],
    )?;
    let includes = super::insight::parse_includes(query.include.as_deref())?;
    let view = match &query.view {
        None => hekma_engine::ListingView::Exceptions,
        Some(raw) => hekma_engine::ListingView::from_wire(raw).ok_or_else(|| {
            ApiError::invalid_query_param(
                "invalid-view",
                format!("the view query parameter must be \"exceptions\" or \"all\": {raw}"),
            )
        })?,
    };
    let caller_selector = match &query.selector {
        None => None,
        Some(raw) => Some(raw.parse::<hekma_engine::Selector>().map_err(|err| {
            ApiError::invalid_query_param("invalid-selector", format!("selector: {err}"))
        })?),
    };
    let selector = enforce_scoped_selector(caller_selector, authority.label_scope())?;
    // The limit parses INSIDE the handler so every failure is a versioned
    // envelope (never axum's plain-text extractor rejection). Absent, it is
    // the documented default page (50 — `hekma ps`'s default, so the two
    // first pages and cursors agree); `0` takes the maximum; anything above
    // the house page cap clamps to it (the CLI's `--limit` parity — its
    // clamp notes on stderr, this clamps quietly).
    let limit = match &query.limit {
        None => hekma_engine::LISTING_DEFAULT_LIMIT,
        Some(text) => text.parse::<usize>().map_err(|err| {
            ApiError::invalid_query_param(
                "invalid-limit",
                format!("the limit query parameter must be a whole number ≥ 0: {err}"),
            )
        })?,
    };
    let listing = state
        .engine
        .list_runs(hekma_engine::ListRunsQuery {
            view,
            selector: selector.clone(),
            after: query.cursor.clone(),
            limit,
        })
        .await?;
    let document = listing.into_document(view, selector);
    if !includes.any() {
        return Ok(Json(document).into_response());
    }
    let mut value = serde_json::to_value(&document)
        .map_err(|err| ApiError::invalid_body(format!("the listing did not serialize: {err}")))?;
    if let Some(items) = value
        .get_mut("items")
        .and_then(serde_json::Value::as_array_mut)
    {
        super::insight::decorate(&state, items, includes).await?;
    }
    Ok(Json(value).into_response())
}

/// `POST /v0/runs` — open a child Run (story 21-2). `201` + `Location`
/// with the new Run; a retried request carrying the same `external_id`
/// answers `201` with the SAME Run (the open is idempotent by external id).
pub(crate) async fn run_open(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    ApiJson(request): ApiJson<dto::RunOpenRequest>,
) -> ApiResult<Response> {
    let parent = match (request.parent_run_id, request.parent_instance) {
        (Some(run_id), None) => RunParent::Run(hekma_engine::RunId::from_wire(run_id)),
        (None, Some(instance)) => RunParent::Instance(instance),
        _ => {
            return Err(ApiError::invalid_body(
                "exactly one parent is required: pass \"parent_run_id\" (a Run) or \
                 \"parent_instance\" (an Agent Instance's open Run)",
            ))
        }
    };
    let breach_action = request
        .breach_action
        .as_deref()
        .map(str::parse::<BreachAction>)
        .transpose()
        .map_err(|err| ApiError::invalid_body(format!("breach_action: {err}")))?;
    let dollar_per_run_micros = request
        .dollar_cap
        .as_deref()
        .map(hekma_engine::parse_dollars_to_micros)
        .transpose()
        .map_err(|reason| ApiError::invalid_body(format!("dollar_cap: {reason}")))?;
    if let Some(secs) = request.lease_secs {
        if !(15..=3_600).contains(&secs) {
            return Err(ApiError::invalid_body(format!(
                "lease_secs must be between 15 and 3600 seconds (got {secs})"
            )));
        }
    }
    let opened = state
        .engine
        .open_child_run_leased_as(
            authority.actor()?,
            ChildRunRequest {
                parent,
                labels: request.labels.into_iter().collect(),
                limits: RunLimits {
                    token_per_run: request.token_budget,
                    dollar_per_run_micros,
                    breach_action,
                    ..RunLimits::default()
                },
                external_id: request.external_id,
                issue_credentials: request.issue_credentials.unwrap_or(true),
            },
            request.lease_secs,
        )
        .await
        .map_err(|err| ApiError::for_authority(&authority, err))?;
    let location = format!("/v0/runs/{}", opened.view.record.run_id);
    let credentials = opened
        .credentials
        .as_ref()
        .map(dto::CredentialsDocument::from);
    let mut response = (
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(dto::RunOpenedDocument {
            schema_version: dto::CONTROL_API_SCHEMA_VERSION,
            run: opened.view,
            credentials,
        }),
    )
        .into_response();
    // A one-time credential must not sit in a cache.
    if opened.credentials.is_some() {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        );
    }
    Ok(response)
}

/// `GET /v0/runs/{id}` — one Run: its row, labels, limits, subtree usage
/// and open children. A `200` always carries a `run` document. A Run
/// compacted past the retention window answers `410 run-compacted` with the
/// kept summary under `compacted_run` in the error body (the summary
/// `hekma run show` prints); an id never stored is `404 run-not-found`, and
/// a store failure reading the summary is the API's usual store error, never
/// a `404`.
pub(crate) async fn run_show(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    Query(query): Query<super::insight::IncludeQuery>,
) -> ApiResult<Response> {
    let includes = super::insight::parse_includes(query.include.as_deref())?;
    match state.engine.run(&run_id).await {
        Ok(view) => {
            if let Some(scope) = authority.label_scope() {
                if !scope.matches(&view.labels, hekma_engine::SelectorScope::BoundOnly) {
                    return Err(ApiError::forbidden());
                }
            }
            let document = dto::RunDocument {
                schema_version: dto::CONTROL_API_SCHEMA_VERSION,
                run: view,
            };
            if !includes.any() {
                return Ok(Json(document).into_response());
            }
            // The decorations sit beside `run`, keyed as in the listing.
            let mut value = serde_json::to_value(&document).map_err(|err| {
                ApiError::invalid_body(format!("the Run did not serialize: {err}"))
            })?;
            let mut holder = [serde_json::json!({ "run_id": run_id })];
            super::insight::decorate(&state, &mut holder, includes).await?;
            if let (Some(target), Some(extra)) = (value.as_object_mut(), holder[0].as_object()) {
                for (key, entry) in extra.iter().filter(|(key, _)| *key != "run_id") {
                    target.insert(key.clone(), entry.clone());
                }
            }
            Ok(Json(value).into_response())
        }
        Err(not_found @ hekma_engine::RunError::NotFound { .. }) => {
            match state.engine.compacted_run(&run_id).await {
                Ok(Some(compacted)) => Err(ApiError::run_compacted(&run_id, &compacted)),
                Ok(None) => Err(not_found.into()),
                Err(err) => Err(hekma_engine::RunError::Store(err).into()),
            }
        }
        Err(err) => Err(err.into()),
    }
}

/// `POST /v0/runs/{id}/reconciliation` (story 19-5, Operator bearer only)
/// — submit the Run's confirmed usage. Answers the stored submission and
/// whether it was a replay of one already stored.
pub(crate) async fn run_reconcile(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
    ApiJson(request): ApiJson<dto::ReconcileBody>,
) -> ApiResult<Json<dto::ReconcileDocument>> {
    let source = match request.source.as_deref() {
        None => hekma_engine::ReconcileSource::Host,
        Some(raw) => hekma_engine::ReconcileSource::from_wire(raw).ok_or_else(|| {
            ApiError::from(hekma_engine::RunError::Invalid {
                field: "source".to_string(),
                reason: format!("`{raw}` is not a source (provider or host)"),
            })
        })?,
    };
    let outcome = state
        .engine
        .reconcile_run(
            &run_id,
            hekma_engine::ReconcileRequest {
                reference: request.reference,
                source,
                input_tokens: request.input_tokens,
                output_tokens: request.output_tokens,
                cached_tokens: request.cached_tokens,
                cost_micros: request.cost_micros.map(hekma_engine::Micros),
                note: request.note,
            },
            hekma_engine::RunActor::Operator,
        )
        .await?;
    Ok(Json(dto::ReconcileDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        reconciliation: outcome.reconciliation,
        replayed: outcome.replayed,
    }))
}

/// `GET /v0/runs/{id}/reconciliation` (story 19-5, Operator bearer only)
/// — every submission for the Run, newest first.
pub(crate) async fn run_reconciliations(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<dto::ReconciliationsDocument>> {
    let reconciliations = state.engine.run_reconciliations(&run_id).await?;
    Ok(Json(dto::ReconciliationsDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        reconciliations,
    }))
}

/// The `?run=&token_id=&outcome=&disposition=&status_class=&model=&depth=&
/// binding=&from=&to=&view=&limit=&cursor=` query of the calls listing (the
/// per-call read surface). RAW strings parsed in [`calls_list`] so every
/// malformed value stays inside the versioned envelope; the engine
/// validates the cursor, the run filter, the window and the closed-list
/// filters (one validation site for the API, the CLI and embedders).
#[derive(Debug, Default, Deserialize)]
pub(crate) struct CallsListQuery {
    pub run: Option<String>,
    pub token_id: Option<String>,
    pub outcome: Option<String>,
    pub disposition: Option<String>,
    pub status_class: Option<String>,
    pub model: Option<String>,
    pub depth: Option<String>,
    pub binding: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    /// `all` (the default) or `problems`.
    pub view: Option<String>,
    /// The page size (raw — parsed in [`calls_list`]; `0` = the maximum).
    pub limit: Option<String>,
    /// The cursor the previous page printed.
    pub cursor: Option<String>,
}

/// `GET /v0/calls` — the per-call records listing: the engine's own
/// document, byte-shape-equal to `hekma calls list --json`. Operator
/// bearer (the auth layer — the calls routes sit in the Operator family,
/// and every other credential class answers `403 forbidden`). A `view`
/// that is neither `all` nor `problems` is a `400 invalid-view`; a limit
/// that is not a whole number is a `400 invalid-limit`; everything else
/// the engine refuses carries its own machine code.
pub(crate) async fn calls_list(
    State(state): State<ApiState>,
    Query(query): Query<CallsListQuery>,
) -> ApiResult<Json<hekma_engine::CallListingDocument>> {
    let view = match &query.view {
        None => hekma_engine::CallView::All,
        Some(raw) => hekma_engine::CallView::from_wire(raw).ok_or_else(|| {
            ApiError::invalid_query_param(
                "invalid-view",
                format!("the view query parameter must be \"all\" or \"problems\": {raw}"),
            )
        })?,
    };
    // The limit parses INSIDE the handler so every failure is a versioned
    // envelope (the export `limit` discipline). Absent, the documented
    // default page (50 — the CLI's default, so the two first pages agree);
    // `0` takes the maximum; anything above the house page cap clamps to
    // it quietly (the CLI's `--limit` parity — its clamp notes on stderr).
    let limit = match &query.limit {
        None => hekma_engine::CALLS_DEFAULT_LIMIT,
        Some(text) => text.parse::<usize>().map_err(|err| {
            ApiError::invalid_query_param(
                "invalid-limit",
                format!("the limit query parameter must be a whole number ≥ 0: {err}"),
            )
        })?,
    };
    let query = hekma_engine::CallsQuery {
        run: query.run,
        token_id: query.token_id,
        outcome: query.outcome,
        disposition: query.disposition,
        status_class: query.status_class,
        model: query.model,
        depth: query.depth,
        binding: query.binding,
        from: query.from.map(restore_plus_zone),
        to: query.to.map(restore_plus_zone),
        view,
        after: query.cursor,
        limit,
    };
    let filters = query.echoed_filters();
    let listing = state.engine.list_calls(query).await?;
    Ok(Json(listing.into_document(filters)))
}

/// An unencoded `+01:00` zone in a query string reaches the handler as a
/// space (a form decode turns `+` into one), so a trailing ` HH:MM` is the
/// zone's `+HH:MM` with its sign lost: put it back. Only a `from` or `to`
/// value passes through here; a value the shape does not match is left as it
/// came, for the engine to refuse as `invalid-time`.
pub(crate) fn restore_plus_zone(raw: String) -> String {
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let zone_shaped = len >= 6
        && bytes[len - 6] == b' '
        && bytes[len - 5].is_ascii_digit()
        && bytes[len - 4].is_ascii_digit()
        && bytes[len - 3] == b':'
        && bytes[len - 2].is_ascii_digit()
        && bytes[len - 1].is_ascii_digit();
    if zone_shaped {
        format!("{}+{}", &raw[..len - 6], &raw[len - 5..])
    } else {
        raw
    }
}

/// `GET /v0/calls/{call_id}` — one per-call record. The id's shape is
/// checked here (`400 invalid-call-id`) so the refusal is a versioned
/// envelope; an unknown id is the engine's `404 call-not-found`.
pub(crate) async fn call_show(
    State(state): State<ApiState>,
    Path(call_id): Path<String>,
) -> ApiResult<Json<dto::CallDocument>> {
    if !hekma_engine::is_call_id(&call_id) {
        return Err(ApiError::invalid_query_param(
            "invalid-call-id",
            format!("{call_id} is not a call id this engine records (call_ plus 26 characters)"),
        ));
    }
    let record = state.engine.call(&call_id).await?;
    Ok(Json(dto::CallDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        call: record,
    }))
}

/// `POST /v0/runs/{id}/close` — close a child Run (idempotent; a Run that
/// owns a process is a `409` naming the stop remediation).
pub(crate) async fn run_close(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Close,
        )
        .await;
    }
    let view = state
        .engine
        .close_run_by(authority.lease_actor()?, &run_id)
        .await
        .map_err(|err| ApiError::for_authority(&authority, err))?;
    Ok(Json(dto::RunDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run: view,
    })
    .into_response())
}

/// `POST /v0/runs/announce` (story 23-2) — announce a Run beneath the
/// presented announce credential's binding. `201` with the Run and its
/// custody-eligible Run Key and refresh credential, shown once, when the
/// identity was free (or its Run had ended); `200` with the renewed Run and
/// no credentials when it was open. Only an announce credential reaches
/// this handler (the matrix).
pub(crate) async fn run_announce(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    ApiJson(request): ApiJson<dto::AnnounceRequest>,
) -> ApiResult<Response> {
    let super::auth::Authority::Announcer(credential) = &authority else {
        return Err(ApiError::forbidden());
    };
    let announced = state
        .engine
        .announce(
            credential.clone(),
            &request.external_id,
            request.labels.into_iter().collect(),
        )
        .await
        .map_err(|err| ApiError::for_authority(&authority, err))?;
    let location = format!("/v0/runs/{}", announced.view.record.run_id);
    let credentials = announced
        .credentials
        .as_ref()
        .map(dto::CredentialsDocument::from);
    let (status, note) = if announced.created {
        (StatusCode::CREATED, dto::ANNOUNCE_CREATED_NOTE)
    } else {
        (StatusCode::OK, dto::ANNOUNCE_RENEWED_NOTE)
    };
    let mut response = (
        status,
        [(header::LOCATION, location)],
        Json(dto::AnnouncedDocument {
            schema_version: dto::CONTROL_API_SCHEMA_VERSION,
            run: announced.view,
            created: announced.created,
            credentials,
            note,
        }),
    )
        .into_response();
    // A one-time credential must not sit in a cache.
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

/// `POST /v0/runs/{id}/heartbeat` (story 23-2) — renew the Run's Lease and
/// bring a `silent` Run back to `active`. A Run Key within its own subtree,
/// or the announce credential that created the Run. `204`; an ended Run is
/// `409 run-ended`.
pub(crate) async fn run_heartbeat(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
) -> ApiResult<StatusCode> {
    match state
        .engine
        .heartbeat(authority.lease_actor()?, &run_id)
        .await
    {
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(err @ hekma_engine::RunError::RunEnded { .. }) => Err(ApiError::from(err)
            .with_message(format!(
                "Run `{run_id}` has ended, so it has no Lease to renew; announce again to start \
                 a new Run"
            ))),
        Err(err) => Err(ApiError::for_authority(&authority, err)),
    }
}

/// One hold-family verb on one Run (story 23-4).
async fn disposition_one(
    state: &ApiState,
    run_id: &str,
    verb: hekma_engine::DispositionVerb,
) -> ApiResult<dto::DispositionDocument> {
    let outcome = state
        .engine
        .set_disposition(run_id, verb, "operator")
        .await?;
    Ok(dto::DispositionDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run_id: run_id.to_string(),
        changed: outcome.changed,
        reasons: outcome.reasons,
        still_parked: outcome.still_parked,
        qualifier: outcome.qualifier,
        note: dto::DISPOSITION_NOTE,
    })
}

/// `POST /v0/runs/{id}/hold` (story 23-4, Operator only) — hold the Run's
/// model calls at the metering proxy.
pub(crate) async fn run_hold(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Hold,
        )
        .await;
    }
    Ok(
        Json(disposition_one(&state, &run_id, hekma_engine::DispositionVerb::Hold).await?)
            .into_response(),
    )
}

/// `POST /v0/runs/{id}/release` (story 23-4) — release the hold.
pub(crate) async fn run_release(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Release,
        )
        .await;
    }
    Ok(
        Json(disposition_one(&state, &run_id, hekma_engine::DispositionVerb::Release).await?)
            .into_response(),
    )
}

/// `POST /v0/runs/{id}/reject` (story 23-4) — refuse the Run's calls.
pub(crate) async fn run_reject(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Reject,
        )
        .await;
    }
    Ok(
        Json(disposition_one(&state, &run_id, hekma_engine::DispositionVerb::Reject).await?)
            .into_response(),
    )
}

/// `POST /v0/runs/{id}/reroute` (story 23-4) — `{"route": "<binding>/<route>"}`
/// sends the Run's calls to the route; `{"route": null}` sends them back.
pub(crate) async fn run_reroute(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    ApiJson(request): ApiJson<dto::RerouteRequest>,
) -> ApiResult<Response> {
    if request.dry_run {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Reroute,
        )
        .await;
    }
    Ok(Json(
        disposition_one(
            &state,
            &run_id,
            hekma_engine::DispositionVerb::Reroute(request.route),
        )
        .await?,
    )
    .into_response())
}

/// The hold-family set forms (story 23-4): one result per Run.
async fn set_disposition(
    state: ApiState,
    credential: super::auth::Credential,
    name: &'static str,
    verb: impl Fn(Option<String>) -> hekma_engine::DispositionVerb,
    request: dto::SetDispositionRequest,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    if name != "reroute" && request.route.is_some() {
        return Err(ApiError::invalid_body(format!(
            "route applies to reroute only, not {name}"
        )));
    }
    let run_ids = consume_set(&state, credential, &request.set_token)?;
    let results = disposition_set(&state, name, verb, request.route, run_ids).await;
    Ok(Json(dto::ActResultsDocument {
        schema_version: dto::ACT_RESULTS_SCHEMA_VERSION,
        dry_run: false,
        verb: name,
        matched: results.len(),
        results,
    }))
}

/// A hold-family verb on every Run of a set: one result per Run, in set order.
/// The Runs act one at a time, in set order, except the ones that wait (below).
///
/// A `release` of a Run that nothing of its own holds, with Runs above it that
/// do, is refused (`held by parent`). When every Run above it that holds it is
/// a member whose release the set makes
/// ([`hekma_engine::Engine::plan_disposition_in_set`]), such a Run waits: it
/// is released after every other member, in set order, and is planned again
/// then, so the answer does not depend on which of the two the set lists
/// first. The act on it finds nothing left to change when the holders'
/// release already freed it, and the row then says `released`, as the set did
/// free it. A Run with a holder the set leaves held (a Run outside the set, a
/// paused agent's Run, a hold released while another still stands) answers the
/// refusal the engine gives then.
async fn disposition_set(
    state: &ApiState,
    name: &'static str,
    verb: impl Fn(Option<String>) -> hekma_engine::DispositionVerb,
    route: Option<String>,
    run_ids: Vec<String>,
) -> Vec<dto::ActResult> {
    let acted = match name {
        "hold" => "held",
        "release" => "released",
        "reject" => "rejected",
        _ => "rerouted",
    };
    let mut deferred = Vec::new();
    if name == "release" {
        for (at, run_id) in run_ids.iter().enumerate() {
            let alone = state
                .engine
                .plan_disposition(run_id, verb(route.clone()))
                .await;
            if alone.is_err()
                && state
                    .engine
                    .plan_disposition_in_set(run_id, verb(route.clone()), &run_ids)
                    .await
                    .is_ok()
            {
                deferred.push(at);
            }
        }
    }
    let mut results: Vec<Option<dto::ActResult>> = run_ids.iter().map(|_| None).collect();
    let in_turn = (0..run_ids.len()).filter(|at| !deferred.contains(at));
    for at in in_turn.chain(deferred.iter().copied()) {
        let run_id = run_ids[at].clone();
        results[at] = Some(
            match state
                .engine
                .set_disposition(&run_id, verb(route.clone()), "operator")
                .await
            {
                Ok(outcome) => {
                    // A Run that waited for its holders was held when the set
                    // began: the holders' release freed it if it is open and
                    // not held now, which is what this release was to do.
                    let freed = deferred.contains(&at)
                        && !outcome.changed
                        && freed_by_the_set(state, &run_id).await;
                    dto::ActResult {
                        run_id,
                        // The past tense, as one Run's answer and every other
                        // verb's set say it.
                        outcome: if outcome.changed || freed {
                            acted
                        } else {
                            "unchanged"
                        }
                        .to_string(),
                        still_parked: outcome.still_parked,
                        qualifier: outcome.qualifier,
                        ..dto::ActResult::default()
                    }
                }
                Err(error) => refused(run_id, error.into()),
            },
        );
    }
    let mut results: Vec<dto::ActResult> = results.into_iter().flatten().collect();
    // A Run refused as held by a Run above it is worded again now that every
    // member has acted: it names the Run that holds it now, never one the set
    // released. A Run the plan now passes (freed meanwhile) keeps its row.
    if name == "release" {
        for result in &mut results {
            let held = result
                .error
                .as_ref()
                .is_some_and(|error| error["code"] == "verb-unavailable");
            if held {
                let fresh = state
                    .engine
                    .plan_disposition(&result.run_id, hekma_engine::DispositionVerb::Release)
                    .await;
                if let Err(fresh) = fresh {
                    *result = refused(result.run_id.clone(), fresh.into());
                }
            }
        }
    }
    // A `release` words `still_parked` from the snapshot its own job
    // published, before the Runs after it in the set were released: read it
    // again now that every member has, so a Run is not told it stays parked
    // for a hold the set itself lifted. A refused Run keeps its refusal.
    if name == "release" {
        for result in &mut results {
            if result.error.is_none() {
                result.still_parked = state.engine.parked_now(&result.run_id).await;
            }
        }
    }
    // The qualifier of a `release` or a `reroute --off` says which holds
    // stand after the verb, and a Run later in the set may have lifted one:
    // word it again from the state now. The plan reads what the act just
    // did (the own hold or reroute is gone), so it words the same as the
    // act would now. It skips the planner's refusals: a Run still held from
    // above would be refused, and must not keep a qualifier naming a hold the
    // set lifted. An ended Run (another client closed it since its act)
    // keeps the qualifier its own act gave.
    if name == "release" || (name == "reroute" && route.is_none()) {
        for result in &mut results {
            if result.error.is_none() {
                if let Ok(qualifier) = state
                    .engine
                    .disposition_qualifier(&result.run_id, verb(route.clone()))
                    .await
                {
                    result.qualifier = qualifier;
                }
            }
        }
    }
    results
}

/// Whether a member that waited for its holders is open and no longer `held`:
/// they freed it. (A Run another client freed meanwhile reads the same.)
async fn freed_by_the_set(state: &ApiState, run_id: &str) -> bool {
    state.engine.run(run_id).await.is_ok_and(|view| {
        !matches!(
            view.record.status,
            hekma_engine::RunStatus::Held | hekma_engine::RunStatus::Ended
        )
    })
}

/// `POST /v0/runs/hold` — hold every Run of a selected set.
pub(crate) async fn runs_hold(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetDispositionRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_disposition(
        state,
        credential,
        "hold",
        |_| hekma_engine::DispositionVerb::Hold,
        request,
    )
    .await
}

/// `POST /v0/runs/release` — release every Run of a selected set.
pub(crate) async fn runs_release(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetDispositionRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_disposition(
        state,
        credential,
        "release",
        |_| hekma_engine::DispositionVerb::Release,
        request,
    )
    .await
}

/// `POST /v0/runs/reject` — reject every Run of a selected set.
pub(crate) async fn runs_reject(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetDispositionRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_disposition(
        state,
        credential,
        "reject",
        |_| hekma_engine::DispositionVerb::Reject,
        request,
    )
    .await
}

/// `POST /v0/runs/reroute` — reroute every Run of a selected set.
pub(crate) async fn runs_reroute(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetDispositionRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_disposition(
        state,
        credential,
        "reroute",
        hekma_engine::DispositionVerb::Reroute,
        request,
    )
    .await
}

/// `POST /v0/runs/refresh` (story 22-1) — trade the presented refresh
/// credential for a new Run Key and refresh credential, once. Only a
/// refresh credential reaches this handler (the matrix).
pub(crate) async fn run_refresh(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
) -> ApiResult<Response> {
    let super::auth::Authority::Refresh(presented) = &authority else {
        return Err(ApiError::forbidden());
    };
    // Never the Operator on this route (the matrix), so a store failure is
    // always the fixed `store` body, never the backend's text.
    let issued = state
        .engine
        .refresh_credentials(presented)
        .await
        .map_err(|err| ApiError::for_authority(&authority, err))?;
    let mut response = Json(dto::RefreshDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run_id: issued.run_id().clone(),
        credentials: dto::CredentialsDocument::from(&issued),
    })
    .into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

/// `POST /v0/runs/{id}/revoke-keys` (story 22-1, Operator only) — revoke
/// the Run's active credentials and, by default, every credential issued
/// under them. Committed and published before this answers.
pub(crate) async fn run_revoke_keys(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Json<dto::RevokeKeysDocument>> {
    let request: dto::RevokeKeysRequest = if body.iter().all(u8::is_ascii_whitespace) {
        dto::RevokeKeysRequest::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|err| ApiError::invalid_body(format!("invalid revoke-keys body: {err}")))?
    };
    let outcome = state
        .engine
        .revoke_run_keys(&run_id, request.cascade.unwrap_or(true))
        .await?;
    Ok(Json(dto::RevokeKeysDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        outcome,
    }))
}

/// `GET /v0/runs/{id}/keys` (story 22-1, Operator only) — a Run's
/// credential metadata: token ids, classes, states, never a value.
pub(crate) async fn run_keys(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<dto::RunKeysDocument>> {
    let keys = state.engine.run_keys(&run_id).await?;
    Ok(Json(dto::RunKeysDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run_id: hekma_engine::RunId::from_wire(run_id),
        keys,
    }))
}

/// `GET /v0/runs/{id}/labels` — one Run's labels (story 21-9), bound and
/// Caller, each with its source and (bound) origin.
pub(crate) async fn run_labels_get(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<dto::RunLabelsDocument>> {
    let view = state.engine.run(&run_id).await?;
    Ok(Json(dto::RunLabelsDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run_id: view.record.run_id,
        labels: view.labels,
    }))
}

/// `PATCH /v0/runs/{id}/labels` — bind and unbind labels on one Run as the
/// Operator (story 21-9). `200` with the labels after (or as planned on a
/// dry run); a refusal is `404 run-not-found` or `409` (`run-ended`,
/// `label-from-config`, `label-not-bound`), and a malformed change is
/// `400 invalid_body`.
pub(crate) async fn run_labels_patch(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
    ApiJson(request): ApiJson<dto::RunLabelsPatch>,
) -> ApiResult<Json<dto::RunLabelsChangeDocument>> {
    let change = LabelChange {
        set: request.set,
        remove: request.remove,
    };
    let outcome = state
        .engine
        .label_run(&run_id, change, request.dry_run)
        .await?;
    Ok(Json(dto::RunLabelsChangeDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run_id: outcome.run_id,
        labels: outcome.labels,
        prior_labels: outcome.prior_labels,
        changed: outcome.changed,
        dry_run: outcome.dry_run,
    }))
}

/// One change answer from an engine outcome.
fn policy_change_document(
    outcome: hekma_engine::PolicyOutcome,
    dry_run: bool,
) -> dto::PolicyChangeDocument {
    dto::PolicyChangeDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        policy: outcome.record,
        matched: outcome.matched,
        fallbacks: outcome.fallbacks,
        notes: outcome.notes,
        dry_run,
    }
}

/// `GET /v0/policies` — every stored Policy (story 21-3), `default`
/// included, by name.
pub(crate) async fn policies_list(
    State(state): State<ApiState>,
) -> ApiResult<Json<dto::PolicyListDocument>> {
    let policies = state.engine.policies().await?;
    Ok(Json(dto::PolicyListDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        policies,
    }))
}

/// `GET /v0/policies/{name}` — one Policy; `404 policy-not-found` when no
/// Policy has the name.
pub(crate) async fn policy_show(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::PolicyShowDocument>> {
    let policy = state.engine.policy(&name).await?;
    Ok(Json(dto::PolicyShowDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        policy,
    }))
}

/// `POST /v0/policies` — create a Policy (story 21-3). `201` with a
/// `Location` and the matched and fallback counts (`200` on a dry run);
/// `409 policy-exists` when the name is taken; a malformed request is
/// `400 invalid_body`.
pub(crate) async fn policy_create(
    State(state): State<ApiState>,
    ApiJson(request): ApiJson<dto::PolicyCreate>,
) -> ApiResult<Response> {
    let dry_run = request.dry_run;
    let change = hekma_engine::PolicyChange {
        name: request.name.clone(),
        selector: Some(request.selector),
        set: hekma_engine::PolicyLimits {
            tokens_per_run: request.tokens_per_run,
            tokens_cumulative: request.tokens_cumulative,
            dollars_per_run_micros: request.dollars_per_run_micros,
            dollars_cumulative_micros: request.dollars_cumulative_micros,
            breach_action: request.breach_action,
            scent_check: request.scent_check,
            rate: request.rate.map(dto::RatePatch::into_rate),
        },
        clear: Vec::new(),
        rates: std::collections::BTreeMap::new(),
    };
    let outcome = state.engine.create_policy(change, dry_run).await?;
    let document = Json(policy_change_document(outcome, dry_run));
    if dry_run {
        return Ok(document.into_response());
    }
    let location = format!("/v0/policies/{}", request.name);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        document,
    )
        .into_response())
}

/// `PATCH /v0/policies/{name}` — change a Policy, the `default` Policy
/// included (story 21-3). `200` with the Policy after (or as planned) and
/// the matched and fallback counts; `404 policy-not-found`; a malformed
/// change is `400 invalid_body`.
pub(crate) async fn policy_change(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(request): ApiJson<dto::PolicyPatch>,
) -> ApiResult<Json<dto::PolicyChangeDocument>> {
    let dry_run = request.dry_run;
    // A model named in BOTH `set` and `remove` is a contradiction, not a
    // silent remove (the remove once won the map insert and the priced
    // entry quietly disappeared).
    for model in &request.rates.remove {
        if request.rates.set.contains_key(model) {
            return Err(ApiError::invalid_body(format!(
                "the model `{model}` is named in both rates.set and rates.remove — pick one"
            )));
        }
    }
    let mut rates: std::collections::BTreeMap<String, Option<hekma_engine::Rate>> = request
        .rates
        .set
        .into_iter()
        .map(|(model, rate)| (model, Some(rate.into_rate())))
        .collect();
    for model in request.rates.remove {
        rates.insert(model, None);
    }
    let change = hekma_engine::PolicyChange {
        name,
        selector: request.selector,
        set: request.set.into_limits(),
        clear: request.clear,
        rates,
    };
    let outcome = state.engine.change_policy(change, dry_run).await?;
    Ok(Json(policy_change_document(outcome, dry_run)))
}

/// `DELETE /v0/policies/{name}` — delete a Policy (story 21-3). `204`
/// (`200` with the counts on `?dry_run=true`); `404 policy-not-found`;
/// deleting `default` is `409 policy-default`.
pub(crate) async fn policy_delete(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    Query(query): Query<dto::PolicyDeleteQuery>,
) -> ApiResult<Response> {
    let outcome = state.engine.delete_policy(&name, query.dry_run).await?;
    if query.dry_run {
        return Ok(Json(policy_change_document(outcome, true)).into_response());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
pub(crate) struct LoadCatalogBody {
    pub catalog: String,
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub dry_run: bool,
}

/// `POST /v0/policies/{name}/load-catalog` — opt-in load of the versioned
/// built-in pricing catalog (Phase 4A / PR 4.2, Ruling A3).
pub(crate) async fn policy_load_catalog(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(body): ApiJson<LoadCatalogBody>,
) -> ApiResult<Json<hekma_engine::CatalogLoadOutcome>> {
    let outcome = state
        .engine
        .load_pricing_catalog(&name, &body.catalog, body.overwrite, body.dry_run)
        .await?;
    Ok(Json(outcome))
}

/// `GET /v0/policies/{name}/window-limits` — read rolling UTC window and
/// binding-cumulative ceilings on a Policy (Phase 4A / PR 4.1).
pub(crate) async fn policy_window_limits_get(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<hekma_engine::WindowBudget>> {
    let limits = state.engine.get_policy_window_limits(&name).await?;
    Ok(Json(limits))
}

/// `PUT /v0/policies/{name}/window-limits` — set rolling UTC window and
/// binding-cumulative ceilings on a Policy (Phase 4A / PR 4.1).
pub(crate) async fn policy_window_limits_put(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(budget): ApiJson<hekma_engine::WindowBudget>,
) -> ApiResult<Json<hekma_engine::WindowBudget>> {
    state.engine.set_policy_window_limits(&name, budget).await?;
    Ok(Json(budget))
}

/// `PUT /v0/policies/{name}/rate-tiers/{model}` — set extended rate tiers
/// (`cache_write`, `reasoning`) and provenance for a model (Phase 4A / PR 4.2).
pub(crate) async fn policy_rate_tier_put(
    State(state): State<ApiState>,
    Path((name, model)): Path<(String, String)>,
    ApiJson(tiers): ApiJson<hekma_engine::RateTiers>,
) -> ApiResult<Json<hekma_engine::RateTiers>> {
    state
        .engine
        .set_policy_rate_tier(&name, &model, tiers)
        .await?;
    Ok(Json(tiers))
}

/// `GET /v0/policies/{name}/rate-tiers` — list extended rate tiers & provenance
/// stored on a Policy (Phase 4A / PR 4.2).
pub(crate) async fn policy_rate_tiers_get(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<std::collections::BTreeMap<String, hekma_engine::RateTiers>>> {
    let tiers = state.engine.get_policy_rate_tiers(&name).await?;
    Ok(Json(tiers))
}

#[derive(Deserialize)]
pub(crate) struct WindowUsageQuery {
    pub scope: String,
    pub key: String,
}

/// `GET /v0/window-usage?scope=instance|binding&key=...` — current UTC window
/// and cumulative totals (Phase 4A / PR 4.1).
pub(crate) async fn window_usage_get(
    State(state): State<ApiState>,
    Query(query): Query<WindowUsageQuery>,
) -> ApiResult<Json<hekma_engine::WindowTotals>> {
    let kind = hekma_engine::WindowScopeKind::from_wire(&query.scope).ok_or_else(|| {
        ApiError::invalid_body(format!(
            "scope must be `instance` or `binding` (got `{}`)",
            query.scope
        ))
    })?;
    let totals = state.engine.window_usage(kind, &query.key).await?;
    Ok(Json(totals))
}

/// `GET /v0/telemetry` — live OTLP exporter health snapshot (Phase 4A / PR 4.3).
pub(crate) async fn telemetry_health(State(state): State<ApiState>) -> Json<serde_json::Value> {
    let snap = state
        .otlp_health
        .read()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let mut val = serde_json::to_value(snap).unwrap_or_else(|_| serde_json::json!({}));
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "schema_version".to_string(),
            serde_json::json!(dto::CONTROL_API_SCHEMA_VERSION),
        );
    }
    Json(val)
}

// ---------------------------------------------------------------------------
// Story 21-6: Selector sets, the Run-grain verbs and Run-level limits.
// ---------------------------------------------------------------------------

/// A `window_secs` value inside the host's stop-window bounds, or the
/// request refusal.
fn checked_window(window_secs: Option<u64>) -> ApiResult<Option<Duration>> {
    match window_secs {
        None => Ok(None),
        Some(secs) => {
            if !(crate::MIN_STOP_WINDOW_SECS..=crate::MAX_STOP_WINDOW_SECS).contains(&secs) {
                return Err(ApiError::invalid_body(format!(
                    "window_secs must be a whole number of seconds from {} to {}",
                    crate::MIN_STOP_WINDOW_SECS,
                    crate::MAX_STOP_WINDOW_SECS
                )));
            }
            Ok(Some(Duration::from_secs(secs)))
        }
    }
}

/// A `timeout_ms` value inside the drain bound, or the request refusal.
fn checked_drain_bound(timeout_ms: Option<u64>) -> ApiResult<Option<Duration>> {
    match timeout_ms {
        None => Ok(None),
        Some(ms) if ms == 0 || ms > 600_000 => Err(ApiError::invalid_body(
            "timeout_ms must be a whole number of milliseconds from 1 to 600000".to_string(),
        )),
        Some(ms) => Ok(Some(Duration::from_millis(ms))),
    }
}

/// An optional JSON body: absent (zero bytes) is the default, a present one
/// must parse.
pub(crate) fn optional_body<T: serde::de::DeserializeOwned + Default>(
    body: &Bytes,
    shape: &str,
) -> ApiResult<T> {
    if body.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_slice(body).map_err(|err| {
        ApiError::invalid_body(format!(
            "the body must be a JSON object like {shape}, or no body at all: {err}"
        ))
    })
}

/// `POST /v0/runs/select` — resolve a Selector into a set to act on (story
/// 21-6, AD-20's set token): every non-ended Run carrying all its terms,
/// at most `MAX_SELECTED_RUNS` (more is `400 too-many-runs`, never cut).
/// The answer's token is single-use, bound to this credential and expires
/// after 10 minutes; a set-form verb acts on exactly the listed Runs.
pub(crate) async fn runs_select(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SelectRequest>,
) -> ApiResult<Json<dto::SelectDocument>> {
    let selector = hekma_engine::Selector::parse(&request.selector)
        .map_err(|reason| ApiError::invalid_body(format!("selector: {reason}")))?;
    let runs = state.engine.select_run_summaries(&selector).await?;
    let minted = state
        .sets
        .mint(
            credential.0,
            runs.iter()
                .map(|run| run.record.run_id.to_string())
                .collect(),
        )
        .map_err(|reason| {
            ApiError::new(
                super::error::ApiErrorKind::Internal,
                format!("could not mint a set token: {reason}"),
            )
        })?;
    Ok(Json(dto::SelectDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        token: minted.token,
        matched: runs.len(),
        runs,
        expires_at: minted.expires_at,
    }))
}

/// One Run-grain lifecycle verb on one Run (the per-Run routes and each
/// member of a set act share it).
async fn act_one(
    state: &ApiState,
    verb: hekma_engine::RunLifecycleVerb,
    run_id: &str,
    window: Option<Duration>,
    bound: Option<Duration>,
) -> ApiResult<dto::RunActDocument> {
    use hekma_engine::RunLifecycleVerb as Verb;
    // Story 23-4: on a wire Run the verb acts on its model calls at the
    // metering proxy — pause holds them, resume releases them, stop and
    // drain reject them and end the Run (`stopped`, `drained`), with every
    // Run beneath it, in one engine job.
    let record = state.engine.plan_run_verb(run_id, verb).await?;
    if let Some(disposition) = hekma_engine::disposition_for(verb, &record) {
        let still_parked = match verb {
            Verb::Stop | Verb::Drain => {
                state
                    .engine
                    .end_run_for_verb(run_id, verb, "operator")
                    .await?;
                None
            }
            Verb::Pause | Verb::Resume => {
                state
                    .engine
                    .set_disposition(run_id, disposition, "operator")
                    .await?
                    .still_parked
            }
        };
        return Ok(dto::RunActDocument {
            schema_version: dto::CONTROL_API_SCHEMA_VERSION,
            run_id: run_id.to_string(),
            instance: None,
            acts_on: Some(dto::ACTS_ON_CALLS),
            agent: record.instance,
            completed: None,
            waited_ms: None,
            still_parked,
        });
    }
    let (instance, drain) = match verb {
        Verb::Stop => (state.engine.stop_run(run_id, window).await?, None),
        Verb::Pause => (state.engine.pause_run(run_id).await?, None),
        Verb::Resume => match state.engine.resume_run(run_id).await {
            Ok(instance) => (instance, None),
            Err(hekma_engine::RunVerbError::Engine(refusal)) => {
                // As the instance route: a running agent's refused resume
                // says what a budget `pause` still parks.
                let parked = match record.instance.as_deref() {
                    Some(name) => {
                        state
                            .engine
                            .parked_when_resume_refused(name, &refusal)
                            .await
                    }
                    None => None,
                };
                return Err(ApiError::from(refusal).with_still_parked(parked));
            }
            Err(other) => return Err(other.into()),
        },
        Verb::Drain => {
            let report = state.engine.drain_run(run_id, bound).await?;
            (report.instance, Some(report.outcome))
        }
    };
    let read_back = state
        .engine
        .fleet_entry(instance.name.as_str())
        .await
        .map_err(ApiError::from);
    let still_parked = match verb {
        Verb::Resume => {
            state
                .engine
                .parked_after_resume(instance.name.as_str())
                .await
        }
        _ => None,
    };
    Ok(dto::RunActDocument {
        still_parked,
        ..acted(
            run_id,
            instance.name.as_str(),
            read_back,
            drain.map(|outcome| (outcome.completed, outcome.waited_ms)),
        )
    })
}

/// The answer for a verb that COMMITTED on `run_id`, `agent`'s own: its
/// Fleet row read back, when the read succeeded. A failed read-back drops
/// only the row, keeping the agent's name — the Run acted, so it is never
/// reported as refused.
fn acted(
    run_id: &str,
    agent: &str,
    read_back: ApiResult<hekma_engine::FleetEntry>,
    drain: Option<(bool, u64)>,
) -> dto::RunActDocument {
    let instance = read_back.ok();
    dto::RunActDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        run_id: run_id.to_string(),
        agent: instance.is_none().then(|| agent.to_string()),
        instance,
        acts_on: None,
        completed: drain.map(|(completed, _)| completed),
        waited_ms: drain.map(|(_, waited_ms)| waited_ms),
        still_parked: None,
    }
}

/// `POST /v0/runs/{id}/stop` — stop the instance whose process the Run
/// owns (optional `{"window_secs": n}`); a child Run, an ended Run and any
/// depth the verb × depth table does not serve are refused (`409`).
pub(crate) async fn run_stop(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Stop,
        )
        .await;
    }
    let request: dto::StopRequest = optional_body(&body, "{\"window_secs\":30}")?;
    let window = checked_window(request.window_secs)?;
    Ok(Json(
        act_one(
            &state,
            hekma_engine::RunLifecycleVerb::Stop,
            &run_id,
            window,
            None,
        )
        .await?,
    )
    .into_response())
}

/// `POST /v0/runs/{id}/pause`.
pub(crate) async fn run_pause(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Pause,
        )
        .await;
    }
    Ok(Json(
        act_one(
            &state,
            hekma_engine::RunLifecycleVerb::Pause,
            &run_id,
            None,
            None,
        )
        .await?,
    )
    .into_response())
}

/// `POST /v0/runs/{id}/resume`.
pub(crate) async fn run_resume(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Resume,
        )
        .await;
    }
    Ok(Json(
        act_one(
            &state,
            hekma_engine::RunLifecycleVerb::Resume,
            &run_id,
            None,
            None,
        )
        .await?,
    )
    .into_response())
}

/// `POST /v0/runs/{id}/drain` (optional `{"timeout_ms": n}`).
pub(crate) async fn run_drain(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    body: Bytes,
) -> ApiResult<Response> {
    if super::insight::wants_dry_run(&body) {
        return super::insight::dry_run(
            &state,
            &authority,
            &run_id,
            hekma_engine::RunVerbKind::Drain,
        )
        .await;
    }
    let request: dto::DrainRequest = optional_body(&body, "{\"timeout_ms\":1500}")?;
    let bound = checked_drain_bound(request.timeout_ms)?;
    Ok(Json(
        act_one(
            &state,
            hekma_engine::RunLifecycleVerb::Drain,
            &run_id,
            None,
            bound,
        )
        .await?,
    )
    .into_response())
}

/// Build the engine change from the limit fields (no engine needed).
fn limit_change(patch: &dto::RunLimitsPatch) -> ApiResult<hekma_engine::RunLimitChange> {
    let dollars = |field: &str, raw: &Option<String>| {
        raw.as_deref()
            .map(hekma_engine::parse_dollars_to_micros)
            .transpose()
            .map_err(|reason| ApiError::invalid_body(format!("{field}: {reason}")))
    };
    let breach_action = patch
        .breach_action
        .as_deref()
        .map(str::parse::<BreachAction>)
        .transpose()
        .map_err(|err| ApiError::invalid_body(format!("breach_action: {err}")))?;
    let scent_check = patch
        .scent_check
        .as_deref()
        .map(|raw| {
            hekma_engine::ScentCheckMode::from_wire(raw).ok_or_else(|| {
                ApiError::invalid_body(format!(
                    "scent_check: `{raw}` is not a Scent-Check Mode — use off, shadow or enforce"
                ))
            })
        })
        .transpose()?;
    // Sized by what it can hold (five distinct fields), never by the
    // request's list length, which a caller controls.
    let mut clear = Vec::new();
    for raw in &patch.clear {
        let field = hekma_engine::RunLimitField::from_wire(raw).ok_or_else(|| {
            ApiError::invalid_body(format!(
                "clear: `{raw}` is not a limit — use tokens-per-run, tokens-cumulative, \
                 dollars-per-run, dollars-cumulative or breach-action"
            ))
        })?;
        if !clear.contains(&field) {
            clear.push(field);
        }
    }
    let change = hekma_engine::RunLimitChange {
        set: RunLimits {
            token_per_run: patch.tokens_per_run,
            dollar_per_run_micros: dollars("dollars_per_run", &patch.dollars_per_run)?,
            token_cumulative: patch.tokens_cumulative,
            dollar_cumulative_micros: dollars("dollars_cumulative", &patch.dollars_cumulative)?,
            breach_action,
            scent_check,
        },
        clear,
    };
    change.validate()?;
    Ok(change)
}

/// `GET /v0/runs/{id}/limits` — one Run's budget read: the limits set on
/// the Run, the resolved limits with their sources, the subtree and
/// cumulative usage, the headroom and the latches.
pub(crate) async fn run_limits_get(
    State(state): State<ApiState>,
    Path(run_id): Path<String>,
) -> ApiResult<Json<dto::RunLimitsDocument>> {
    let view = state.engine.run_limits_view(&run_id).await?;
    Ok(Json(dto::RunLimitsDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        view,
    }))
}

/// `PATCH /v0/runs/{id}/limits` — set or clear limits on one Run as the
/// Operator (this bearer is the Operator's; the Caller credential classes
/// that may only tighten arrive with their own surfaces). A limit set here
/// belongs to the Run (`run_scoped: true`). Refusals: `404 run-not-found`,
/// `409 run-ended`, `400 scope-unavailable` / `action-unavailable` /
/// `invalid-request`.
pub(crate) async fn run_limits_patch(
    State(state): State<ApiState>,
    Extension(authority): Extension<super::auth::Authority>,
    Path(run_id): Path<String>,
    ApiJson(request): ApiJson<dto::RunLimitsPatch>,
) -> ApiResult<Json<dto::RunLimitsChangeDocument>> {
    let change = limit_change(&request)?;
    // Story 22-1: the operator bearer acts as the Operator; a Run Key as
    // its Run's Caller (tighten-only, within its subtree, re-validated in
    // the job).
    let mut results = state
        .engine
        .set_run_limits_as(vec![run_id], change, authority.actor()?, request.dry_run)
        .await
        .map_err(|err| ApiError::for_authority(&authority, err))?;
    let (_, outcome) = results.pop().ok_or_else(|| {
        ApiError::new(
            super::error::ApiErrorKind::Internal,
            "the budget job answered no Run",
        )
    })?;
    Ok(Json(dto::RunLimitsChangeDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        outcome: outcome.map_err(|err| ApiError::for_authority(&authority, err))?,
    }))
}

/// Consume a set token for this request's credential.
fn consume_set(
    state: &ApiState,
    credential: super::auth::Credential,
    token: &str,
) -> ApiResult<Vec<String>> {
    state
        .sets
        .consume(token, credential.0)
        .map_err(ApiError::set_token)
}

/// A refused Run's result row.
fn refused(run_id: String, error: ApiError) -> dto::ActResult {
    dto::ActResult {
        run_id,
        outcome: "refused".to_string(),
        error: Some(error.error_object()),
        ..dto::ActResult::default()
    }
}

/// The past tense a lifecycle verb's result carries.
fn past_tense(verb: hekma_engine::RunLifecycleVerb) -> &'static str {
    use hekma_engine::RunLifecycleVerb as Verb;
    match verb {
        Verb::Stop => "stopped",
        Verb::Pause => "paused",
        Verb::Resume => "resumed",
        Verb::Drain => "drained",
    }
}

/// A set-form lifecycle verb: consume the token, act on EXACTLY the listed
/// Runs — the per-Run calls issued concurrently and joined (the engine
/// serializes the ladders under its locks, so a set's worst case is the sum
/// of the windows) — and answer one result per Run, in set order. A Run
/// that ended since the select is that Run's `run-ended` refusal; the rest
/// act. A Run this act itself ends, through a Run above it in the set, is
/// answered as done ([`settle`]).
async fn set_act(
    state: ApiState,
    credential: super::auth::Credential,
    verb: hekma_engine::RunLifecycleVerb,
    request: dto::SetActRequest,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    use hekma_engine::RunLifecycleVerb as Verb;
    let window = match verb {
        Verb::Stop => checked_window(request.window_secs)?,
        _ if request.window_secs.is_some() => {
            return Err(ApiError::invalid_body(format!(
                "window_secs applies to stop only, not {}",
                verb.as_str()
            )))
        }
        _ => None,
    };
    let bound = match verb {
        Verb::Drain => checked_drain_bound(request.timeout_ms)?,
        _ if request.timeout_ms.is_some() => {
            return Err(ApiError::invalid_body(format!(
                "timeout_ms applies to drain only, not {}",
                verb.as_str()
            )))
        }
        _ => None,
    };
    let run_ids = consume_set(&state, credential, &request.set_token)?;
    let results = act_set(&state, verb, &run_ids, window, bound, Drive::Concurrent).await;
    Ok(Json(dto::ActResultsDocument {
        schema_version: dto::ACT_RESULTS_SCHEMA_VERSION,
        dry_run: false,
        verb: verb.as_str(),
        matched: results.len(),
        results,
    }))
}

/// How [`act_set`] runs its members' acts.
enum Drive {
    /// All at once, as every set act is served.
    Concurrent,
    /// One at a time, in this order of the members' positions in the set, so
    /// a test chooses how a race falls instead of waiting for it.
    #[cfg(test)]
    InOrder(Vec<usize>),
}

/// One member's turn: its refusal from the plan, else its act.
async fn member(
    state: &ApiState,
    verb: hekma_engine::RunLifecycleVerb,
    run_id: &str,
    refusal: Option<hekma_engine::RunError>,
    window: Option<Duration>,
    bound: Option<Duration>,
) -> ApiResult<dto::RunActDocument> {
    match refusal {
        Some(refusal) => Err(ApiError::from(refusal)),
        None => act_one(state, verb, run_id, window, bound).await,
    }
}

/// Act on every Run of a set: one result per Run, in set order.
///
/// A `resume` of a Run held only because Runs above it hold it is refused
/// (`held by parent`). When every Run above it that holds it is a member the
/// set resumes ([`hekma_engine::Engine::plan_run_verb_in_set`]), such a Run
/// waits: it acts after every other member has, in set order, and its plan is
/// made again then ([`act_one`]), so it is answered from what its holders'
/// acts left. A Run no longer held by then that its verb has no act on (it
/// has no wire path) answers `resumed`, as the set did free it. A Run with a
/// holder the set leaves held (a Run outside the set, a hold that stands after
/// the resume) keeps the refusal.
async fn act_set(
    state: &ApiState,
    verb: hekma_engine::RunLifecycleVerb,
    run_ids: &[String],
    window: Option<Duration>,
    bound: Option<Duration>,
    drive: Drive,
) -> Vec<dto::ActResult> {
    // Every Run's own refusal is decided FIRST, against the set as it
    // stands when the act begins — so a child is answered from its own
    // cell, never from what its parent's concurrent stop then did to it.
    let mut planned = Vec::with_capacity(run_ids.len());
    for run_id in run_ids {
        planned.push(state.engine.plan_run_verb(run_id, verb).await.err());
    }
    let passed: Vec<bool> = planned.iter().map(Option::is_none).collect();
    let mut deferred = Vec::new();
    if verb == hekma_engine::RunLifecycleVerb::Resume {
        for (at, run_id) in run_ids.iter().enumerate() {
            if !passed[at]
                && state
                    .engine
                    .plan_run_verb_in_set(run_id, verb, run_ids)
                    .await
                    .is_ok()
            {
                deferred.push(at);
            }
        }
    }
    // A waiting member's plan is made again when it acts.
    for at in &deferred {
        planned[*at] = None;
    }
    let mut answers: Vec<Option<ApiResult<dto::RunActDocument>>> =
        run_ids.iter().map(|_| None).collect();
    match drive {
        Drive::Concurrent => {
            let mut tasks = Vec::with_capacity(run_ids.len());
            for (at, (run_id, refusal)) in run_ids.iter().cloned().zip(planned).enumerate() {
                if deferred.contains(&at) {
                    continue;
                }
                let state = state.clone();
                tasks.push((
                    at,
                    tokio::spawn(async move {
                        member(&state, verb, &run_id, refusal, window, bound).await
                    }),
                ));
            }
            for (at, task) in tasks {
                answers[at] = Some(task.await.unwrap_or_else(|join| {
                    Err(ApiError::new(
                        super::error::ApiErrorKind::Internal,
                        format!("the act on this Run did not complete: {join}"),
                    ))
                }));
            }
        }
        #[cfg(test)]
        Drive::InOrder(order) => {
            for at in order {
                if deferred.contains(&at) {
                    continue;
                }
                let refusal = planned[at].take();
                answers[at] = Some(member(state, verb, &run_ids[at], refusal, window, bound).await);
            }
        }
    }
    for at in deferred {
        let answer = member(state, verb, &run_ids[at], None, window, bound).await;
        answers[at] = Some(match answer {
            // A Run with no wire path has no act on its calls, and nothing but
            // the hold above it was refusing it: once that is gone it is
            // resumed, which is what the set was to do.
            Err(error)
                if error.error_object()["code"] == "verb-unavailable"
                    && freed_by_the_set(state, &run_ids[at]).await =>
            {
                Ok(freed_document(state, &run_ids[at]).await)
            }
            answer => answer,
        });
    }
    let answers = answers
        .into_iter()
        .map(|answer| answer.expect("every member has an answer"))
        .collect();
    settle(state, verb, run_ids, &passed, answers).await
}

/// The answer for a Run the set freed that no verb of its own acts on (it has
/// no wire path): its hosting agent's row read back, as an agent's own Run is
/// answered. The read-back is the true thing to say: the Run is resumed
/// because its agent is, and the row shows the agent's state. When the read
/// fails, the row names the agent only, and says so.
async fn freed_document(state: &ApiState, run_id: &str) -> dto::RunActDocument {
    let agent = state
        .engine
        .run(run_id)
        .await
        .ok()
        .and_then(|view| view.record.instance);
    match agent {
        Some(agent) => {
            let read_back = state
                .engine
                .fleet_entry(&agent)
                .await
                .map_err(ApiError::from);
            acted(run_id, &agent, read_back, None)
        }
        None => dto::RunActDocument {
            schema_version: dto::CONTROL_API_SCHEMA_VERSION,
            run_id: run_id.to_string(),
            instance: None,
            acts_on: None,
            agent: None,
            completed: None,
            waited_ms: None,
            still_parked: None,
        },
    }
}

/// A set act's answers as results, in set order. `passed` says which members
/// the plan let act.
///
/// A `stop` or `drain` ends Runs, and with each every Run beneath it, so a
/// member can be ended by another member's act before its own turn, and its
/// own act then refuses `run-ended`. It got what was asked: a member that
/// passed the plan, was refused so, and ended through a Run above it whose
/// own act in this set succeeded ([`ended_with`]) is answered as done. So
/// which of the two ran first changes no answer. A member the plan refused
/// (it had ended before the act began), one ended any other way, and one
/// whose act failed for another reason keep their refusal.
async fn settle(
    state: &ApiState,
    verb: hekma_engine::RunLifecycleVerb,
    run_ids: &[String],
    passed: &[bool],
    answers: Vec<ApiResult<dto::RunActDocument>>,
) -> Vec<dto::ActResult> {
    use hekma_engine::RunLifecycleVerb as Verb;
    let ends_runs = matches!(verb, Verb::Stop | Verb::Drain);
    let succeeded: HashSet<&str> = run_ids
        .iter()
        .zip(&answers)
        .filter(|(_, answer)| answer.is_ok())
        .map(|(run_id, _)| run_id.as_str())
        .collect();
    let mut answers = answers;
    if verb == Verb::Resume {
        // Every member has acted: word each `still_parked` from what stands
        // now, not from the moment its own act ended, so a Run is not told it
        // stays parked for a hold or a pause the same set lifted.
        for answer in answers.iter_mut().flatten() {
            answer.still_parked = parked_after_set(state, answer).await;
        }
    }
    if verb == Verb::Resume {
        // A Run refused as held by a Run above it is worded again now that
        // every member has acted: it names the Run that holds it now, never
        // one the set resumed. A Run the plan now passes (freed meanwhile)
        // keeps its row, which the set did not act on.
        for (run_id, answer) in run_ids.iter().zip(answers.iter_mut()) {
            let held = matches!(
                answer,
                Err(error) if error.error_object()["code"] == "verb-unavailable"
            );
            if held {
                let fresh = state.engine.plan_run_verb_in_set(run_id, verb, &[]).await;
                if let Err(fresh) = fresh {
                    *answer = Err(ApiError::from(fresh));
                }
            }
        }
    }
    let mut results = Vec::with_capacity(run_ids.len());
    for ((run_id, passed), answer) in run_ids.iter().zip(passed).zip(answers) {
        let run_id = run_id.clone();
        let met_the_end = matches!(
            &answer,
            Err(error) if error.error_object()["code"] == "run-ended"
        );
        let ended_by_the_set =
            ends_runs && *passed && met_the_end && ended_with(state, &run_id, &succeeded).await;
        results.push(match answer {
            Ok(document) => dto::ActResult {
                run_id,
                outcome: past_tense(verb).to_string(),
                instance: document.instance,
                acts_on: document.acts_on,
                agent: document.agent,
                completed: document.completed,
                waited_ms: document.waited_ms,
                still_parked: document.still_parked,
                ..dto::ActResult::default()
            },
            // As its own act on its calls answers (only such a member is
            // ever ended from above): no instance, no drain figures.
            Err(_) if ended_by_the_set => dto::ActResult {
                outcome: past_tense(verb).to_string(),
                acts_on: Some(dto::ACTS_ON_CALLS),
                agent: state
                    .engine
                    .run(&run_id)
                    .await
                    .ok()
                    .and_then(|view| view.record.instance),
                run_id,
                ..dto::ActResult::default()
            },
            Err(error) => refused(run_id, error),
        });
    }
    results
}

/// What still parks a resumed member's calls, read after the whole set has
/// acted. A Run that acted on its calls reads the published snapshot; one that
/// resumed its agent reads what parks the agent's calls (its budget latch, an
/// Operator hold on its own Run), as its own act did; one that says neither
/// (no act answers so) is said to have nothing parked rather than worded from
/// a read of a Run it did not act on, and never keeps its own older sentence.
async fn parked_after_set(state: &ApiState, answer: &dto::RunActDocument) -> Option<String> {
    if answer.acts_on == Some(dto::ACTS_ON_CALLS) {
        return state.engine.parked_now(&answer.run_id).await;
    }
    match (&answer.instance, &answer.agent) {
        (Some(entry), _) => state.engine.parked_after_resume(entry.name.as_str()).await,
        (None, Some(agent)) => state.engine.parked_after_resume(agent).await,
        (None, None) => None,
    }
}

/// Whether `run_id` ended because a Run in `members` above it did: from it
/// up to that member, every Run ended through its parent (`parent-ended`, or
/// `parent-stopped` under a stopped agent). One ended any other way on the
/// way up (another client closed a Run the set did not select) answers
/// `false`, as does a Run that cannot be read.
async fn ended_with(state: &ApiState, run_id: &str, members: &HashSet<&str>) -> bool {
    let mut next = run_id.to_string();
    for _ in 0..hekma_engine::MAX_RUN_NESTING {
        let Ok(view) = state.engine.run(&next).await else {
            return false;
        };
        if !matches!(
            view.record.end_cause.as_deref(),
            Some("parent-ended" | "parent-stopped")
        ) {
            return false;
        }
        let Some(parent) = view.record.parent_run_id else {
            return false;
        };
        if members.contains(parent.as_str()) {
            return true;
        }
        next = parent.as_str().to_string();
    }
    false
}

/// `POST /v0/runs/stop` — stop every Run of a selected set (`{"set_token":
/// …, "window_secs"?: n}`).
pub(crate) async fn runs_stop(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetActRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_act(
        state,
        credential,
        hekma_engine::RunLifecycleVerb::Stop,
        request,
    )
    .await
}

/// `POST /v0/runs/pause` — pause every Run of a selected set.
pub(crate) async fn runs_pause(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetActRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_act(
        state,
        credential,
        hekma_engine::RunLifecycleVerb::Pause,
        request,
    )
    .await
}

/// `POST /v0/runs/resume` — resume every Run of a selected set.
pub(crate) async fn runs_resume(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetActRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_act(
        state,
        credential,
        hekma_engine::RunLifecycleVerb::Resume,
        request,
    )
    .await
}

/// `POST /v0/runs/drain` — drain every Run of a selected set, each with its
/// own bound (`{"set_token": …, "timeout_ms"?: n}`).
pub(crate) async fn runs_drain(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetActRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    set_act(
        state,
        credential,
        hekma_engine::RunLifecycleVerb::Drain,
        request,
    )
    .await
}

/// `POST /v0/runs/close` — close every child Run of a selected set (a Run
/// that owns a process is that Run's `owns-process` refusal).
pub(crate) async fn runs_close(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetActRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    if request.window_secs.is_some() || request.timeout_ms.is_some() {
        return Err(ApiError::invalid_body(
            "close takes only the set_token".to_string(),
        ));
    }
    let run_ids = consume_set(&state, credential, &request.set_token)?;
    let mut results = Vec::with_capacity(run_ids.len());
    for run_id in run_ids {
        results.push(match state.engine.close_run(&run_id).await {
            Ok(view) => dto::ActResult {
                run_id,
                outcome: "closed".to_string(),
                run: Some(view),
                ..dto::ActResult::default()
            },
            Err(error) => refused(run_id, error.into()),
        });
    }
    Ok(Json(dto::ActResultsDocument {
        schema_version: dto::ACT_RESULTS_SCHEMA_VERSION,
        dry_run: false,
        verb: "close",
        matched: results.len(),
        results,
    }))
}

/// `PATCH /v0/runs/labels` — bind and unbind labels on every Run of a
/// selected set as the Operator (`{"set_token": …, "set": {…},
/// "remove": […]}`), one result per Run.
pub(crate) async fn runs_labels_patch(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetLabelsRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    let change = LabelChange {
        set: request.set,
        remove: request.remove,
    };
    change.validate()?;
    let run_ids = consume_set(&state, credential, &request.set_token)?;
    let mut results = Vec::with_capacity(run_ids.len());
    for run_id in run_ids {
        results.push(
            match state.engine.label_run(&run_id, change.clone(), false).await {
                Ok(outcome) => dto::ActResult {
                    run_id,
                    outcome: if outcome.changed {
                        "labeled"
                    } else {
                        "unchanged"
                    }
                    .to_string(),
                    labels: Some(outcome.labels),
                    prior_labels: Some(outcome.prior_labels),
                    ..dto::ActResult::default()
                },
                Err(error) => refused(run_id, error.into()),
            },
        );
    }
    Ok(Json(dto::ActResultsDocument {
        schema_version: dto::ACT_RESULTS_SCHEMA_VERSION,
        dry_run: false,
        verb: "label",
        matched: results.len(),
        results,
    }))
}

/// `POST /v0/runs/limits` — set or clear limits on every Run of a selected
/// set as the Operator, one result per Run (the outcome names the
/// direction: `raised`, `lowered`, `cleared`, `set`, `unchanged`).
pub(crate) async fn runs_limits(
    State(state): State<ApiState>,
    axum::Extension(credential): axum::Extension<super::auth::Credential>,
    ApiJson(request): ApiJson<dto::SetLimitsRequest>,
) -> ApiResult<Json<dto::ActResultsDocument>> {
    let (token, patch) = request.into_parts();
    let change = limit_change(&patch)?;
    let run_ids = consume_set(&state, credential, &token)?;
    let answered = state
        .engine
        .set_run_limits(run_ids, change, hekma_engine::LimitActor::Operator, false)
        .await?;
    let results: Vec<dto::ActResult> = answered
        .into_iter()
        .map(|(run_id, outcome)| match outcome {
            Ok(outcome) => dto::ActResult {
                run_id: run_id.to_string(),
                outcome: outcome.direction.as_str().to_string(),
                limits: Some(outcome),
                ..dto::ActResult::default()
            },
            Err(error) => refused(run_id.to_string(), error.into()),
        })
        .collect();
    Ok(Json(dto::ActResultsDocument {
        schema_version: dto::ACT_RESULTS_SCHEMA_VERSION,
        dry_run: false,
        verb: "budget",
        matched: results.len(),
        results,
    }))
}

// ---- Story 23-1: the endpoint bindings and the metering proxy ----

/// `GET /v0/bindings?after=&limit=` (Operator bearer only) — the keyset
/// listing by name.
pub(crate) async fn bindings_list(
    State(state): State<ApiState>,
    RawQuery(query): RawQuery,
) -> ApiResult<Json<dto::BindingsDocument>> {
    let (after, limit) = binding_page(query.as_deref());
    let bindings = state.engine.bindings(after.as_deref(), limit).await?;
    let next_after = bindings.last().map(|binding| binding.name.clone());
    Ok(Json(dto::BindingsDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        bindings,
        next_after,
    }))
}

/// Parse the listing query: `after` (the keyset cursor, a binding name) and
/// `limit` (1..=256, default 100). An unreadable query is the caller's
/// `400 invalid_body`.
fn binding_page(query: Option<&str>) -> (Option<String>, usize) {
    let mut after = None;
    let mut limit = 100usize;
    for pair in query.unwrap_or_default().split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        match key {
            "after" => after = Some(value.to_string()),
            "limit" => {
                if let Ok(parsed) = value.parse::<usize>() {
                    limit = parsed.clamp(1, hekma_engine::MAX_BINDINGS);
                }
            }
            _ => {}
        }
    }
    (after, limit)
}

/// `POST /v0/bindings` (Operator bearer only) — create one binding: the
/// prefix its calls arrive on, the upstream they forward to, the labels its
/// Runs carry, an optional custodied-key reference (resolved under key
/// custody). `201` + `Location` + the binding; the change is one
/// event, committed before this answers.
pub(crate) async fn binding_create(
    State(state): State<ApiState>,
    ApiJson(spec): ApiJson<hekma_engine::BindingSpec>,
) -> ApiResult<(
    StatusCode,
    [(HeaderName, String); 1],
    Json<dto::BindingDocument>,
)> {
    let binding = state.engine.create_binding(spec).await?;
    let location = format!("/v0/bindings/{}", binding.name);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(dto::BindingDocument {
            schema_version: dto::CONTROL_API_SCHEMA_VERSION,
            binding,
        }),
    ))
}

/// `GET /v0/bindings/{name}` (Operator bearer only) — one binding.
pub(crate) async fn binding_show(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::BindingDocument>> {
    let binding = state
        .engine
        .binding(&name)
        .await?
        .ok_or_else(|| hekma_engine::BindingError::NotFound { name: name.clone() })?;
    Ok(Json(dto::BindingDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        binding,
    }))
}

/// `PATCH /v0/bindings/{name}` (Operator bearer only) — change the prefix,
/// the upstream, the whole label set or the custodied-key reference; a
/// label change re-resolves the binding's open Runs in the same job. One
/// event.
pub(crate) async fn binding_patch(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    ApiJson(patch): ApiJson<hekma_engine::BindingPatch>,
) -> ApiResult<Json<dto::BindingDocument>> {
    let binding = state.engine.update_binding(&name, patch).await?;
    Ok(Json(dto::BindingDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        binding,
    }))
}

/// `DELETE /v0/bindings/{name}` (Operator bearer only) — delete the
/// binding: its Run and its split Runs end with cause `binding-removed`,
/// and further calls on its prefix answer no route. One event.
pub(crate) async fn binding_delete(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<StatusCode> {
    state.engine.delete_binding(&name).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /v0/bindings/{name}/routes/{route}` (Operator bearer only) — add or
/// replace one reroute route (stored and validated; `hekma reroute` sends
/// a Run's calls to it). One event, answered with the binding.
pub(crate) async fn binding_route_put(
    State(state): State<ApiState>,
    Path((name, route)): Path<(String, String)>,
    ApiJson(mut spec): ApiJson<hekma_engine::RouteSpec>,
) -> ApiResult<Json<dto::BindingDocument>> {
    spec.name = route;
    let binding = state.engine.put_binding_route(&name, spec).await?;
    Ok(Json(dto::BindingDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        binding,
    }))
}

/// `DELETE /v0/bindings/{name}/routes/{route}` (Operator bearer only) —
/// remove one route. One event, answered with the binding.
pub(crate) async fn binding_route_delete(
    State(state): State<ApiState>,
    Path((name, route)): Path<(String, String)>,
) -> ApiResult<Json<dto::BindingDocument>> {
    let binding = state.engine.remove_binding_route(&name, &route).await?;
    Ok(Json(dto::BindingDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        binding,
    }))
}

/// `POST /v0/bindings/{name}/credentials` (Operator bearer only, body
/// `{"class":"announce"|"proxy-access"}`) — issue the binding's credential
/// of that class, rotating any previous one in the same job. The token is
/// in this answer ONCE (its hash and token id are all that is stored). The
/// note says what accepts it: an announce credential announces beneath its
/// binding (story 23-2); a proxy-access one authenticates calls to the
/// metering proxy beyond loopback (story 22-5).
pub(crate) async fn binding_credential_issue(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<Json<dto::BindingCredentialDocument>> {
    let class = credential_class(&body)?;
    let issued = state.engine.issue_binding_credential(&name, class).await?;
    Ok(Json(dto::BindingCredentialDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        class,
        token_id: issued.token_id.clone(),
        token: issued.token.expose_secret().to_string(),
        note: format!(
            "{} (token id {})",
            credential_note(class, &name),
            issued.token_id
        ),
    }))
}

/// What a freshly issued binding credential is for (story 23-2).
pub(crate) fn credential_note(
    class: hekma_engine::BindingCredentialClass,
    binding: &str,
) -> String {
    match class {
        hekma_engine::BindingCredentialClass::Announce => format!(
            "This credential is shown once and is not stored. It announces Runs beneath binding \
             `{binding}` on POST /v0/runs/announce, heartbeats or closes the Runs it creates, \
             and posts OpenTelemetry metrics for them to POST /v1/metrics."
        ),
        hekma_engine::BindingCredentialClass::ProxyAccess => format!(
            "This credential is shown once and is not stored. Clients on other machines send it \
             as their API key to the metering proxy bound beyond loopback, on binding \
             `{binding}`'s prefix only."
        ),
    }
}

/// `POST /v0/bindings/{name}/credentials/revoke` (Operator bearer only,
/// body `{"class":…}`) — revoke the binding's active credential of that
/// class. One event.
pub(crate) async fn binding_credential_revoke(
    State(state): State<ApiState>,
    Path(name): Path<String>,
    body: axum::body::Bytes,
) -> ApiResult<StatusCode> {
    let class = credential_class(&body)?;
    state.engine.revoke_binding_credential(&name, class).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Parse a credential route's body, `{"class":"announce"|"proxy-access"}`,
/// into its class. A blank body names no class, so it is refused the same
/// way as an unknown one.
fn credential_class(body: &[u8]) -> ApiResult<hekma_engine::BindingCredentialClass> {
    // Parsed through the shared optional-body reader, so every route's
    // body takes one path; whitespace alone counts as no body.
    let request: dto::BindingCredentialRequest = optional_body(
        &Bytes::copy_from_slice(body.trim_ascii()),
        "{\"class\":\"announce\"}",
    )?;
    hekma_engine::BindingCredentialClass::from_wire(&request.class).ok_or_else(|| {
        ApiError::invalid_body(format!(
            "unknown credential class `{}` (announce or proxy-access)",
            request.class
        ))
    })
}

/// `GET /v0/bindings/{name}/credentials` (Operator bearer only) — the
/// metadata listing: token ids, classes and states, never a value.
pub(crate) async fn binding_credentials(
    State(state): State<ApiState>,
    Path(name): Path<String>,
) -> ApiResult<Json<dto::BindingCredentialsDocument>> {
    let credentials = state.engine.binding_credentials(&name).await?;
    Ok(Json(dto::BindingCredentialsDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        credentials,
    }))
}

/// `GET /v0/proxy` (Operator bearer only) — where the shared Metering
/// `GET /v0/host` (story 24-2, Operator bearer only): this Service Host —
/// its pid and version, its Handoff Mode, and whether the service manager
/// keeps agents in their own Shim running when it stops
/// (`handoff_check`: `verified`, `unsafe` or `unverified`, with the detail).
pub(crate) async fn host_show(State(state): State<ApiState>) -> Json<serde_json::Value> {
    let mut doc = host_document(&state.host);
    if let Some(map) = doc.as_object_mut() {
        map.insert(
            "event_streams".into(),
            super::insight::event_streams(&state),
        );
    }
    Json(doc)
}

/// The `GET /v0/host` body: the host's own document, stamped with the API's
/// `schema_version` like every other route's.
fn host_document(host: &serde_json::Value) -> serde_json::Value {
    let mut doc = host.clone();
    if let Some(map) = doc.as_object_mut() {
        map.insert(
            "schema_version".into(),
            serde_json::json!(dto::CONTROL_API_SCHEMA_VERSION),
        );
    }
    doc
}

/// The `POST /v0/host/upgrade` `202` body.
fn upgrade_accepted() -> serde_json::Value {
    serde_json::json!({
        "schema_version": dto::CONTROL_API_SCHEMA_VERSION,
        "upgrading": true
    })
}

/// Story 24-2: the refusal where the OS has no hand-over.
fn upgrade_available(supported: bool) -> ApiResult<()> {
    if supported {
        return Ok(());
    }
    Err(ApiError::conflict_with_code(
        "upgrade-unsupported",
        "an in-place upgrade is not available on this operating system yet; restart the host \
         instead",
    ))
}

/// `POST /v0/host/upgrade` (story 24-2, Operator bearer only): hand this
/// Service Host over in place to a fresh copy of its binary — the one now
/// on disk, after an upgrade. Answers `202` once the request is taken;
/// the host then launches its successor and hands over to it, and the
/// successor's `control.json` names the new host. `409
/// upgrade-unsupported` where the OS has no handoff transport.
pub(crate) async fn host_upgrade(
    State(state): State<ApiState>,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    upgrade_available(hekma_engine::handoff::supported())?;
    state.upgrade.notify_one();
    Ok((StatusCode::ACCEPTED, Json(upgrade_accepted())))
}

/// Proxy listens (`url`, `port`), or why it is not running (`error`).
pub(crate) async fn proxy_show(
    State(state): State<ApiState>,
) -> ApiResult<Json<dto::ProxyDocument>> {
    let settings = state.engine.proxy_settings().await?;
    Ok(Json(proxy_document(&state, settings)))
}

/// `PATCH /v0/proxy` (story 21-8, Operator bearer only) — turn the
/// outbound identity headers on or off: stored, published before this
/// answers, so the very next forwarded call follows it. Answers the
/// effective settings.
pub(crate) async fn proxy_update(
    State(state): State<ApiState>,
    ApiJson(request): ApiJson<dto::ProxySettingsRequest>,
) -> ApiResult<Json<dto::ProxyDocument>> {
    let settings = state
        .engine
        .set_proxy_identity_headers(request.identity_headers)
        .await?;
    Ok(Json(proxy_document(&state, settings)))
}

/// `GET /v0/retention` (story 24-4, Operator bearer only) — the two
/// retention windows and what compaction has done.
pub(crate) async fn retention_show(
    State(state): State<ApiState>,
) -> ApiResult<Json<dto::RetentionDocument>> {
    let view = state
        .engine
        .retention()
        .await
        .map_err(hekma_engine::RetentionError::Store)?;
    Ok(Json(dto::RetentionDocument::of(view)))
}

/// `PUT /v0/retention` (story 24-4, Operator bearer only) — change one or
/// both windows (1 to 3650 days; otherwise `400 invalid-retention`). A body
/// the extractor rejects (a negative or non-integer window, a wrong type, an
/// unknown field, malformed JSON) keeps its own status (422, 400 or 415) and
/// carries the same `invalid-retention` code, so a client reads one code for
/// every refused change. The Run window moves the listing's ended-Run cutoff
/// and the compaction pass together.
pub(crate) async fn retention_update(
    State(state): State<ApiState>,
    request: Result<ApiJson<dto::RetentionRequest>, ApiError>,
) -> ApiResult<Json<dto::RetentionDocument>> {
    let ApiJson(request) = request.map_err(|err| err.with_code("invalid-retention"))?;
    let view = state
        .engine
        .set_retention(hekma_engine::RetentionChange {
            run_retention_days: request.run_retention_days,
            calls_retention_days: request.calls_retention_days,
        })
        .await?;
    Ok(Json(dto::RetentionDocument::of(view)))
}

/// `GET /v0/sweep` (Operator bearer only) — the Lease sweeper's settings in
/// force: the idle-to-silent window, the silent-to-end window and the scope.
pub(crate) async fn sweep_show(
    State(state): State<ApiState>,
) -> ApiResult<Json<dto::SweepDocument>> {
    let settings = state
        .engine
        .lease_settings()
        .await
        .map_err(hekma_engine::LeaseSettingsError::Store)?;
    Ok(Json(dto::SweepDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        settings,
    }))
}

/// `PATCH /v0/sweep` (Operator bearer only) — change any of the sweep's
/// windows (between the sweep interval and 30 days) and scope; otherwise
/// `400 invalid-sweep`. The sweeper reads the stored settings at its next
/// tick, at most the sweep interval away. Answers the settings in force.
pub(crate) async fn sweep_update(
    State(state): State<ApiState>,
    ApiJson(request): ApiJson<dto::SweepRequest>,
) -> ApiResult<Json<dto::SweepDocument>> {
    let sweep_scope = request
        .sweep_scope
        .as_deref()
        .map(|raw| {
            hekma_engine::SweepScope::from_wire(raw).ok_or_else(|| {
                ApiError::invalid_body(format!(
                    "sweep_scope: `{raw}` is not a sweep scope — use wire or wire-and-children"
                ))
                .with_code("invalid-sweep")
            })
        })
        .transpose()?;
    let settings = state
        .engine
        .set_lease_settings(hekma_engine::LeaseSettingsChange {
            wire_inactivity_secs: request.wire_inactivity_secs,
            silent_window_secs: request.silent_window_secs,
            sweep_scope,
        })
        .await?;
    Ok(Json(dto::SweepDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        settings,
    }))
}

fn proxy_document(state: &ApiState, settings: hekma_engine::ProxySettings) -> dto::ProxyDocument {
    let info = state.engine.metering_proxy();
    dto::ProxyDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        running: info.is_some(),
        url: info.as_ref().map(|info| info.url.clone()),
        port: info.as_ref().map(|info| info.port),
        bind: info.as_ref().map(|info| info.bind.to_string()),
        tls: info.as_ref().is_some_and(|info| info.tls),
        public_url: info.as_ref().and_then(|info| info.public_url.clone()),
        error: state.engine.metering_proxy_error(),
        identity_headers: settings.identity_headers,
        stored_identity_headers: settings.stored_identity_headers,
        forced_by_flag: settings.forced_by_flag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Cites int-0fwpsp#ac4
    #[test]
    fn a_committed_verb_whose_read_back_fails_is_still_an_act() {
        let document = acted(
            "run_A",
            "demo",
            Err(ApiError::new(
                super::super::error::ApiErrorKind::Internal,
                "the Fleet read failed".to_string(),
            )),
            None,
        );
        assert_eq!(document.run_id, "run_A");
        assert!(document.instance.is_none());
        let wire = serde_json::to_value(&document).unwrap();
        assert!(wire.get("instance").is_none(), "{wire}");
        assert!(wire.get("error").is_none(), "{wire}");
        // It keeps the agent's name, and says nothing about calls.
        assert_eq!(wire["agent"], "demo", "{wire}");
        assert!(wire.get("acts_on").is_none(), "{wire}");
    }

    #[tokio::test]
    async fn an_upgrade_request_is_accepted_and_reaches_the_serve_loop() {
        let (state, _shutdown) = super::super::test_support::quiet_api_state();
        let refused = upgrade_available(false).unwrap_err();
        assert!(refused
            .error_object()
            .to_string()
            .contains("upgrade-unsupported"));
        if !hekma_engine::handoff::supported() {
            return;
        }
        let upgrade = std::sync::Arc::clone(&state.upgrade);
        let waiting = tokio::spawn(async move { upgrade.notified().await });
        tokio::task::yield_now().await;
        let (status, Json(body)) = host_upgrade(State(state)).await.unwrap();
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body["upgrading"], true);
        tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
            .await
            .expect("the serve loop was told")
            .unwrap();
    }

    /// Every lifecycle verb's past tense with a distinct index per arm: the
    /// index, what [`past_tense`] answers, and the wording the table
    /// declares for it. The exhaustive `match` ties this table to the enum
    /// itself: a verb added later fails THIS compilation until it is mapped
    /// — and declares its past tense beside its index — so no verb's
    /// wording ships unpinned (the `ALL_COVERS` shape in the engine's
    /// governance tests).
    fn every_past_tense(
        verb: hekma_engine::RunLifecycleVerb,
    ) -> (usize, &'static str, &'static str) {
        use hekma_engine::RunLifecycleVerb as Verb;
        match verb {
            Verb::Stop => (0, past_tense(Verb::Stop), "stopped"),
            Verb::Pause => (1, past_tense(Verb::Pause), "paused"),
            Verb::Resume => (2, past_tense(Verb::Resume), "resumed"),
            Verb::Drain => (3, past_tense(Verb::Drain), "drained"),
        }
    }

    /// Every lifecycle verb as serde itself lists them: the derived
    /// deserializer names every variant in its unknown-variant error, so the
    /// listing cannot go stale when the enum grows — unlike a hand-written
    /// one. The parse depends on serde_json's exact error wording (the
    /// ` at line ` suffix cut, the `expected` separator, the backtick-quoted
    /// segments), so a rewording surfaces here as a red assert, not a gap.
    fn every_lifecycle_verb_from_serde() -> Vec<hekma_engine::RunLifecycleVerb> {
        let err = serde_json::from_str::<hekma_engine::RunLifecycleVerb>("\"__not_a_verb__\"")
            .expect_err("the sentinel verb must fail to deserialize");
        let message = err.to_string();
        let message = &message[..message.find(" at line ").unwrap_or(message.len())];
        let (_, listed) = message
            .rsplit_once("expected")
            .expect("the unknown-variant error names the expected verbs");
        listed
            .split('`')
            .skip(1)
            .step_by(2)
            .map(|wire| {
                serde_json::from_str(&format!("\"{wire}\""))
                    .expect("serde's own listing must deserialize")
            })
            .collect()
    }

    #[test]
    fn the_past_tense_names_every_lifecycle_verb() {
        // Sweep every verb serde knows through the exhaustive table: each
        // reads back in the past tense the table declares, and the arm
        // indices cover 0..N exactly once — a verb added to the enum takes
        // the next index, and cannot skip the sweep.
        let verbs = every_lifecycle_verb_from_serde();
        assert!(verbs.len() > 1, "serde must list the lifecycle verbs");
        let mut indices: Vec<usize> = verbs
            .iter()
            .map(|verb| {
                let (index, past, expected) = every_past_tense(*verb);
                assert_eq!(
                    past, expected,
                    "the past tense must equal the wording the table declares"
                );
                index
            })
            .collect();
        indices.sort_unstable();
        let count = verbs.len();
        assert_eq!(
            indices,
            (0..count).collect::<Vec<_>>(),
            "every arm index 0..N exactly once: a new verb takes the next index"
        );
    }

    /// A top-level wire Run (a binding's Run) with no children yet, written
    /// straight into the store as the proxy would have.
    fn seed_wire_run(base: &std::path::Path, run_id: &str) {
        let conn = rusqlite::Connection::open(base.join("state.db")).unwrap();
        conn.execute_batch(&format!(
            "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
             process_owner, created_at, updated_at) \
             VALUES ('{run_id}', 'wire', 1, 'active', '', 0, 't', 't')"
        ))
        .unwrap();
    }

    /// Open a Run under `parent`, as `POST /v0/runs` does.
    async fn opened(state: &ApiState, parent: hekma_engine::RunParent) -> String {
        state
            .engine
            .open_child_run(ChildRunRequest::under(parent))
            .await
            .unwrap()
            .record
            .run_id
            .to_string()
    }

    async fn under(state: &ApiState, parent: &str) -> String {
        opened(
            state,
            RunParent::Run(hekma_engine::RunId::from_wire(parent)),
        )
        .await
    }

    /// Each result as `(run, outcome, error code)`.
    fn answers(results: &[dto::ActResult]) -> Vec<(String, String, Option<String>)> {
        results
            .iter()
            .map(|result| {
                let code = result
                    .error
                    .as_ref()
                    .and_then(|error| error["code"].as_str())
                    .map(str::to_string);
                (result.run_id.clone(), result.outcome.clone(), code)
            })
            .collect()
    }

    fn done(run: &str, past: &str) -> (String, String, Option<String>) {
        (run.to_string(), past.to_string(), None)
    }

    fn ended(run: &str) -> (String, String, Option<String>) {
        (
            run.to_string(),
            "refused".to_string(),
            Some("run-ended".to_string()),
        )
    }

    // Cites int-rd9ajj#ac1
    #[tokio::test]
    async fn a_set_stop_or_drain_reports_what_its_own_parent_ended_as_done() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        for (turn, verb) in [Verb::Stop, Verb::Drain].into_iter().enumerate() {
            // Both orders: the parent's turn first, and the deepest first.
            for (way, order) in [[0, 1, 2, 3], [3, 2, 1, 0]].into_iter().enumerate() {
                let parent = format!("run_P{turn}{way}");
                seed_wire_run(root.path(), &parent);
                let child = under(&state, &parent).await;
                let grandchild = under(&state, &child).await;
                // Ended before the act: its own refusal, as ever.
                let earlier = under(&state, &parent).await;
                state.engine.close_run(&earlier).await.unwrap();
                let set = [parent.clone(), child.clone(), grandchild.clone(), earlier];
                let results = act_set(
                    &state,
                    verb,
                    &set,
                    None,
                    None,
                    Drive::InOrder(order.to_vec()),
                )
                .await;
                let past = past_tense(verb);
                assert_eq!(
                    answers(&results),
                    vec![
                        done(&set[0], past),
                        done(&set[1], past),
                        done(&set[2], past),
                        ended(&set[3]),
                    ],
                    "{verb:?} {order:?}"
                );
                // A single Run's verb on one the set ended still refuses.
                let single = act_one(&state, verb, &grandchild, None, None).await;
                let Err(single) = single else {
                    panic!("an ended Run takes no verb of its own");
                };
                assert_eq!(single.error_object()["code"], "run-ended");
            }
        }
        // A member between the two that the set did not select.
        seed_wire_run(root.path(), "run_TOP");
        let middle = under(&state, "run_TOP").await;
        let leaf = under(&state, &middle).await;
        let set = ["run_TOP".to_string(), leaf];
        let results = act_set(
            &state,
            Verb::Stop,
            &set,
            None,
            None,
            Drive::InOrder(vec![0, 1]),
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![done(&set[0], "stopped"), done(&set[1], "stopped")]
        );
    }

    // Cites int-tmzkm9#ac1
    // Cites int-tmzkm9#ac2
    // Cites int-tmzkm9#ac3
    // Cites int-tmzkm9#ac4
    #[tokio::test]
    async fn an_operators_stop_or_drain_of_a_run_with_no_process_names_it_as_the_end_cause() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        async fn cause(state: &ApiState, run_id: &str) -> String {
            let view = state.engine.run(run_id).await.unwrap();
            view.record.end_cause.unwrap_or_default()
        }
        for (verb, word) in [(Verb::Stop, "stopped"), (Verb::Drain, "drained")] {
            // The per-Run route: the Run it names, and the one beneath it.
            let named = format!("run_ONE_{word}");
            seed_wire_run(root.path(), &named);
            let child = under(&state, &named).await;
            assert!(act_one(&state, verb, &named, None, None).await.is_ok());
            assert_eq!(cause(&state, &named).await, word);
            assert_eq!(cause(&state, &child).await, "parent-ended");

            // The set form. A Run the set also holds ends by whichever act
            // reaches it first: the one above it, or its own.
            for (way, order, child_cause) in [(0, [0, 1], "parent-ended"), (1, [1, 0], word)] {
                let parent = format!("run_SET_{word}{way}");
                seed_wire_run(root.path(), &parent);
                let child = under(&state, &parent).await;
                let set = [parent.clone(), child.clone()];
                let drive = Drive::InOrder(order.to_vec());
                let results = act_set(&state, verb, &set, None, None, drive).await;
                assert_eq!(
                    answers(&results),
                    vec![done(&parent, word), done(&child, word)]
                );
                assert_eq!(cause(&state, &parent).await, word);
                assert_eq!(cause(&state, &child).await, child_cause);
            }

            // `pause` and `resume` end no Run.
            for never in [Verb::Pause, Verb::Resume] {
                let refused = state.engine.end_run_for_verb(&child, never, "operator");
                let refused = refused.await;
                assert!(
                    matches!(refused, Err(hekma_engine::RunError::Invalid { .. })),
                    "{never:?}"
                );
            }

            // A close is a close, not a stop.
            let closed = format!("run_CLOSE_{word}");
            seed_wire_run(root.path(), &closed);
            state.engine.close_run(&closed).await.unwrap();
            assert_eq!(cause(&state, &closed).await, "closed");
        }
    }

    // Cites int-rd9ajj#ac1
    #[tokio::test]
    async fn a_set_whose_member_ended_by_some_other_hand_still_refuses_it() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        // Planned, then ended by another hand before any member's turn: the
        // parent's own act refuses, so the child's refusal stands too.
        seed_wire_run(root.path(), "run_P");
        let child = under(&state, "run_P").await;
        let set = ["run_P".to_string(), child];
        for run_id in &set {
            let planned = state.engine.plan_run_verb(run_id, Verb::Stop).await;
            assert!(planned.is_ok(), "open when the act begins");
        }
        state.engine.close_run("run_P").await.unwrap();
        let mut turns = Vec::new();
        for run_id in &set {
            turns.push(member(&state, Verb::Stop, run_id, None, None, None).await);
        }
        let results = settle(&state, Verb::Stop, &set, &[true, true], turns).await;
        assert_eq!(answers(&results), vec![ended(&set[0]), ended(&set[1])]);

        // The same with the parent outside the set: another member's success
        // says nothing about this one.
        seed_wire_run(root.path(), "run_Q");
        seed_wire_run(root.path(), "run_OTHER");
        let child = under(&state, "run_Q").await;
        let set = ["run_OTHER".to_string(), child];
        state.engine.close_run("run_Q").await.unwrap();
        let mut turns = Vec::new();
        for run_id in &set {
            turns.push(member(&state, Verb::Stop, run_id, None, None, None).await);
        }
        let results = settle(&state, Verb::Stop, &set, &[true, true], turns).await;
        assert_eq!(
            answers(&results),
            vec![done(&set[0], "stopped"), ended(&set[1])]
        );
    }

    // Cites int-rd9ajj#ac1
    #[tokio::test]
    async fn only_a_run_ended_refusal_is_ever_settled_as_done() {
        // The set's parent ended the child, but the child's own act failed
        // some other way (the host could not carry it out, or its task did
        // not complete): that failure is its answer.
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        seed_wire_run(root.path(), "run_P");
        let child = under(&state, "run_P").await;
        let parent = member(&state, Verb::Stop, "run_P", None, None, None).await;
        let broken = ApiError::new(
            super::super::error::ApiErrorKind::Internal,
            "the act on this Run did not complete",
        );
        let set = ["run_P".to_string(), child];
        let results = settle(
            &state,
            Verb::Stop,
            &set,
            &[true, true],
            vec![parent, Err(broken)],
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![
                done(&set[0], "stopped"),
                (set[1].clone(), "refused".to_string(), None),
            ]
        );
    }

    // Cites int-rd9ajj#ac1
    #[tokio::test]
    async fn a_run_closed_by_another_hand_in_between_is_not_this_sets_doing() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        seed_wire_run(root.path(), "run_TOP");
        let middle = under(&state, "run_TOP").await;
        let leaf = under(&state, &middle).await;
        // The set holds the top and the leaf. After the plan another client
        // closes the Run between, which the set did not select.
        let set = ["run_TOP".to_string(), leaf];
        state.engine.close_run(&middle).await.unwrap();
        let mut turns = Vec::new();
        for run_id in &set {
            turns.push(member(&state, Verb::Stop, run_id, None, None, None).await);
        }
        let results = settle(&state, Verb::Stop, &set, &[true, true], turns).await;
        assert_eq!(
            answers(&results),
            vec![done(&set[0], "stopped"), ended(&set[1])]
        );
    }

    /// The answer of an act that succeeded on a Run's calls.
    fn succeeded(run_id: &str) -> dto::RunActDocument {
        dto::RunActDocument {
            schema_version: dto::CONTROL_API_SCHEMA_VERSION,
            run_id: run_id.to_string(),
            instance: None,
            acts_on: Some(dto::ACTS_ON_CALLS),
            agent: None,
            completed: None,
            waited_ms: None,
            still_parked: None,
        }
    }

    // Cites int-rd9ajj#ac1
    #[tokio::test]
    async fn every_step_that_can_meet_the_ended_run_settles_the_same() {
        // The parent's act can land before the member's plan, or between
        // the plan and its act (one job: the reject and the end). Either
        // refuses the member's own act `run-ended`.
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        seed_wire_run(root.path(), "run_P");
        let child = under(&state, "run_P").await;
        let parent = member(&state, Verb::Stop, "run_P", None, None, None).await;
        let planned = state.engine.plan_run_verb(&child, Verb::Stop).await;
        let acted = state
            .engine
            .end_run_for_verb(&child, Verb::Stop, "operator")
            .await;
        let set = ["run_P".to_string(), child.clone()];
        for refusal in [
            ApiError::from(planned.expect_err("ended")),
            ApiError::from(acted.expect_err("ended")),
        ] {
            assert_eq!(refusal.error_object()["code"], "run-ended");
            let turns = vec![Ok(succeeded("run_P")), Err(refusal)];
            let results = settle(&state, Verb::Stop, &set, &[true, true], turns).await;
            assert_eq!(
                answers(&results),
                vec![done(&set[0], "stopped"), done(&set[1], "stopped")]
            );
        }
        assert!(parent.is_ok());
        // `pause` and `resume` end no Run, so they settle nothing.
        let turns = vec![
            Ok(succeeded("run_P")),
            Err(ApiError::from(hekma_engine::RunError::RunEnded {
                run_id: child,
            })),
        ];
        let results = settle(&state, Verb::Pause, &set, &[true, true], turns).await;
        assert_eq!(
            answers(&results),
            vec![done(&set[0], "paused"), ended(&set[1])]
        );
    }

    /// Hold a Run's model calls, as the Operator does.
    async fn hold(state: &ApiState, run_id: &str) {
        state
            .engine
            .set_disposition(run_id, hekma_engine::DispositionVerb::Hold, "operator")
            .await
            .unwrap();
    }

    /// Each result's `still_parked`, in set order.
    fn parked(results: &[dto::ActResult]) -> Vec<Option<String>> {
        results
            .iter()
            .map(|result| result.still_parked.clone())
            .collect()
    }

    // Cites int-sm5vxj#ac1
    #[tokio::test]
    async fn a_set_resume_does_not_tell_a_run_it_stays_parked_for_a_hold_the_set_lifts() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        // Both orders: the child acts before the parent (the stale case), and
        // after it.
        for (way, order) in [[0, 1], [1, 0]].into_iter().enumerate() {
            let parent = format!("run_P{way}");
            seed_wire_run(root.path(), &parent);
            let child = under(&state, &parent).await;
            hold(&state, &parent).await;
            hold(&state, &child).await;
            let set = [child.clone(), parent.clone()];
            let results = act_set(
                &state,
                Verb::Resume,
                &set,
                None,
                None,
                Drive::InOrder(order.to_vec()),
            )
            .await;
            assert_eq!(
                answers(&results),
                vec![done(&child, "resumed"), done(&parent, "resumed")],
                "{order:?}"
            );
            // Both resumed, so nothing parks the child's calls.
            assert_eq!(parked(&results), vec![None, None], "{order:?}");
            let child_now = state.engine.run(&child).await.unwrap();
            assert_eq!(child_now.record.status.as_str(), "active", "{order:?}");
        }
        // A Run whose parent the set leaves held still says why.
        seed_wire_run(root.path(), "run_ABOVE");
        let below = under(&state, "run_ABOVE").await;
        hold(&state, "run_ABOVE").await;
        hold(&state, &below).await;
        let results = act_set(
            &state,
            Verb::Resume,
            std::slice::from_ref(&below),
            None,
            None,
            Drive::InOrder(vec![0]),
        )
        .await;
        let why = results[0].still_parked.as_deref().expect("still parked");
        assert!(why.contains("a Run above it is held"), "{why}");
        // A Run held only by its held parent has nothing of its own to
        // resume: the plan refuses it, and the refusal stands, though its
        // calls really are parked.
        seed_wire_run(root.path(), "run_TOP");
        let held_by_parent = under(&state, "run_TOP").await;
        hold(&state, "run_TOP").await;
        assert!(state.engine.parked_now(&held_by_parent).await.is_some());
        let results = act_set(
            &state,
            Verb::Resume,
            std::slice::from_ref(&held_by_parent),
            None,
            None,
            Drive::InOrder(vec![0]),
        )
        .await;
        assert_eq!(results[0].outcome, "refused");
        assert!(results[0].error.is_some());
        assert_eq!(parked(&results), vec![None]);
    }

    /// A Run opened under `parent` with a Run Key of its own.
    async fn keyed_child(state: &ApiState, parent: &str) -> String {
        let opened = state
            .engine
            .open_child_run_as(
                hekma_engine::RunActor::Operator,
                ChildRunRequest {
                    issue_credentials: true,
                    ..ChildRunRequest::under(RunParent::Run(hekma_engine::RunId::from_wire(parent)))
                },
            )
            .await
            .unwrap();
        opened.view.record.run_id.to_string()
    }

    /// A Run opened under `parent` with a Run Key of its own, then revoked:
    /// it reaches the proxy by nothing, so a `release` or a `reroute --off`
    /// of it answers a qualifier.
    async fn revoked_key_child(state: &ApiState, parent: &str) -> String {
        let child = keyed_child(state, parent).await;
        state.engine.revoke_run_keys(&child, false).await.unwrap();
        child
    }

    // Cites int-jf9y6t#ac1
    #[tokio::test]
    async fn a_set_release_listing_a_child_first_words_its_qualifier_after_the_set_has_acted() {
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        seed_wire_run(root.path(), "run_P");
        let child = revoked_key_child(&state, "run_P").await;
        // The child reaches the proxy by nothing; the parent's wire path
        // lets the Operator hold it.
        rusqlite::Connection::open(root.path().join("state.db"))
            .unwrap()
            .execute("UPDATE runs SET wire_path = 0 WHERE run_id = ?1", [&child])
            .unwrap();
        hold(&state, "run_P").await;
        // Alone, the release of the child leaves the parent's hold standing.
        let alone = state
            .engine
            .plan_disposition(&child, hekma_engine::DispositionVerb::Release)
            .await
            .unwrap()
            .1
            .unwrap();
        assert!(
            alone.contains("held too, by the hold on Run `run_P` above it"),
            "{alone}"
        );
        // Listed first, the child acts while the parent is still held; the
        // set then releases the parent, and the row says what stands now.
        let results = disposition_set(
            &state,
            "release",
            |_| hekma_engine::DispositionVerb::Release,
            None,
            vec![child.clone(), "run_P".to_string()],
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![done(&child, "unchanged"), done("run_P", "released")]
        );
        let said = results[0].qualifier.as_deref().expect("a qualifier");
        assert!(
            said.ends_with(
                "no Operator hold or agent pause stands on it or above it, so none parks calls \
                 made later with a new Run Key"
            ),
            "{said}"
        );
        // A `reroute --off` over a set leaves holds as they are: the parent
        // is held again, and the child's row names its hold.
        hold(&state, "run_P").await;
        let results = disposition_set(
            &state,
            "reroute",
            |_| hekma_engine::DispositionVerb::Reroute(None),
            None,
            vec![child.clone(), "run_P".to_string()],
        )
        .await;
        let said = results[0].qualifier.as_deref().expect("a qualifier");
        assert!(
            said.contains("held too, by the hold on Run `run_P` above it"),
            "{said}"
        );
    }

    // Cites int-jf9y6t#ac1
    #[tokio::test]
    async fn a_set_release_words_a_child_from_the_holds_left_when_the_replan_would_refuse_it() {
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        // G holds P holds C, and C holds itself. G is outside the set.
        seed_wire_run(root.path(), "run_G");
        let middle = under(&state, "run_G").await;
        let child = keyed_child(&state, &middle).await;
        hold(&state, "run_G").await;
        hold(&state, &middle).await;
        hold(&state, &child).await;
        // C's key is revoked and its wire path gone: only a hold can park it.
        state.engine.revoke_run_keys(&child, false).await.unwrap();
        rusqlite::Connection::open(root.path().join("state.db"))
            .unwrap()
            .execute("UPDATE runs SET wire_path = 0 WHERE run_id = ?1", [&child])
            .unwrap();
        // A release set that lists C first and then P: C's act leaves P and
        // G held; P's act then releases P, and C, still held by G, is a Run
        // the release planner refuses ("held by its ancestor"). Its row
        // still says what holds it now: G alone.
        let results = disposition_set(
            &state,
            "release",
            |_| hekma_engine::DispositionVerb::Release,
            None,
            vec![child.clone(), middle.clone()],
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![done(&child, "released"), done(&middle, "released")]
        );
        let said = results[0].qualifier.as_deref().expect("a qualifier");
        assert!(
            said.ends_with(
                "held too, by the hold on Run `run_G` above it (lifted by `hekma release run_G`)"
            ) && !said.contains(&middle),
            "{said}"
        );
    }

    // Cites int-sm5vxj#ac2
    #[tokio::test]
    async fn a_set_release_listing_a_child_first_does_not_tell_it_a_parent_the_set_releases_is_held(
    ) {
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        seed_wire_run(root.path(), "run_P");
        let child = under(&state, "run_P").await;
        hold(&state, "run_P").await;
        hold(&state, &child).await;
        // A Run the engine refuses the verb for keeps its refusal.
        let set = vec![
            child.clone(),
            "run_P".to_string(),
            "run_MISSING".to_string(),
        ];
        let results = disposition_set(
            &state,
            "release",
            |_| hekma_engine::DispositionVerb::Release,
            None,
            set,
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![
                done(&child, "released"),
                done("run_P", "released"),
                (
                    "run_MISSING".to_string(),
                    "refused".to_string(),
                    Some("run-not-found".to_string())
                ),
            ]
        );
        assert_eq!(parked(&results), vec![None, None, None]);
        // The same set with the parent left held: the child says why.
        seed_wire_run(root.path(), "run_Q");
        let inner = under(&state, "run_Q").await;
        hold(&state, "run_Q").await;
        hold(&state, &inner).await;
        let results = disposition_set(
            &state,
            "release",
            |_| hekma_engine::DispositionVerb::Release,
            None,
            vec![inner],
        )
        .await;
        let why = results[0].still_parked.as_deref().expect("still parked");
        assert!(why.contains("a Run above it is held"), "{why}");
        // A Run held only by its held parent has no hold of its own to
        // release: the engine refuses it, and the refusal stands, though its
        // calls really are parked.
        seed_wire_run(root.path(), "run_TOP");
        let held_by_parent = under(&state, "run_TOP").await;
        hold(&state, "run_TOP").await;
        assert!(state.engine.parked_now(&held_by_parent).await.is_some());
        let results = disposition_set(
            &state,
            "release",
            |_| hekma_engine::DispositionVerb::Release,
            None,
            vec![held_by_parent],
        )
        .await;
        assert_eq!(results[0].outcome, "refused");
        assert!(results[0].error.is_some());
        assert_eq!(parked(&results), vec![None]);
    }

    /// A held Run, a Run under it and one under that, the lower two held only
    /// by the top one (opened before its hold, so the hold cascaded to them).
    async fn held_chain(state: &ApiState, base: &std::path::Path, top: &str) -> [String; 3] {
        seed_wire_run(base, top);
        let middle = under(state, top).await;
        let leaf = under(state, &middle).await;
        hold(state, top).await;
        [top.to_string(), middle, leaf]
    }

    /// Every ordering of three positions.
    const ORDERS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];

    // Cites int-2278v7#ac1
    #[tokio::test]
    async fn a_set_resume_lifts_a_child_held_only_by_a_run_the_set_resumes() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        // Two levels, both set orders, and either member acting first.
        for (way, listed) in [[0, 1], [1, 0]].into_iter().enumerate() {
            for (turn, drive) in [[0, 1], [1, 0]].into_iter().enumerate() {
                let chain = held_chain(&state, root.path(), &format!("run_R2_{way}{turn}")).await;
                let child = chain[1].clone();
                assert!(
                    state.engine.parked_now(&child).await.is_some(),
                    "the child is held only by its parent"
                );
                let set = [listed[0], listed[1]].map(|at| chain[at].clone());
                let results = act_set(
                    &state,
                    Verb::Resume,
                    &set,
                    None,
                    None,
                    Drive::InOrder(drive.to_vec()),
                )
                .await;
                assert_eq!(
                    answers(&results),
                    set.iter().map(|id| done(id, "resumed")).collect::<Vec<_>>(),
                    "{listed:?} {drive:?}"
                );
                assert_eq!(parked(&results), vec![None, None], "{listed:?} {drive:?}");
                let now = state.engine.run(&child).await.unwrap();
                assert_eq!(now.record.status.as_str(), "active", "{listed:?} {drive:?}");
            }
        }
        // Three levels: a Run held by its grandparent and the one between.
        for (way, listed) in ORDERS.into_iter().enumerate() {
            for (turn, drive) in ORDERS.into_iter().enumerate() {
                let chain = held_chain(&state, root.path(), &format!("run_R3_{way}{turn}")).await;
                let set = listed.map(|at| chain[at].clone());
                let results = act_set(
                    &state,
                    Verb::Resume,
                    &set,
                    None,
                    None,
                    Drive::InOrder(drive.to_vec()),
                )
                .await;
                assert_eq!(
                    answers(&results),
                    set.iter().map(|id| done(id, "resumed")).collect::<Vec<_>>(),
                    "{listed:?} {drive:?}"
                );
                for id in &chain {
                    let now = state.engine.run(id).await.unwrap();
                    assert_eq!(now.record.status.as_str(), "active", "{listed:?} {drive:?}");
                }
            }
        }
    }

    // Cites int-2278v7#ac2
    #[tokio::test]
    async fn a_set_release_frees_a_child_held_only_by_a_run_the_set_releases() {
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        let release = |state: ApiState, set: Vec<String>| async move {
            disposition_set(
                &state,
                "release",
                |_| hekma_engine::DispositionVerb::Release,
                None,
                set,
            )
            .await
        };
        // Two levels, the parent listed first and the child listed first.
        for (way, listed) in [[0, 1], [1, 0]].into_iter().enumerate() {
            let chain = held_chain(&state, root.path(), &format!("run_L2_{way}")).await;
            let set: Vec<String> = listed.iter().map(|at| chain[*at].clone()).collect();
            let results = release(state.clone(), set.clone()).await;
            assert_eq!(
                answers(&results),
                set.iter()
                    .map(|id| done(id, "released"))
                    .collect::<Vec<_>>(),
                "{listed:?}"
            );
            assert_eq!(parked(&results), vec![None, None], "{listed:?}");
            let now = state.engine.run(&chain[1]).await.unwrap();
            assert_eq!(now.record.status.as_str(), "active", "{listed:?}");
        }
        // Three levels, every order.
        for (way, listed) in ORDERS.into_iter().enumerate() {
            let chain = held_chain(&state, root.path(), &format!("run_L3_{way}")).await;
            let set: Vec<String> = listed.iter().map(|at| chain[*at].clone()).collect();
            let results = release(state.clone(), set.clone()).await;
            assert_eq!(
                answers(&results),
                set.iter()
                    .map(|id| done(id, "released"))
                    .collect::<Vec<_>>(),
                "{listed:?}"
            );
            for id in &chain {
                let now = state.engine.run(id).await.unwrap();
                assert_eq!(now.record.status.as_str(), "active", "{listed:?}");
            }
        }
        // The holder outside the set: still refused, whichever Runs listed.
        let chain = held_chain(&state, root.path(), "run_L_OUT").await;
        let set = vec![chain[2].clone(), chain[1].clone()];
        let results = release(state.clone(), set.clone()).await;
        assert_eq!(
            answers(&results),
            set.iter()
                .map(|id| (
                    id.clone(),
                    "refused".to_string(),
                    Some("verb-unavailable".to_string())
                ))
                .collect::<Vec<_>>()
        );
    }

    // Cites int-2278v7#ac4
    #[tokio::test]
    async fn the_dry_run_plans_a_child_its_set_lifts_the_holder_of_as_acting() {
        use hekma_engine::{DispositionVerb, RunLifecycleVerb as Verb};
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        let [top, middle, leaf] = held_chain(&state, root.path(), "run_DRY").await;
        // Alone, the child is refused, naming the Run above that holds it.
        let alone = state.engine.plan_run_verb(&middle, Verb::Resume).await;
        assert!(alone.unwrap_err().to_string().contains(&top));
        // With its holder in the set it plans as acting, for `resume` and
        // `release`, and so does the Run beneath it, the Run between not
        // being a member.
        for members in [
            vec![top.clone(), middle.clone()],
            vec![top.clone(), leaf.clone()],
        ] {
            for run in &members[1..] {
                let planned = state
                    .engine
                    .plan_run_verb_in_set(run, Verb::Resume, &members)
                    .await;
                assert_eq!(planned.unwrap().run_id.as_str(), run);
                let planned = state
                    .engine
                    .plan_disposition_in_set(run, DispositionVerb::Release, &members)
                    .await;
                assert_eq!(planned.unwrap().0.run_id.as_str(), run);
            }
        }
        // A holder outside the set leaves the refusal, however the Runs
        // between are listed.
        for members in [
            vec![middle.clone(), leaf.clone()],
            vec![leaf.clone()],
            Vec::new(),
        ] {
            let planned = state
                .engine
                .plan_run_verb_in_set(&leaf, Verb::Resume, &members)
                .await;
            assert!(planned.unwrap_err().to_string().contains(&top));
            let planned = state
                .engine
                .plan_disposition_in_set(&leaf, DispositionVerb::Release, &members)
                .await;
            assert!(planned.unwrap_err().to_string().contains(&top));
        }
        // A verb that lifts no hold is planned as it ever was.
        let planned = state
            .engine
            .plan_run_verb_in_set(&leaf, Verb::Pause, &[top.clone(), leaf.clone()])
            .await;
        assert!(planned.is_ok());
        // A Run held by nothing above it, and one that does not exist, are
        // planned as they are alone.
        let planned = state
            .engine
            .plan_run_verb_in_set(&top, Verb::Resume, std::slice::from_ref(&top))
            .await;
        assert!(planned.is_ok());
        let planned = state
            .engine
            .plan_run_verb_in_set("run_NONE", Verb::Resume, &[])
            .await;
        assert!(planned.is_err());
    }

    // Cites int-2278v7#ac1
    // Cites int-2278v7#ac3
    #[tokio::test]
    async fn a_set_resume_lifts_a_child_held_by_a_paused_agent_the_set_resumes_but_a_release_does_not(
    ) {
        use hekma_engine::{DispositionVerb, RunLifecycleVerb as Verb};
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("paused", &["--linger-ms", "600000"])
            .guaranteed_on_all_oses("pause")
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        state
            .engine
            .register_with_adapter(
                "paused",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .await
            .unwrap();
        state.engine.start("paused").await.unwrap();
        let first = opened(&state, RunParent::Instance("paused".to_string())).await;
        let owner = state
            .engine
            .run(&first)
            .await
            .unwrap()
            .record
            .parent_run_id
            .unwrap()
            .to_string();
        rusqlite::Connection::open(root.path().join("state.db"))
            .unwrap()
            .execute("UPDATE runs SET wire_path = 1 WHERE run_id = ?1", [&owner])
            .unwrap();
        let inside = under(&state, &owner).await;
        state.engine.pause("paused").await.unwrap();
        let now = state.engine.run(&inside).await.unwrap();
        assert_eq!(now.record.status.as_str(), "held");
        let set = [inside.clone(), owner.clone()];
        // The dry run agrees: a `resume` of the set lifts the child, a
        // `release` of it does not, since only the agent's `resume` does.
        let planned = state
            .engine
            .plan_run_verb_in_set(&inside, Verb::Resume, &set)
            .await;
        assert!(planned.is_ok());
        let planned = state
            .engine
            .plan_disposition_in_set(&inside, DispositionVerb::Release, &set)
            .await;
        assert!(planned.unwrap_err().to_string().contains(&owner));
        // A `release` does not resume an agent: the child is still held by
        // it, and says so.
        let results = disposition_set(
            &state,
            "release",
            |_| DispositionVerb::Release,
            None,
            set.to_vec(),
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![
                (
                    inside.clone(),
                    "refused".to_string(),
                    Some("verb-unavailable".to_string())
                ),
                (owner.clone(), "unchanged".to_string(), None),
            ]
        );
        // A `resume` of both resumes the agent, and the child with it.
        for order in [[0, 1], [1, 0]] {
            if order == [1, 0] {
                state.engine.pause("paused").await.unwrap();
            }
            let results = act_set(
                &state,
                Verb::Resume,
                &set,
                None,
                None,
                Drive::InOrder(order.to_vec()),
            )
            .await;
            assert_eq!(
                answers(&results),
                vec![done(&inside, "resumed"), done(&owner, "resumed")],
                "{order:?}"
            );
            let now = state.engine.run(&inside).await.unwrap();
            assert_eq!(now.record.status.as_str(), "active", "{order:?}");
        }
        // The agent paused and only the child listed: refused, as ever.
        state.engine.pause("paused").await.unwrap();
        let results = act_set(
            &state,
            Verb::Resume,
            std::slice::from_ref(&inside),
            None,
            None,
            Drive::InOrder(vec![0]),
        )
        .await;
        assert_eq!(results[0].outcome, "refused");
        state
            .engine
            .stop("paused", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    /// Start the manifest agent `name` and answer its own Run's id and the id
    /// of a first Run opened inside it (it has no wire path). With `wire`, the
    /// agent's Run gets the wire path an engine-observed one has, so the Runs
    /// opened under it afterwards take the verbs on their calls.
    async fn started_agent(
        state: &ApiState,
        base: &std::path::Path,
        manifest: &std::path::Path,
        name: &str,
        wire: bool,
    ) -> (String, String) {
        hekma_conformance::test_support::ManifestFixture::new(name, &["--linger-ms", "600000"])
            .guaranteed_on_all_oses("pause")
            .guaranteed_on_all_oses("interaction")
            .write(manifest);
        state
            .engine
            .register_with_adapter(name, &AdapterRef::Manifest(manifest.to_path_buf()))
            .await
            .unwrap();
        state.engine.start(name).await.unwrap();
        let first = opened(state, RunParent::Instance(name.to_string())).await;
        let owner = state
            .engine
            .run(&first)
            .await
            .unwrap()
            .record
            .parent_run_id
            .unwrap()
            .to_string();
        if wire {
            rusqlite::Connection::open(base.join("state.db"))
                .unwrap()
                .execute("UPDATE runs SET wire_path = 1 WHERE run_id = ?1", [&owner])
                .unwrap();
        }
        (owner, first)
    }

    async fn status_of(state: &ApiState, run_id: &str) -> String {
        let view = state.engine.run(run_id).await.unwrap();
        view.record.status.as_str().to_string()
    }

    fn refused_with(run: &str, code: &str) -> (String, String, Option<String>) {
        (
            run.to_string(),
            "refused".to_string(),
            Some(code.to_string()),
        )
    }

    // Cites int-2278v7#ac1
    // Cites int-2278v7#ac4
    #[tokio::test]
    async fn a_set_resume_lifts_a_run_with_no_wire_path_held_by_an_agent_the_set_resumes() {
        use hekma_engine::RunLifecycleVerb as Verb;
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        // The Run opened inside the agent is announced: no wire path.
        let (owner, child) =
            started_agent(&state, root.path(), manifest.path(), "nowire", false).await;
        for (way, listed) in [[0, 1], [1, 0]].into_iter().enumerate() {
            state.engine.pause("nowire").await.unwrap();
            assert_eq!(status_of(&state, &child).await, "held", "{way}");
            let members = [child.clone(), owner.clone()];
            let set = [listed[0], listed[1]].map(|at| members[at].clone());
            // The dry run plans it as acting, as the act does.
            let planned = state
                .engine
                .plan_run_verb_in_set(&child, Verb::Resume, &set)
                .await;
            assert!(planned.is_ok(), "{way}");
            let results = act_set(&state, Verb::Resume, &set, None, None, Drive::Concurrent).await;
            assert_eq!(
                answers(&results),
                set.iter().map(|id| done(id, "resumed")).collect::<Vec<_>>(),
                "{listed:?}"
            );
            assert_eq!(status_of(&state, &child).await, "active", "{listed:?}");
            // Its row reads its agent back, as an agent's own Run's does.
            let row =
                serde_json::to_value(&results[listed.iter().position(|at| *at == 0).unwrap()])
                    .unwrap();
            assert_eq!(row["instance"]["name"], "nowire", "{row}");
            assert!(row.get("agent").is_none(), "{row}");
        }
        // Alone, with its agent left paused, it is refused naming the agent's Run.
        state.engine.pause("nowire").await.unwrap();
        let set = [child.clone()];
        let planned = state
            .engine
            .plan_run_verb_in_set(&child, Verb::Resume, &set)
            .await;
        assert!(planned.unwrap_err().to_string().contains(&owner));
        let results = act_set(&state, Verb::Resume, &set, None, None, Drive::Concurrent).await;
        assert_eq!(
            answers(&results),
            vec![refused_with(&child, "verb-unavailable")]
        );
        state
            .engine
            .stop("nowire", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    // Cites int-2278v7#ac3
    // Cites int-2278v7#ac4
    #[tokio::test]
    async fn a_set_leaves_a_child_held_when_a_holder_the_set_lifts_leaves_another_standing() {
        use hekma_engine::{DispositionVerb, RunLifecycleVerb as Verb};
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        let release = |state: ApiState, set: Vec<String>| async move {
            disposition_set(&state, "release", |_| DispositionVerb::Release, None, set).await
        };
        // (a) T holds, M under T holds too, L under M holds nothing of its
        // own. A set of M and L lifts M's hold, but T's stands.
        for (verb, base) in [(Some(Verb::Resume), "run_TA"), (None, "run_TB")] {
            let [top, middle, leaf] = held_chain(&state, root.path(), base).await;
            hold(&state, &middle).await;
            let set = [middle.clone(), leaf.clone()];
            let planned = match verb {
                Some(verb) => state
                    .engine
                    .plan_run_verb_in_set(&leaf, verb, &set)
                    .await
                    .map(|_| ()),
                None => state
                    .engine
                    .plan_disposition_in_set(&leaf, DispositionVerb::Release, &set)
                    .await
                    .map(|_| ()),
            };
            // The dry run and the act name T, the Run that still holds the
            // child once the set has acted, not M, whose hold the set lifts.
            let planned = planned.unwrap_err().to_string();
            assert!(
                planned.contains(&top) && !planned.contains(&middle),
                "{planned}"
            );
            let results = match verb {
                Some(verb) => {
                    act_set(&state, verb, &set, None, None, Drive::InOrder(vec![0, 1])).await
                }
                None => release(state.clone(), set.to_vec()).await,
            };
            let past = if verb.is_some() {
                "resumed"
            } else {
                "released"
            };
            assert_eq!(
                answers(&results),
                vec![done(&middle, past), refused_with(&leaf, "verb-unavailable")]
            );
            let error = results[1].error.as_ref().unwrap()["message"].to_string();
            assert!(error.contains(&top) && !error.contains(&middle), "{error}");
            assert_eq!(status_of(&state, &leaf).await, "held");
        }
        // A release that lists L before M: L's turn comes while M still holds
        // it, but its row names T, the Run that holds it after the set.
        let [top, middle, leaf] = held_chain(&state, root.path(), "run_TE").await;
        hold(&state, &middle).await;
        let set = vec![leaf.clone(), middle.clone()];
        let results = release(state.clone(), set).await;
        assert_eq!(
            answers(&results),
            vec![
                refused_with(&leaf, "verb-unavailable"),
                done(&middle, "released")
            ]
        );
        let error = results[0].error.as_ref().unwrap()["message"].to_string();
        assert!(error.contains(&top) && !error.contains(&middle), "{error}");
        // With T in the set too, all three are lifted.
        let [top, middle, leaf] = held_chain(&state, root.path(), "run_TC").await;
        hold(&state, &middle).await;
        let set = vec![leaf.clone(), middle.clone(), top.clone()];
        let planned = state
            .engine
            .plan_disposition_in_set(&leaf, DispositionVerb::Release, &set)
            .await;
        assert!(planned.is_ok());
        let results = release(state.clone(), set.clone()).await;
        assert_eq!(
            answers(&results),
            set.iter()
                .map(|id| done(id, "released"))
                .collect::<Vec<_>>()
        );
        assert_eq!(status_of(&state, &leaf).await, "active");
    }

    // Cites int-2278v7#ac3
    // Cites int-2278v7#ac4
    #[tokio::test]
    async fn a_set_resume_leaves_a_child_held_by_an_agents_run_whose_hold_it_does_not_lift() {
        use hekma_engine::{DispositionVerb, RunLifecycleVerb as Verb};
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        let (owner, _) = started_agent(&state, root.path(), manifest.path(), "held", true).await;
        let child = under(&state, &owner).await;
        // An Operator hold on the running agent's own Run holds the Run
        // beneath it.
        hold(&state, &owner).await;
        assert_eq!(status_of(&state, &child).await, "held");
        let set = [owner.clone(), child.clone()];
        // (b) A resume leaves the hold: the running agent is refused, and so
        // is the child, by the dry run and the act.
        let planned = state
            .engine
            .plan_run_verb_in_set(&child, Verb::Resume, &set)
            .await;
        assert!(planned.unwrap_err().to_string().contains(&owner));
        let results = act_set(&state, Verb::Resume, &set, None, None, Drive::Concurrent).await;
        assert_eq!(results[0].outcome, "refused");
        assert_eq!(results[1].outcome, "refused");
        assert_eq!(status_of(&state, &child).await, "held");
        // The same with the agent paused: its resume unpauses it, but never
        // deletes the hold, so the child is refused still.
        state.engine.pause("held").await.unwrap();
        let planned = state
            .engine
            .plan_run_verb_in_set(&child, Verb::Resume, &set)
            .await;
        let planned = planned.unwrap_err().to_string();
        let results = act_set(&state, Verb::Resume, &set, None, None, Drive::Concurrent).await;
        assert_eq!(
            answers(&results),
            vec![
                done(&owner, "resumed"),
                refused_with(&child, "verb-unavailable")
            ]
        );
        assert_eq!(status_of(&state, &child).await, "held");
        // The dry run says what the act says: the agent's Run is held, to be
        // released, not paused, which the set resumes.
        let said = results[1].error.as_ref().unwrap()["message"].as_str();
        assert_eq!(said, Some(planned.as_str()));
        assert!(
            planned.contains(&format!("hekma release {owner}")),
            "{planned}"
        );
        assert!(!planned.contains("hekma agent resume"), "{planned}");
        // A release does lift the hold of an agent's running Run, in either
        // set order, and frees the child.
        for listed in [[0, 1], [1, 0]] {
            if listed == [1, 0] {
                hold(&state, &owner).await;
            }
            let set: Vec<String> = listed
                .iter()
                .map(|at| [owner.clone(), child.clone()][*at].clone())
                .collect();
            let planned = state
                .engine
                .plan_disposition_in_set(&child, DispositionVerb::Release, &set)
                .await;
            assert!(planned.is_ok(), "{listed:?}");
            let results = disposition_set(
                &state,
                "release",
                |_| DispositionVerb::Release,
                None,
                set.clone(),
            )
            .await;
            assert_eq!(
                answers(&results),
                set.iter()
                    .map(|id| done(id, "released"))
                    .collect::<Vec<_>>(),
                "{listed:?}"
            );
            assert_eq!(status_of(&state, &child).await, "active", "{listed:?}");
        }
        state
            .engine
            .stop("held", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    // Cites int-2278v7#ac2
    // Cites int-2278v7#ac3
    // Cites int-2278v7#ac4
    #[tokio::test]
    async fn a_set_release_does_not_free_a_child_held_by_a_paused_agent_but_a_resume_does() {
        use hekma_engine::{DispositionVerb, RunLifecycleVerb as Verb};
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        let (owner, _) = started_agent(&state, root.path(), manifest.path(), "paused2", true).await;
        // G holds under the paused agent's Run, and the child under G.
        let middle = under(&state, &owner).await;
        let child = under(&state, &middle).await;
        state.engine.pause("paused2").await.unwrap();
        hold(&state, &middle).await;
        assert_eq!(status_of(&state, &child).await, "held");
        // (c) A release of G and the child lifts G's hold, but the agent's
        // pause stands: the dry run and the act refuse the child.
        let set = vec![child.clone(), middle.clone()];
        let planned = state
            .engine
            .plan_disposition_in_set(&child, DispositionVerb::Release, &set)
            .await;
        assert!(planned.is_err());
        let results = disposition_set(
            &state,
            "release",
            |_| DispositionVerb::Release,
            None,
            set.clone(),
        )
        .await;
        assert_eq!(
            answers(&results),
            vec![
                refused_with(&child, "verb-unavailable"),
                done(&middle, "released")
            ]
        );
        // The agent's Run in the set does not help: a release never resumes it.
        let set = vec![child.clone(), middle.clone(), owner.clone()];
        let planned = state
            .engine
            .plan_disposition_in_set(&child, DispositionVerb::Release, &set)
            .await;
        assert!(planned.is_err());
        // A resume of all three does: the agent's pause was the only hold
        // left, and its resume lifts the Runs beneath it.
        let planned = state
            .engine
            .plan_run_verb_in_set(&child, Verb::Resume, &set)
            .await;
        assert!(planned.is_ok());
        let results = act_set(&state, Verb::Resume, &set, None, None, Drive::Concurrent).await;
        assert_eq!(
            answers(&results),
            set.iter().map(|id| done(id, "resumed")).collect::<Vec<_>>()
        );
        assert_eq!(status_of(&state, &child).await, "active");
        state
            .engine
            .stop("paused2", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_set_resume_words_an_agents_own_run_from_the_agent_after_the_set_acted() {
        use hekma_engine::RunLifecycleVerb as Verb;
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("racer", &["--linger-ms", "600000"])
            .guaranteed_on_all_oses("pause")
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        state
            .engine
            .register_with_adapter(
                "racer",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .await
            .unwrap();
        state.engine.start("racer").await.unwrap();
        let owner = opened(&state, RunParent::Instance("racer".to_string())).await;
        let owner = state
            .engine
            .run(&owner)
            .await
            .unwrap()
            .record
            .parent_run_id
            .unwrap()
            .to_string();
        state.engine.pause("racer").await.unwrap();
        // The agent's own Run resumes the agent, and nothing parks its calls.
        let set = [owner.clone()];
        let results = act_set(
            &state,
            Verb::Resume,
            &set,
            None,
            None,
            Drive::InOrder(vec![0]),
        )
        .await;
        assert_eq!(answers(&results), vec![done(&owner, "resumed")]);
        assert_eq!(parked(&results), vec![None]);

        // Each way a member can have acted: on the agent (its row read back
        // or not), on its calls, and on neither (nothing to word anew).
        let entry = state.engine.fleet_entry("racer").await.ok();
        let said = |acts_on, instance, agent| dto::RunActDocument {
            acts_on,
            instance,
            agent,
            still_parked: Some("stale".to_string()),
            ..succeeded(&owner)
        };
        let documents = [
            said(None, entry, None),
            said(None, None, Some("racer".to_string())),
            said(None, None, None),
        ];
        let mut words = Vec::new();
        for document in &documents {
            words.push(parked_after_set(&state, document).await);
        }
        // The older sentence never stands in for a fresh one.
        assert_eq!(words, vec![None, None, None]);
        state
            .engine
            .stop("racer", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    // Cites int-fm79jv#ac1
    // Cites int-fm79jv#ac2
    // Cites int-fm79jv#ac3
    #[tokio::test]
    async fn a_resumed_agent_is_told_an_operator_hold_on_its_own_run_still_parks_its_keyed_calls() {
        use hekma_engine::RunLifecycleVerb as Verb;
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("keeper", &["--linger-ms", "600000"])
            .guaranteed_on_all_oses("pause")
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        state
            .engine
            .register_with_adapter(
                "keeper",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .await
            .unwrap();
        state.engine.start("keeper").await.unwrap();
        let child = opened(&state, RunParent::Instance("keeper".to_string())).await;
        let owner = state
            .engine
            .run(&child)
            .await
            .unwrap()
            .record
            .parent_run_id
            .unwrap()
            .to_string();
        let said = format!(
            "calls it makes through the metering proxy, with its Run Key included, stay parked: \
             an Operator hold on its Run `{owner}` holds them (until it is released: \
             `hekma release {owner}`)"
        );
        hold(&state, &owner).await;

        // The instance route, the agent's own Run's route, and a set.
        state.engine.pause("keeper").await.unwrap();
        let Json(document) = resume(State(state.clone()), Path("keeper".to_string()))
            .await
            .unwrap();
        assert_eq!(document.still_parked.as_deref(), Some(said.as_str()));
        state.engine.pause("keeper").await.unwrap();
        let single = act_one(&state, Verb::Resume, &owner, None, None)
            .await
            .unwrap();
        assert_eq!(single.still_parked.as_deref(), Some(said.as_str()));
        state.engine.pause("keeper").await.unwrap();
        let set = [owner.clone()];
        let results = act_set(
            &state,
            Verb::Resume,
            &set,
            None,
            None,
            Drive::InOrder(vec![0]),
        )
        .await;
        assert_eq!(answers(&results), vec![done(&owner, "resumed")]);
        assert_eq!(parked(&results), vec![Some(said.clone())]);

        // The release deletes the hold, and a later resume says nothing.
        state
            .engine
            .set_disposition(&owner, hekma_engine::DispositionVerb::Release, "operator")
            .await
            .unwrap();
        state.engine.pause("keeper").await.unwrap();
        let Json(document) = resume(State(state.clone()), Path("keeper".to_string()))
            .await
            .unwrap();
        assert_eq!(document.still_parked, None);
        state
            .engine
            .stop("keeper", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    // Cites int-sm5vxj#ac5
    #[tokio::test]
    async fn a_set_resume_of_a_run_inside_an_agent_and_its_own_run_does_not_say_the_agent_is_paused(
    ) {
        use hekma_engine::RunLifecycleVerb as Verb;
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("capped", &["--linger-ms", "600000"])
            .guaranteed_on_all_oses("pause")
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        state
            .engine
            .register_with_adapter(
                "capped",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .await
            .unwrap();
        state.engine.start("capped").await.unwrap();
        // This agent reports its own usage, so give its Run the wire path an
        // engine-observed one has: the Run opened inside it then takes the
        // verb on its calls.
        let first = opened(&state, RunParent::Instance("capped".to_string())).await;
        let owner = state
            .engine
            .run(&first)
            .await
            .unwrap()
            .record
            .parent_run_id
            .unwrap()
            .to_string();
        rusqlite::Connection::open(root.path().join("state.db"))
            .unwrap()
            .execute("UPDATE runs SET wire_path = 1 WHERE run_id = ?1", [&owner])
            .unwrap();
        let inside = under(&state, &owner).await;
        // Both orders: the inner Run acts while the agent is still paused (the
        // stale case), and after it.
        for order in [[0, 1], [1, 0]] {
            hold(&state, &inside).await;
            state.engine.pause("capped").await.unwrap();
            let set = [inside.clone(), owner.clone()];
            let results = act_set(
                &state,
                Verb::Resume,
                &set,
                None,
                None,
                Drive::InOrder(order.to_vec()),
            )
            .await;
            assert_eq!(
                answers(&results),
                vec![done(&inside, "resumed"), done(&owner, "resumed")],
                "{order:?}"
            );
            assert_eq!(parked(&results), vec![None, None], "{order:?}");
        }
        state
            .engine
            .stop("capped", Some(Duration::from_secs(5)))
            .await
            .unwrap();
    }

    // Cites int-rd9ajj#ac1
    #[tokio::test]
    async fn a_set_stop_over_an_agent_and_the_runs_inside_it_reports_them_all_done() {
        use hekma_engine::RunLifecycleVerb as Verb;
        if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
            // The manifest fake agent is the POSIX shape.
            return;
        }
        let root = tempfile::TempDir::new().unwrap();
        let manifest = tempfile::TempDir::new().unwrap();
        hekma_conformance::test_support::ManifestFixture::new("racer", &["--linger-ms", "600000"])
            .guaranteed_on_all_oses("pause")
            .guaranteed_on_all_oses("interaction")
            .write(manifest.path());
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        state
            .engine
            .register_with_adapter(
                "racer",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .await
            .unwrap();
        for (turn, verb) in [Verb::Stop, Verb::Drain].into_iter().enumerate() {
            for (way, order) in [[0, 1], [1, 0]].into_iter().enumerate() {
                state.engine.start("racer").await.unwrap();
                // This agent reports its own usage, so give its Run the wire
                // path an engine-observed one has: the Run opened inside it
                // then takes the verb on its calls.
                let first = opened(&state, RunParent::Instance("racer".to_string())).await;
                let owner = state
                    .engine
                    .run(&first)
                    .await
                    .unwrap()
                    .record
                    .parent_run_id
                    .unwrap()
                    .to_string();
                rusqlite::Connection::open(root.path().join("state.db"))
                    .unwrap()
                    .execute("UPDATE runs SET wire_path = 1 WHERE run_id = ?1", [&owner])
                    .unwrap();
                let inside = under(&state, &owner).await;
                let set = [owner, inside];
                let results = act_set(
                    &state,
                    verb,
                    &set,
                    Some(Duration::from_secs(5)),
                    None,
                    Drive::InOrder(order.to_vec()),
                )
                .await;
                let past = past_tense(verb);
                assert_eq!(
                    answers(&results),
                    vec![done(&set[0], past), done(&set[1], past)],
                    "{verb:?} {turn}{way}"
                );
            }
        }
    }

    // Cites int-0fwpsp#ac1
    // Cites int-0fwpsp#ac2
    #[tokio::test]
    async fn every_set_row_for_a_run_with_no_process_says_it_acted_on_its_calls() {
        use hekma_engine::RunLifecycleVerb as Verb;
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        for (turn, verb) in [Verb::Pause, Verb::Resume, Verb::Stop, Verb::Drain]
            .into_iter()
            .enumerate()
        {
            let parent = format!("run_C{turn}");
            seed_wire_run(root.path(), &parent);
            let child = under(&state, &parent).await;
            // The parent's turn first, so a stop or drain ends the child
            // before its own turn (`ended_by_the_set`).
            let set = [parent, child];
            let results = act_set(&state, verb, &set, None, None, Drive::InOrder(vec![0, 1])).await;
            let rows = serde_json::to_value(&results).unwrap();
            for row in rows.as_array().unwrap() {
                assert_eq!(row["outcome"], past_tense(verb), "{verb:?}: {rows}");
                assert_eq!(row["acts_on"], "calls", "{verb:?}: {rows}");
                assert!(row.get("instance").is_none(), "{verb:?}: {rows}");
                assert!(row.get("agent").is_none(), "no agent: {rows}");
            }
        }
        // The single-Run route answers the same.
        seed_wire_run(root.path(), "run_ONE");
        let single = act_one(&state, Verb::Pause, "run_ONE", None, None)
            .await
            .unwrap_or_else(|error| panic!("{}", error.error_object()));
        let single = serde_json::to_value(&single).unwrap();
        assert_eq!(single["acts_on"], "calls", "{single}");
    }

    #[test]
    fn the_host_routes_carry_the_apis_schema_version() {
        let host = super::host_document(&serde_json::json!({ "pid": 7 }));
        assert_eq!(host["schema_version"], dto::CONTROL_API_SCHEMA_VERSION);
        assert_eq!(host["pid"], 7);
        let accepted = super::upgrade_accepted();
        assert_eq!(accepted["schema_version"], dto::CONTROL_API_SCHEMA_VERSION);
        assert_eq!(accepted["upgrading"], true);
    }

    #[tokio::test]
    async fn approvals_routes_list_empty_and_validate_decisions() {
        let root = tempfile::TempDir::new().unwrap();
        let (state, _shutdown) =
            super::super::test_support::writable_api_state_at(root.path().to_path_buf());
        let listed = super::approvals_list(
            State(state.clone()),
            Query(super::ApprovalsQuery { instance: None }),
        )
        .await;
        assert_eq!(listed.0.schema_version, dto::CONTROL_API_SCHEMA_VERSION);
        assert!(listed.0.approvals.is_empty());

        let invalid = super::approval_decide(
            State(state.clone()),
            Path("apr_missing".to_string()),
            ApiJson(dto::ApprovalDecideRequest {
                decision: "maybe".to_string(),
                always: false,
            }),
        )
        .await
        .err()
        .expect("invalid decision must fail");
        assert!(invalid.error_object().to_string().contains("invalid_body"));

        let missing = super::approval_decide(
            State(state),
            Path("apr_missing".to_string()),
            ApiJson(dto::ApprovalDecideRequest {
                decision: "allow".to_string(),
                always: false,
            }),
        )
        .await
        .err()
        .expect("unknown approval id must 404");
        assert!(missing.error_object().to_string().contains("not_found"));
    }
}
