//! The Control API's additions for live views (since 0.13.0): the
//! capability list `GET /v0/version` advertises, `?include=` on the Run
//! reads, the per-Run verb dry run, the calls summary and the Run lookup by
//! id suffix. Every figure comes from an engine read (`hekma-engine`'s
//! insight facade); this module only parses, projects and wraps.
//!
//! The frozen documents stay byte-identical: `GET /v0/runs` (the shape
//! `hekma ps --json` prints) and `GET /v0/runs/{id}` change only when the
//! caller asks with `?include=`.

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use super::dto;
use super::error::{ApiError, ApiResult};
use super::ApiState;

/// What this host serves beyond a 0.12 host, as `GET /v0/version`'s
/// `features[]`. A client greys out what a host does not list; a host
/// without the field (0.12 and older) has none of them.
pub(crate) const FEATURES: [&str; 8] = [
    "include-verbs",
    "include-rate",
    "include-latched",
    "run-dry-run",
    "calls-summary",
    "runs-resolve",
    "events-kinds",
    "sse-holds-host",
];

/// The `?include=` words the Run reads take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Includes {
    /// `verbs`: each verb's availability, with the refusal it would answer.
    pub(crate) verbs: bool,
    /// `rate`: the burn rate over the trailing 60 s.
    pub(crate) rate: bool,
    /// `latched`: each latched breach with the time it latched.
    pub(crate) latched: bool,
}

impl Includes {
    /// Whether anything was asked for.
    pub(crate) fn any(&self) -> bool {
        self.verbs || self.rate || self.latched
    }
}

/// Parse `include=verbs,rate,latched` (any subset, any order). An unknown
/// word is a `400 invalid-include`, never ignored.
pub(crate) fn parse_includes(raw: Option<&str>) -> ApiResult<Includes> {
    let mut includes = Includes::default();
    let Some(raw) = raw else {
        return Ok(includes);
    };
    for word in raw
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
    {
        match word {
            "verbs" => includes.verbs = true,
            "rate" => includes.rate = true,
            "latched" => includes.latched = true,
            other => {
                return Err(ApiError::invalid_query_param(
                    "invalid-include",
                    format!("include: `{other}` is not one of verbs, rate, latched"),
                ))
            }
        }
    }
    Ok(includes)
}

/// The `?include=` query of `GET /v0/runs/{id}`.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct IncludeQuery {
    /// `verbs,rate,latched`.
    pub include: Option<String>,
}

/// Add the asked-for keys to each Run object in `items` (each carries its
/// `run_id`): `verbs` (an object keyed by verb), `rate` (or `null`) and
/// `latched_since` (an array). A Run that vanished between the listing and
/// the decoration gets `null` for its per-Run keys rather than failing the
/// read.
pub(crate) async fn decorate(
    state: &ApiState,
    items: &mut [serde_json::Value],
    includes: Includes,
) -> ApiResult<()> {
    let ids: Vec<String> = items
        .iter()
        .filter_map(|item| item["run_id"].as_str().map(str::to_string))
        .collect();
    let rates = if includes.rate {
        Some(state.engine.run_rates(&ids).await?)
    } else {
        None
    };
    for item in items.iter_mut() {
        let Some(run_id) = item["run_id"].as_str().map(str::to_string) else {
            continue;
        };
        let Some(object) = item.as_object_mut() else {
            continue;
        };
        if includes.verbs {
            let verbs = match state.engine.run_verbs(&run_id).await {
                Ok(verbs) => serde_json::to_value(verbs).unwrap_or(serde_json::Value::Null),
                Err(hekma_engine::RunError::NotFound { .. }) => serde_json::Value::Null,
                Err(err) => return Err(err.into()),
            };
            object.insert("verbs".into(), verbs);
        }
        if let Some(rates) = &rates {
            let mut rate_val = rates
                .get(&run_id)
                .cloned()
                .flatten()
                .and_then(|rate| serde_json::to_value(rate).ok())
                .unwrap_or(serde_json::Value::Null);
            // Phase 4B (PR 4.5): enrich `?include=rate` with derived dollar
            // burn-rate (micro-dollars/min) and dollar-cap ETA when priced.
            if let Some(rate_obj) = rate_val.as_object_mut() {
                enrich_dollar_burn_rate(rate_obj, object);
            }
            object.insert("rate".into(), rate_val);
        }
        if includes.latched {
            let latched = match state.engine.latched_since(&run_id).await {
                Ok(latched) => serde_json::to_value(latched).unwrap_or(serde_json::Value::Null),
                Err(hekma_engine::RunError::NotFound { .. }) => serde_json::Value::Null,
                Err(err) => return Err(err.into()),
            };
            object.insert("latched_since".into(), latched);
        }
    }
    Ok(())
}

