//! Rich telemetry observations streamed from the engine to OTLP exporters
//! (Phase 4A / PR 4.3).
//!
//! Semver-additive companion to [`super::bus::EngineEvent`]: delivers
//! ordinary-usage dollar deltas, proxy operation durations, reconciled cost
//! adjustments, held/disposition call observations, and rolling window
//! breaches over a dedicated broadcast channel without altering the frozen
//! `EngineEvent` enum or outbox schema.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::cost::Micros;
use super::pricing_catalog::PriceProvenance;
use super::runs::ControlDepth;
use super::window_budget::WindowBreach;

/// One structured metric observation emitted by the engine for OTLP export.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum MetricObservation {
    /// A priced usage delta (`hekma.usage.cost`, emitted on every priced call,
    /// not only cumulative dollar breaches).
    UsageCost {
        run_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        control_depth: Option<ControlDepth>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        labels: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        cost_micros: Micros,
        provenance: PriceProvenance,
    },
    /// A metered proxy call's end-to-end duration (`gen_ai.client.operation_duration`).
    OperationDuration {
        run_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        control_depth: Option<ControlDepth>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        labels: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        duration_secs: f64,
    },
    /// A wire disposition / hold observation (`hekma.calls.held` and
    /// `hekma.calls.disposition`).
    CallDisposition {
        run_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        control_depth: Option<ControlDepth>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        labels: BTreeMap<String, String>,
        disposition: String,
        held: bool,
    },
    /// A reconciled actual cost adjustment (`estimate_state="reconciled"`).
    ReconciledCost {
        run_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        control_depth: Option<ControlDepth>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        labels: BTreeMap<String, String>,
        cost_micros: Micros,
    },
    /// A rolling time-window or binding-cumulative breach.
    WindowBreach {
        run_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        control_depth: Option<ControlDepth>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        labels: BTreeMap<String, String>,
        breach: WindowBreach,
    },
}