/// The one field [`wants_dry_run`] reads from a verb's body: a typed shape
/// (every other field is the verb's own, and ignored here).
#[derive(Default, Deserialize)]
struct DryRunFlag {
    #[serde(default)]
    dry_run: bool,
}

/// Whether a verb's body asks for a dry run: `{"dry_run": true}` among its
/// fields. Read leniently, as these routes have always read their bodies:
/// a body that is not such an object is the act (as before 0.13.0). Parsed
/// by the verbs' one body reader, [`super::routes::optional_body`].
pub(crate) fn wants_dry_run(body: &Bytes) -> bool {
    super::routes::optional_body::<DryRunFlag>(body, "{\"dry_run\":true}")
        .map(|flag| flag.dry_run)
        .unwrap_or(false)
}

/// The dry run's answer: the plan under the API's schema version.
#[derive(Serialize)]
pub(crate) struct DryRunDocument {
    /// [`dto::CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Always `true`.
    pub dry_run: bool,
    /// The plan.
    #[serde(flatten)]
    pub plan: hekma_engine::VerbPlan,
}

/// Answer a verb's dry run (Operator bearer only): the engine's plan, or
/// the refusal the act would answer.
pub(crate) async fn dry_run(
    state: &ApiState,
    authority: &super::auth::Authority,
    run_id: &str,
    verb: hekma_engine::RunVerbKind,
) -> ApiResult<Response> {
    if !matches!(authority, super::auth::Authority::Operator) {
        return Err(ApiError::forbidden());
    }
    let plan = state.engine.plan_verb(run_id, verb).await?;
    Ok(Json(DryRunDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        dry_run: true,
        plan,
    })
    .into_response())
}

/// The `GET /v0/calls/summary` query.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct CallsSummaryParams {
    /// `model` (the default), `run`, `binding` or `day`.
    pub by: Option<String>,
    /// The call-start window's inclusive lower bound (RFC 3339).
    pub from: Option<String>,
    /// Its exclusive upper bound.
    pub to: Option<String>,
    /// Only calls attributed to this Run.
    pub run: Option<String>,
    /// Only calls off this binding.
    pub binding: Option<String>,
}

/// The calls summary under the API's schema version.
#[derive(Serialize)]
pub(crate) struct CallsSummaryDocument {
    /// [`dto::CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The summary.
    #[serde(flatten)]
    pub summary: hekma_engine::CallsSummary,
}

/// `GET /v0/calls/summary?by=model|run|binding|day&from=&to=&run=&binding=`
/// (since 0.13.0, Operator bearer only): the per-call records summed by
/// group, with the estimated cost of the priced calls in micro-dollars. A
/// `by` outside the list is `400 invalid-by`; the window, Run and binding
/// are refused as `GET /v0/calls` refuses them.
pub(crate) async fn calls_summary(
    State(state): State<ApiState>,
    Query(params): Query<CallsSummaryParams>,
) -> ApiResult<Json<CallsSummaryDocument>> {
    let by = match params.by.as_deref() {
        None => hekma_engine::CallsSummaryBy::Model,
        Some(raw) => hekma_engine::CallsSummaryBy::from_wire(raw).ok_or_else(|| {
            ApiError::invalid_query_param(
                "invalid-by",
                format!("by: `{raw}` is not one of model, run, binding, day"),
            )
        })?,
    };
    let query = hekma_engine::CallsSummaryQuery::new(by)
        .window(
            params.from.map(super::routes::restore_plus_zone),
            params.to.map(super::routes::restore_plus_zone),
        )
        .filtered(params.run, params.binding);
    let summary = state.engine.calls_summary(query).await?;
    Ok(Json(CallsSummaryDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        summary,
    }))
}

/// The `GET /v0/runs/resolve` query.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct ResolveParams {
    /// The end of a Run id (6 to 26 characters).
    pub suffix: Option<String>,
}

/// The suffix lookup's answer under the API's schema version.
#[derive(Serialize)]
pub(crate) struct ResolveDocument {
    /// [`dto::CONTROL_API_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// The matches.
    #[serde(flatten)]
    pub matches: hekma_engine::RunSuffixMatches,
}

/// `GET /v0/runs/resolve?suffix=…` (since 0.13.0, Operator bearer only):
/// the Runs whose id ends in the suffix — the random end of the ULID, never
/// its time prefix — with `unique` saying whether exactly one matched. No
/// match is a `200` with an empty list; a missing or malformed suffix is a
/// `400`.
pub(crate) async fn runs_resolve(
    State(state): State<ApiState>,
    Query(params): Query<ResolveParams>,
) -> ApiResult<Json<ResolveDocument>> {
    let suffix = params.suffix.ok_or_else(|| {
        ApiError::invalid_query_param(
            "invalid-suffix",
            "suffix: give the end of a Run id (6 to 26 characters)",
        )
    })?;
    let matches = state
        .engine
        .resolve_run_suffix(&suffix)
        .await
        .map_err(|err| match err {
            hekma_engine::RunError::Invalid { reason, .. } => {
                ApiError::invalid_query_param("invalid-suffix", format!("suffix: {reason}"))
            }
            other => other.into(),
        })?;
    Ok(Json(ResolveDocument {
        schema_version: dto::CONTROL_API_SCHEMA_VERSION,
        matches,
    }))
}

/// The event-stream slice of `GET /v0/host` (since 0.13.0): how many event
/// streams are open, the hold cap, and how much longer the open streams keep
/// an auto-started host from idling out (`null` when none holds it).
pub(crate) fn event_streams(state: &ApiState) -> serde_json::Value {
    let holds = state.activity.stream_holds();
    serde_json::json!({
        "open": holds.open,
        "hold_cap_secs": super::STREAM_HOLD_CAP.as_secs(),
        "hold_remaining_secs": holds.remaining.map(|left| left.as_secs()),
    })
}

fn enrich_dollar_burn_rate(
    rate_obj: &mut serde_json::Map<String, serde_json::Value>,
    object: &serde_json::Map<String, serde_json::Value>,
) {
    let Some(tok_per_sec_milli) = rate_obj
        .get("tokens_per_sec_milli")
        .and_then(|v| v.as_u64())
    else {
        return;
    };
    let Some(usage) = object.get("usage") else {
        return;
    };
    let total_tokens = usage
        .get("input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .saturating_add(
            usage
                .get("output_tokens")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        );
    let cost_micros = usage
        .get("cost_micros")
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
        .max(0) as u128;
    if total_tokens == 0 || cost_micros == 0 || tok_per_sec_milli == 0 {
        return;
    }
    let tok_per_min = (tok_per_sec_milli as u128 * 60) / 1000;
    let dollars_per_min_micros = ((tok_per_min.saturating_mul(cost_micros))
        / (total_tokens as u128))
        .min(u64::MAX as u128) as u64;
    rate_obj.insert(
        "dollars_per_minute_micros".into(),
        serde_json::json!(dollars_per_min_micros),
    );
    if dollars_per_min_micros > 0 {
        if let Some(cap) = object
            .get("limits")
            .and_then(|v| v.get("dollars_per_run_micros"))
            .and_then(|v| v.as_u64())
        {
            let remaining = (cap as u128).saturating_sub(cost_micros);
            let eta_secs = ((remaining.saturating_mul(60)) / (dollars_per_min_micros as u128))
                .min(u64::MAX as u128) as u64;
            rate_obj.insert("dollar_eta_secs".into(), serde_json::json!(eta_secs));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_parse_known_words_and_refuse_the_rest() {
        assert_eq!(parse_includes(None).unwrap(), Includes::default());
        assert!(!parse_includes(None).unwrap().any());
        let all = parse_includes(Some("verbs, rate,latched")).unwrap();
        assert!(all.verbs && all.rate && all.latched && all.any());
        let err = parse_includes(Some("verbs,tightest")).unwrap_err();
        assert_eq!(err.error_object()["code"], "invalid-include");
    }

    #[test]
    fn a_dry_run_is_asked_for_only_by_a_true_dry_run_field() {
        assert!(wants_dry_run(&Bytes::from_static(br#"{"dry_run":true}"#)));
        assert!(wants_dry_run(&Bytes::from_static(
            br#"{"window_secs":5,"dry_run":true}"#
        )));
        for body in [
            &b""[..],
            b"{}",
            br#"{"dry_run":false}"#,
            br#"{"dry_run":"yes"}"#,
            b"nope",
        ] {
            assert!(!wants_dry_run(&Bytes::copy_from_slice(body)));
        }
    }

    #[tokio::test]
    async fn a_dry_run_is_operator_only_and_answers_the_engines_refusal() {
        let (state, _shutdown) = super::super::test_support::quiet_api_state();
        let refresh = super::super::auth::Authority::Refresh(std::sync::Arc::new(
            hekma_engine::SecretString::new("hk_ref_x"),
        ));
        let err = dry_run(
            &state,
            &refresh,
            "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
            hekma_engine::RunVerbKind::Close,
        )
        .await
        .unwrap_err();
        assert!(err.is_forbidden());
        // The Operator reaches the planner: an unknown Run is its 404.
        let err = dry_run(
            &state,
            &super::super::auth::Authority::Operator,
            "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
            hekma_engine::RunVerbKind::Pause,
        )
        .await
        .unwrap_err();
        assert_eq!(err.error_object()["code"], "run-not-found");
    }

    #[tokio::test]
    async fn the_host_document_counts_open_streams_and_their_hold() {
        let (state, _shutdown) = super::super::test_support::quiet_api_state();
        let idle = event_streams(&state);
        assert_eq!(idle["open"], 0);
        assert_eq!(idle["hold_cap_secs"], 8 * 60 * 60);
        assert!(idle["hold_remaining_secs"].is_null());
        let hold = state.activity.hold_stream();
        let held = event_streams(&state);
        assert_eq!(held["open"], 1);
        assert!(held["hold_remaining_secs"].as_u64().unwrap() > 8 * 60 * 60 - 60);
        drop(hold);
        assert_eq!(event_streams(&state)["open"], 0);
    }

    #[test]
    fn version_features_name_every_addition_once() {
        let unique: std::collections::BTreeSet<_> = FEATURES.iter().collect();
        assert_eq!(unique.len(), FEATURES.len());
    }

    #[tokio::test]
    async fn enrich_dollar_burn_rate_and_enrich_runs_compute_burn_and_eta() {
        let mut rate = serde_json::json!({ "tokens_per_sec_milli": 100_000u64 }); // 100 tok/s = 6000 tok/min
        let run_obj = serde_json::json!({
            "usage": {
                "input_tokens": 1_000u64,
                "output_tokens": 1_000u64,
                "cost_micros": 2_000_000i64
            },
            "limits": {
                "dollars_per_run_micros": 8_000_000u64
            }
        });
        enrich_dollar_burn_rate(rate.as_object_mut().unwrap(), run_obj.as_object().unwrap());
        // 6000 tok/min * $2 / 2000 tok = $6/min = 6_000_000 micros/min; remaining $6 -> ETA 60s.
        assert_eq!(rate["dollars_per_minute_micros"], 6_000_000u64);
        assert_eq!(rate["dollar_eta_secs"], 60u64);

        // Also exercise decorate over a live state (verbs, rate, latched).
        let (state, _shutdown) = super::super::test_support::quiet_api_state();
        let mut items = vec![serde_json::json!({
            "run_id": "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T"
        })];
        decorate(
            &state,
            &mut items,
            Includes {
                verbs: true,
                rate: true,
                latched: true,
            },
        )
        .await
        .unwrap();
        assert!(items[0].get("verbs").is_some());
        assert!(items[0].get("rate").is_some());
        assert!(items[0].get("latched_since").is_some());
    }
}
