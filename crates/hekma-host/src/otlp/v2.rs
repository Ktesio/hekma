//! The `otlp-metrics v2` exposition (story 24-5, FR-59, AD-21's 2026-10-30
//! amendment), and the state the export task drives — v2 by default, v1
//! (unchanged, deprecated) behind `--otlp-exposition v1`.
//!
//! v2 keys every series by what an Operator steers, never by Run:
//! * `hekma.run_id` is on NO data point's attributes; per-Run detail rides
//!   exemplars (at most the 8 most-recent distinct Runs per point, ONLY
//!   `hekma.run_id` in `filteredAttributes`, no trace or span id);
//! * attributes: `gen_ai.token.type`, `hekma.instance` (when the Run has
//!   one; the 256 most-recently-observed instances), `hekma.control_depth`
//!   (from the event), `hekma.policy` (limit-tied families only), and the
//!   Operator's allow-listed `hekma.label.<key>` (empty by default, capped
//!   per key with an overflow fold);
//! * Runs with no Agent Instance (wire and observed Runs) export too.
//!
//! New families: `hekma.run.anomalies`, `hekma.calls.unscented`,
//! `hekma.telemetry.received`, `hekma.bypass.detected` (story 22-4: by
//! `hekma.provider.host`, depth and allow-listed labels, the Run via
//! exemplar; only detections that are the `bypass` Anomaly — the expected,
//! informational ones are not bypasses) and the self-metric
//! `hekma.otlp.folded`.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use hekma_engine::{
    BreachDimension, BreachScope, EngineEvent, EstimateLabel, ExportCounters, MetricObservation,
};

use super::attributes::{depth_str, InstanceWindow, LabelProjection, INSTANCE_WINDOW};
use super::payload::{
    attr, series_start, unix_nanos_now, Exemplar, ExportMetricsServiceRequest, Gauge, Histogram,
    HistogramAccumulator, HistogramDataPoint, InstrumentationScope, Metric, MetricState,
    NumberDataPoint, Resource, ResourceMetrics, ScopeMetrics, Sum, TokenType,
    AGGREGATION_TEMPORALITY_CUMULATIVE, SCOPE_NAME, TOKEN_HISTOGRAM_BOUNDS,
};
use super::Exposition;

/// The exposition version this module emits.
pub const EXPOSITION_VERSION_V2: &str = "v2";

/// Standard OTel GenAI operation duration histogram bounds (seconds).
pub const DURATION_HISTOGRAM_BOUNDS: [f64; 14] = [
    0.01, 0.02, 0.04, 0.08, 0.16, 0.32, 0.64, 1.28, 2.56, 5.12, 10.24, 20.48, 40.96, 81.92,
];

/// Cumulative histogram accumulator for `gen_ai.client.operation_duration`.
#[derive(Clone, Debug, Default)]
struct DurationHistogramAccumulator {
    started: u64,
    count: u64,
    sum: f64,
    min: f64,
    max: f64,
    buckets: [u64; DURATION_HISTOGRAM_BOUNDS.len() + 1],
}

impl DurationHistogramAccumulator {
    fn observe(&mut self, seconds: f64, time: u64) {
        let val = if seconds.is_finite() && seconds >= 0.0 {
            seconds
        } else {
            0.0
        };
        if self.count == 0 {
            self.started = time;
            self.min = val;
            self.max = val;
        } else {
            self.min = self.min.min(val);
            self.max = self.max.max(val);
        }
        self.count = self.count.saturating_add(1);
        self.sum += val;
        let mut bucket = self.buckets.len() - 1;
        for (i, bound) in DURATION_HISTOGRAM_BOUNDS.iter().enumerate() {
            if val <= *bound {
                bucket = i;
                break;
            }
        }
        self.buckets[bucket] = self.buckets[bucket].saturating_add(1);
    }
}

/// The most exemplars one data point carries (the most recent distinct
/// Runs).
pub const MAX_EXEMPLARS: usize = 8;

/// One series' attributes, in their emitted order (the map key).
type Attrs = Vec<(String, String)>;

/// The most-recent distinct Runs observed on one series.
#[derive(Clone, Debug, Default)]
struct Reservoir {
    recent: VecDeque<(String, u64, u64)>,
    /// When the series began accumulating (unix nanos; 0 = unset): see
    /// [`HistogramAccumulator::started`].
    started: u64,
}

impl Reservoir {
    /// Record `run` observed at `time` with `value`: it moves to the front,
    /// and only the [`MAX_EXEMPLARS`] most recent distinct Runs stay.
    fn observe(&mut self, run: &str, time: u64, value: u64) {
        if self.started == 0 {
            self.started = time;
        }
        self.recent.retain(|(seen, _, _)| seen != run);
        self.recent.push_front((run.to_string(), time, value));
        self.recent.truncate(MAX_EXEMPLARS);
    }

    fn exemplars(&self) -> Vec<Exemplar> {
        self.recent
            .iter()
            .map(|(run, time, value)| Exemplar {
                filtered_attributes: vec![attr("hekma.run_id", run)],
                time_unix_nano: time.to_string(),
                as_int: Some(value.to_string()),
                as_double: None,
            })
            .collect()
    }
}

/// The v2 cumulative metric state (since process start — the restart-reset
/// holds, as in v1).
#[derive(Clone, Debug)]
pub struct MetricStateV2 {
    start_time_unix_nano: u64,
    service_instance_id: String,
    labels: LabelProjection,
    window: InstanceWindow,
    token_usage: BTreeMap<Attrs, (HistogramAccumulator, Reservoir)>,
    operation_duration: BTreeMap<Attrs, (DurationHistogramAccumulator, Reservoir)>,
    breaches: BTreeMap<Attrs, (u64, Reservoir)>,
    bypass: BTreeMap<Attrs, (u64, Reservoir)>,
    /// `(cost, when the series began accumulating)` from ordinary `UsageCost`
    /// observations (strictly additive delta since `start_time_unix_nano`).
    cost: BTreeMap<Attrs, (f64, u64)>,
    /// Legacy fallback cost seeded only by cumulative dollar `BudgetBreach`
    /// events when no `UsageCost` series has reported for `attrs` (AI-55 H4:
    /// isolated from `self.cost` so `BudgetBreach` lifetime totals never
    /// double-count with `UsageCost` deltas or break OTLP cumulative resets).
    breach_cost: BTreeMap<Attrs, (f64, u64)>,
    /// Latest reconciled USD total per `(attrs, run_id)` so idempotent replays
    /// and amendments replace the Run's prior reconciled figure rather than
    /// double-counting (AI-55 H4).
    reconciled_by_run: BTreeMap<(Attrs, String), (f64, u64)>,
    held_calls: BTreeMap<Attrs, u64>,
    call_dispositions: BTreeMap<Attrs, u64>,
    agent_state: BTreeMap<(String, String), i64>,
    anomalies: BTreeMap<Attrs, u64>,
    /// Each open Run's Anomaly flags as the exporter last saw them (empty
    /// for a Run with none), to count a flag once when gained. A Run the
    /// exporter has no entry for is one it has not seen. A Run leaves when
    /// it ends.
    run_anomalies: HashMap<String, BTreeSet<String>>,
    counters: ExportCounters,
    dropped: u64,
    in_flight: u64,
}

impl MetricStateV2 {
    /// Fresh state with the label allow-list and its per-key cap.
    pub fn new(
        start_time_unix_nano: u64,
        service_instance_id: String,
        label_keys: Vec<String>,
        label_cardinality: u32,
    ) -> Self {
        MetricStateV2 {
            start_time_unix_nano,
            service_instance_id,
            labels: LabelProjection::new(label_keys, label_cardinality),
            window: InstanceWindow::default(),
            token_usage: BTreeMap::new(),
            operation_duration: BTreeMap::new(),
            breaches: BTreeMap::new(),
            bypass: BTreeMap::new(),
            cost: BTreeMap::new(),
            breach_cost: BTreeMap::new(),
            reconciled_by_run: BTreeMap::new(),
            held_calls: BTreeMap::new(),
            call_dispositions: BTreeMap::new(),
            agent_state: BTreeMap::new(),
            anomalies: BTreeMap::new(),
            run_anomalies: HashMap::new(),
            counters: ExportCounters::default(),
            dropped: 0,
            in_flight: 0,
        }
    }

    /// Mark `instance` observed, and drop the series of instances that
    /// leave the window.
    fn touch_instance(&mut self, instance: &str) {
        for gone in self.window.touch(instance) {
            let carries = |attrs: &Attrs| {
                attrs
                    .iter()
                    .any(|(key, value)| key == "hekma.instance" && *value == gone)
            };
            self.token_usage.retain(|attrs, _| !carries(attrs));
            self.operation_duration.retain(|attrs, _| !carries(attrs));
            self.breaches.retain(|attrs, _| !carries(attrs));
            self.cost.retain(|attrs, _| !carries(attrs));
            self.breach_cost.retain(|attrs, _| !carries(attrs));
            self.reconciled_by_run
                .retain(|(attrs, _), _| !carries(attrs));
            self.held_calls.retain(|attrs, _| !carries(attrs));
            self.call_dispositions.retain(|attrs, _| !carries(attrs));
            self.agent_state.retain(|(name, _), _| *name != gone);
        }
    }

    /// The instance and depth attributes a Run's event carries.
    fn base(&mut self, instance: Option<&str>, depth: Option<hekma_engine::ControlDepth>) -> Attrs {
        let mut attrs = Vec::new();
        if let Some(instance) = instance {
            self.touch_instance(instance);
            attrs.push(("hekma.instance".to_string(), instance.to_string()));
        }
        if let Some(depth) = depth {
            attrs.push((
                "hekma.control_depth".to_string(),
                depth_str(depth).to_string(),
            ));
        }
        attrs
    }

    /// Fold one committed engine event, its exemplars stamped `time`.
    pub fn observe_at(&mut self, event: &EngineEvent, time: u64) {
        self.in_flight = self.in_flight.saturating_add(1);
        match event {
            EngineEvent::UsageUpdate(update) => {
                let usage = &update.event;
                let base = self.base(usage.instance.as_deref(), update.control_depth);
                let labels = self.labels.project(&update.labels);
                let run = usage.run_id.as_str().to_string();
                for (token_type, value) in [
                    (TokenType::Input, Some(usage.input_tokens)),
                    (TokenType::Output, Some(usage.output_tokens)),
                    (TokenType::Cached, usage.cached_tokens),
                ] {
                    let Some(tokens) = value else { continue };
                    let mut attrs = vec![(
                        "gen_ai.token.type".to_string(),
                        token_type.as_str().to_string(),
                    )];
                    attrs.extend(base.iter().cloned());
                    attrs.extend(labels.iter().cloned());
                    let (histogram, reservoir) = self.token_usage.entry(attrs).or_default();
                    histogram.observe(tokens as f64, time);
                    reservoir.observe(&run, time, tokens);
                }
            }
            EngineEvent::BudgetBreach(breach) => {
                let base = self.base(breach.instance.as_deref(), breach.control_depth);
                let labels = self.labels.project(&breach.labels);
                let policy = breach
                    .policy
                    .clone()
                    .unwrap_or_else(|| "default".to_string());
                let mut attrs = base.clone();
                attrs.push(("hekma.policy".to_string(), policy));
                attrs.push((
                    "hekma.budget.dimension".to_string(),
                    match breach.dimension {
                        BreachDimension::Tokens => "tokens",
                        BreachDimension::Dollars => "dollars",
                    }
                    .to_string(),
                ));
                attrs.push((
                    "hekma.budget.scope".to_string(),
                    match breach.scope {
                        BreachScope::PerRun => "per-run",
                        BreachScope::Cumulative => "cumulative",
                    }
                    .to_string(),
                ));
                attrs.push((
                    "hekma.budget.action".to_string(),
                    breach.action.as_str().to_string(),
                ));
                attrs.extend(labels.iter().cloned());
                let (count, reservoir) = self.breaches.entry(attrs).or_default();
                *count = count.saturating_add(1);
                reservoir.observe(&breach.run_id, time, 1);
                // The cost series, as in v1: a cumulative dollar breach with
                // an observed total, its estimate label MANDATORY.
                if breach.dimension == BreachDimension::Dollars
                    && breach.scope == BreachScope::Cumulative
                {
                    if let Some(micros) = breach.dollar_observed {
                        let label = breach
                            .estimate_label
                            .unwrap_or(EstimateLabel::Estimated)
                            .as_str();
                        let mut attrs = base;
                        attrs.push(("hekma.estimate_state".to_string(), label.to_string()));
                        attrs.extend(labels);
                        let usd = micros.get().max(0) as f64 / 1_000_000.0;
                        let entry = self.breach_cost.entry(attrs).or_insert((0.0, time));
                        entry.0 = entry.0.max(usd);
                    }
                }
            }
            EngineEvent::Transition(transition) => {
                self.touch_instance(&transition.instance);
                self.agent_state.insert(
                    (
                        transition.instance.clone(),
                        transition.prior_state.as_str().to_string(),
                    ),
                    0,
                );
                self.agent_state.insert(
                    (
                        transition.instance.clone(),
                        transition.new_state.as_str().to_string(),
                    ),
                    1,
                );
            }
            EngineEvent::Run(run) => {
                let id = run.run_id.as_str().to_string();
                // Story 22-4: a detection that is the Anomaly counts once
                // per new host (the event's cause names it).
                if run.change == hekma_engine::RunEventKind::BypassDetected {
                    if let Some(host) = run
                        .cause
                        .as_deref()
                        .filter(|cause| !cause.contains("(informational"))
                    {
                        let mut attrs = vec![
                            ("hekma.provider.host".to_string(), host.to_string()),
                            (
                                "hekma.control_depth".to_string(),
                                depth_str(run.control_depth).to_string(),
                            ),
                        ];
                        let labels: Vec<(String, String)> = run
                            .labels
                            .iter()
                            .map(|label| (label.key.clone(), label.value.clone()))
                            .collect();
                        attrs.extend(self.labels.project(&labels));
                        let (count, reservoir) = self.bypass.entry(attrs).or_default();
                        *count = count.saturating_add(1);
                        reservoir.observe(&id, time, 1);
                    }
                }
                let now: BTreeSet<String> = run
                    .anomalies
                    .iter()
                    .map(|anomaly| anomaly.as_str().to_string())
                    .collect();
                // What the exporter already knew of this Run. A Run first seen
                // in its `created` event had no flags before it. Any other
                // first sight (the exporter starts with an empty memory, so
                // after a restart every open Run is one) already had its
                // flags when the exporter first looked: they seed the memory
                // and are never counted as gains.
                let before = match self.run_anomalies.get(&id) {
                    Some(known) => known.clone(),
                    None if run.change == hekma_engine::RunEventKind::Created => BTreeSet::new(),
                    None => now.clone(),
                };
                for gained in now.difference(&before) {
                    let attrs = vec![
                        ("hekma.anomaly".to_string(), gained.clone()),
                        (
                            "hekma.control_depth".to_string(),
                            depth_str(run.control_depth).to_string(),
                        ),
                    ];
                    let count = self.anomalies.entry(attrs).or_insert(0);
                    *count = count.saturating_add(1);
                }
                // Every open Run is remembered with its flags, none included:
                // a Run with no entry is one the exporter has not seen yet.
                // It leaves when it ends.
                if run.change == hekma_engine::RunEventKind::Ended {
                    self.run_anomalies.remove(&id);
                } else {
                    self.run_anomalies.insert(id, now);
                }
            }
            // No series: Policy changes, the default upgrade, credentials,
            // bindings, reveals, proxy settings, reconcile summaries.
            EngineEvent::Policy(_)
            | EngineEvent::BreachDefaultUpgraded(_)
            | EngineEvent::Credential(_)
            | EngineEvent::Binding(_)
            | EngineEvent::SecretRevealed(_)
            | EngineEvent::ProxySetting(_)
            | EngineEvent::Recovery(_) => {}
        }
    }

    /// Fold one rich engine [`MetricObservation`] (Phase 4A / PR 4.3):
    /// ordinary-usage `hekma.usage.cost`, `gen_ai.client.operation_duration`,
    /// reconciled cost (`estimate_state="reconciled"`), held/disposition call
    /// counters, and rolling window breaches.
    pub fn observe_metric_at(&mut self, obs: &MetricObservation, time: u64) {
        self.in_flight = self.in_flight.saturating_add(1);
        match obs {
            MetricObservation::UsageCost {
                instance,
                control_depth,
                labels,
                cost_micros,
                provenance,
                ..
            } => {
                let mut attrs = self.base(instance.as_deref(), *control_depth);
                attrs.push((
                    "hekma.estimate_state".to_string(),
                    provenance.as_str().to_string(),
                ));
                let pairs: Vec<(String, String)> =
                    labels.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                attrs.extend(self.labels.project(&pairs));
                let delta_usd = cost_micros.get().max(0) as f64 / 1_000_000.0;
                let entry = self.cost.entry(attrs).or_insert((0.0, time));
                entry.0 += delta_usd;
            }
            MetricObservation::ReconciledCost {
                run_id,
                instance,
                control_depth,
                labels,
                cost_micros,
                ..
            } => {
                let mut attrs = self.base(instance.as_deref(), *control_depth);
                attrs.push((
                    "hekma.estimate_state".to_string(),
                    EstimateLabel::Reconciled.as_str().to_string(),
                ));
                let pairs: Vec<(String, String)> =
                    labels.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                attrs.extend(self.labels.project(&pairs));
                let total_usd = cost_micros.get().max(0) as f64 / 1_000_000.0;
                self.reconciled_by_run
                    .entry((attrs, run_id.clone()))
                    .and_modify(|(v, _)| *v = total_usd)
                    .or_insert((total_usd, time));
            }
            MetricObservation::OperationDuration {
                run_id,
                instance,
                control_depth,
                labels,
                duration_secs,
                ..
            } => {
                let mut attrs = self.base(instance.as_deref(), *control_depth);
                let pairs: Vec<(String, String)> =
                    labels.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                attrs.extend(self.labels.project(&pairs));
                let (hist, reservoir) = self.operation_duration.entry(attrs).or_default();
                hist.observe(*duration_secs, time);
                reservoir.observe(run_id, time, (*duration_secs * 1000.0) as u64);
            }
            MetricObservation::CallDisposition {
                instance,
                control_depth,
                labels,
                disposition,
                held,
                ..
            } => {
                let base = self.base(instance.as_deref(), *control_depth);
                let pairs: Vec<(String, String)> =
                    labels.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let projected = self.labels.project(&pairs);
                let mut disp_attrs = base.clone();
                disp_attrs.push(("hekma.disposition".to_string(), disposition.clone()));
                disp_attrs.extend(projected.iter().cloned());
                let count = self.call_dispositions.entry(disp_attrs).or_insert(0);
                *count = count.saturating_add(1);
                if *held {
                    let mut held_attrs = base;
                    held_attrs.extend(projected);
                    let h = self.held_calls.entry(held_attrs).or_insert(0);
                    *h = h.saturating_add(1);
                }
            }
            MetricObservation::WindowBreach {
                run_id,
                instance,
                control_depth,
                labels,
                breach,
                ..
            } => {
                let mut attrs = self.base(instance.as_deref(), *control_depth);
                attrs.push(("hekma.policy".to_string(), "window".to_string()));
                attrs.push((
                    "hekma.budget.dimension".to_string(),
                    breach.dimension.as_str().to_string(),
                ));
                attrs.push((
                    "hekma.budget.scope".to_string(),
                    breach.scope_label().to_string(),
                ));
                attrs.push((
                    "hekma.budget.action".to_string(),
                    breach.action.as_str().to_string(),
                ));
                let pairs: Vec<(String, String)> =
                    labels.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                attrs.extend(self.labels.project(&pairs));
                let (count, reservoir) = self.breaches.entry(attrs).or_default();
                *count = count.saturating_add(1);
                reservoir.observe(run_id, time, 1);
            }
            _ => {}
        }
    }

    /// Take the engine's counters as of this flush.
    pub fn sample(&mut self, counters: ExportCounters) {
        self.counters = counters;
    }

    /// The once-per-flush notes: folded label keys and evicted instances.
    pub fn take_notes(&mut self) -> Vec<String> {
        let mut notes = Vec::new();
        for key in self.labels.take_folded_keys() {
            notes.push(format!(
                "otlp export: label key {key:?} reached its distinct-value cap; further \
                 values are exported as {:?} (counted on hekma.otlp.folded)",
                super::attributes::OVERFLOW_VALUE
            ));
        }
        let evicted = self.window.take_evicted();
        if evicted > 0 {
            notes.push(format!(
                "otlp export: {evicted} Agent Instance(s) left the {INSTANCE_WINDOW}-instance \
                 window; their series are no longer exported (a bounded window, not a drop)"
            ));
        }
        notes
    }

    /// Build the request body at `time_unix_nano` (pure).
    pub fn snapshot(&self, time_unix_nano: u64) -> ExportMetricsServiceRequest {
        let start = self.start_time_unix_nano.to_string();
        let now = time_unix_nano.max(self.start_time_unix_nano).to_string();
        let kv = |attrs: &Attrs| {
            attrs
                .iter()
                .map(|(key, value)| attr(key, value))
                .collect::<Vec<_>>()
        };
        // A series' cumulative window opens when the series did: a series the
        // window evicted and a later observation recreated restarts at zero
        // under a NEW start time, never under the old one.
        let span = |started: u64| {
            let open = series_start(self.start_time_unix_nano, started);
            (open.to_string(), time_unix_nano.max(open).to_string())
        };
        let point = |attrs: Vec<_>, int: u64| NumberDataPoint {
            attributes: attrs,
            start_time_unix_nano: start.clone(),
            time_unix_nano: now.clone(),
            as_int: Some(int.to_string()),
            as_double: None,
            exemplars: Vec::new(),
        };
        let counter = |name: &str, description: &str, unit: &str, points| Metric {
            name: name.to_string(),
            description: Some(description.to_string()),
            unit: Some(unit.to_string()),
            sum: Some(Sum {
                data_points: points,
                aggregation_temporality: AGGREGATION_TEMPORALITY_CUMULATIVE,
                is_monotonic: true,
            }),
            gauge: None,
            histogram: None,
        };
        let mut metrics = Vec::new();
        if !self.token_usage.is_empty() {
            let data_points = self
                .token_usage
                .iter()
                .map(|(attrs, (accum, reservoir))| HistogramDataPoint {
                    attributes: kv(attrs),
                    start_time_unix_nano: span(accum.started).0,
                    time_unix_nano: span(accum.started).1,
                    count: accum.count.to_string(),
                    sum: accum.sum,
                    bucket_counts: accum.buckets.iter().map(|c| c.to_string()).collect(),
                    explicit_bounds: TOKEN_HISTOGRAM_BOUNDS.to_vec(),
                    min: Some(accum.min),
                    max: Some(accum.max),
                    exemplars: reservoir.exemplars(),
                })
                .collect();
            metrics.push(Metric {
                name: "gen_ai.client.token_usage".to_string(),
                description: Some(
                    "Tokens per committed usage observation, by token type (input is \
                     inclusive of the cached subset)"
                        .to_string(),
                ),
                unit: Some("{token}".to_string()),
                sum: None,
                gauge: None,
                histogram: Some(Histogram {
                    data_points,
                    aggregation_temporality: Some(AGGREGATION_TEMPORALITY_CUMULATIVE),
                }),
            });
        }
        if !self.breaches.is_empty() {
            let points = self
                .breaches
                .iter()
                .map(|(attrs, (count, reservoir))| NumberDataPoint {
                    exemplars: reservoir.exemplars(),
                    start_time_unix_nano: span(reservoir.started).0,
                    time_unix_nano: span(reservoir.started).1,
                    ..point(kv(attrs), *count)
                })
                .collect();
            metrics.push(counter(
                "hekma.budget.breaches",
                "Recorded budget breaches, regardless of the action taken",
                "{breach}",
                points,
            ));
        }
        if !self.bypass.is_empty() {
            let points = self
                .bypass
                .iter()
                .map(|(attrs, (count, reservoir))| NumberDataPoint {
                    exemplars: reservoir.exemplars(),
                    ..point(kv(attrs), *count)
                })
                .collect();
            metrics.push(counter(
                "hekma.bypass.detected",
                "Provider hosts a Run's process tree reached directly while its calls go \
                 through Hekma with key custody on (a signal, never an action)",
                "{detection}",
                points,
            ));
        }
        // Merge additive UsageCost, per-Run reconciled cost sums, and legacy
        // BudgetBreach fallback (only for series without UsageCost — AI-55 H4).
        let mut combined_cost: BTreeMap<Attrs, (f64, u64)> = self.cost.clone();
        for ((attrs, _run_id), (usd, started)) in &self.reconciled_by_run {
            combined_cost
                .entry(attrs.clone())
                .and_modify(|(sum, start)| {
                    *sum += *usd;
                    *start = (*start).min(*started);
                })
                .or_insert((*usd, *started));
        }
        for (attrs, (usd, started)) in &self.breach_cost {
            combined_cost
                .entry(attrs.clone())
                .or_insert((*usd, *started));
        }
        if !combined_cost.is_empty() {
            let points = combined_cost
                .iter()
                .map(|(attrs, (usd, started))| NumberDataPoint {
                    as_int: None,
                    as_double: Some(*usd),
                    start_time_unix_nano: span(*started).0,
                    time_unix_nano: span(*started).1,
                    ..point(kv(attrs), 0)
                })
                .collect();
            metrics.push(counter(
                "hekma.usage.cost",
                "Derived cumulative cost, labeled estimated or reconciled — never an \
                 unlabeled dollar",
                "USD",
                points,
            ));
        }
        if !self.agent_state.is_empty() {
            let data_points = self
                .agent_state
                .iter()
                .map(|((instance, state), value)| NumberDataPoint {
                    as_int: Some(value.to_string()),
                    ..point(
                        vec![attr("hekma.instance", instance), attr("hekma.state", state)],
                        0,
                    )
                })
                .collect();
            metrics.push(Metric {
                name: "hekma.agent.state".to_string(),
                description: Some(
                    "Lifecycle state per instance: 1 = in the state, 0 = left it".to_string(),
                ),
                unit: Some("{state}".to_string()),
                sum: None,
                gauge: Some(Gauge { data_points }),
                histogram: None,
            });
        }
        if !self.anomalies.is_empty() {
            let points = self
                .anomalies
                .iter()
                .map(|(attrs, count)| point(kv(attrs), *count))
                .collect();
            metrics.push(counter(
                "hekma.run.anomalies",
                "Anomaly flags gained by Runs, by kind and Control Depth",
                "{anomaly}",
                points,
            ));
        }
        if !self.operation_duration.is_empty() {
            let data_points = self
                .operation_duration
                .iter()
                .map(|(attrs, (accum, reservoir))| HistogramDataPoint {
                    attributes: kv(attrs),
                    start_time_unix_nano: span(accum.started).0,
                    time_unix_nano: span(accum.started).1,
                    count: accum.count.to_string(),
                    sum: accum.sum,
                    bucket_counts: accum.buckets.iter().map(|c| c.to_string()).collect(),
                    explicit_bounds: DURATION_HISTOGRAM_BOUNDS.to_vec(),
                    min: Some(accum.min),
                    max: Some(accum.max),
                    exemplars: reservoir.exemplars(),
                })
                .collect();
            metrics.push(Metric {
                name: "gen_ai.client.operation_duration".to_string(),
                description: Some(
                    "Observed end-to-end duration of proxied model calls, in seconds".to_string(),
                ),
                unit: Some("s".to_string()),
                sum: None,
                gauge: None,
                histogram: Some(Histogram {
                    data_points,
                    aggregation_temporality: Some(AGGREGATION_TEMPORALITY_CUMULATIVE),
                }),
            });
        }
        if !self.held_calls.is_empty() {
            let points = self
                .held_calls
                .iter()
                .map(|(attrs, count)| point(kv(attrs), *count))
                .collect();
            metrics.push(counter(
                "hekma.calls.held",
                "Proxied model calls parked in a hold queue",
                "{call}",
                points,
            ));
        }
        if !self.call_dispositions.is_empty() {
            let points = self
                .call_dispositions
                .iter()
                .map(|(attrs, count)| point(kv(attrs), *count))
                .collect();
            metrics.push(counter(
                "hekma.calls.disposition",
                "Proxied model calls by wire disposition",
                "{call}",
                points,
            ));
        }
        let c = self.counters;
        metrics.push(counter(
            "hekma.calls.unscented",
            "Calls no Hekma credential identified: served (shadow) or refused (enforce)",
            "{call}",
            vec![
                point(vec![attr("outcome", "served")], c.unscented_served),
                point(vec![attr("outcome", "refused")], c.unscented_refused),
            ],
        ));
        metrics.push(counter(
            "hekma.telemetry.received",
            "Inbound telemetry points, accepted or skipped",
            "{point}",
            vec![
                point(vec![attr("outcome", "accepted")], c.telemetry_accepted),
                point(vec![attr("outcome", "skipped")], c.telemetry_skipped),
            ],
        ));
        metrics.push(counter(
            "hekma.otlp.folded",
            "Label values folded into the overflow value past their key's cap",
            "{observation}",
            vec![point(Vec::new(), self.labels.folded())],
        ));
        metrics.push(counter(
            "hekma.otlp.dropped",
            "Exporter losses: bus lag, queue overflow, dropped batches, \
             collector-rejected points",
            "{event}",
            vec![point(Vec::new(), self.dropped)],
        ));
        ExportMetricsServiceRequest {
            resource_metrics: vec![ResourceMetrics {
                resource: Resource {
                    attributes: vec![
                        attr("service.name", "hekma-host"),
                        attr("service.version", env!("CARGO_PKG_VERSION")),
                        attr("service.instance.id", &self.service_instance_id),
                    ],
                },
                scope_metrics: vec![ScopeMetrics {
                    scope: InstrumentationScope {
                        name: SCOPE_NAME.to_string(),
                        version: EXPOSITION_VERSION_V2.to_string(),
                    },
                    metrics,
                }],
            }],
        }
    }
}

/// The state the export task drives: v1 or v2 (story 24-5).
#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum ExporterState {
    /// `otlp-metrics v1` (deprecated).
    V1(MetricState),
    /// `otlp-metrics v2` (the default).
    V2(MetricStateV2),
}

impl ExporterState {
    /// Fresh state for `exposition`.
    pub fn new(
        exposition: Exposition,
        start_time_unix_nano: u64,
        service_instance_id: String,
        label_keys: Vec<String>,
        label_cardinality: u32,
    ) -> Self {
        match exposition {
            Exposition::V1 => {
                ExporterState::V1(MetricState::new(start_time_unix_nano, service_instance_id))
            }
            Exposition::V2 => ExporterState::V2(MetricStateV2::new(
                start_time_unix_nano,
                service_instance_id,
                label_keys,
                label_cardinality,
            )),
        }
    }

    /// The exposition version word.
    pub fn version(&self) -> &'static str {
        match self {
            ExporterState::V1(_) => super::payload::EXPOSITION_VERSION,
            ExporterState::V2(_) => EXPOSITION_VERSION_V2,
        }
    }

    pub fn observe(&mut self, event: &EngineEvent) {
        match self {
            ExporterState::V1(state) => state.observe(event),
            ExporterState::V2(state) => state.observe_at(event, unix_nanos_now()),
        }
    }

    pub fn observe_metric(&mut self, obs: &MetricObservation) {
        if let ExporterState::V2(state) = self {
            state.observe_metric_at(obs, unix_nanos_now());
        }
    }

    /// Take the engine's counters (v2 only; v1 has no such families).
    pub fn sample(&mut self, counters: ExportCounters) {
        if let ExporterState::V2(state) = self {
            state.sample(counters);
        }
    }

    /// The once-per-flush notes.
    pub fn take_notes(&mut self) -> Vec<String> {
        match self {
            ExporterState::V1(state) => state
                .take_evicted_run_series()
                .into_iter()
                .map(|(instance, count)| {
                    format!(
                        "otlp export: the token-usage run window for {instance} is full — \
                         {count} run series beyond the {}-run bound were evicted from the \
                         live payload (the durable ledger keeps every run; this is a bounded \
                         window, not a drop)",
                        super::payload::MAX_RUNS_PER_INSTANCE
                    )
                })
                .collect(),
            ExporterState::V2(state) => state.take_notes(),
        }
    }

    pub fn snapshot(&self, time_unix_nano: u64) -> ExportMetricsServiceRequest {
        match self {
            ExporterState::V1(state) => state.snapshot(time_unix_nano),
            ExporterState::V2(state) => state.snapshot(time_unix_nano),
        }
    }

    pub fn note_dropped_events(&mut self, n: u64) {
        match self {
            ExporterState::V1(state) => state.note_dropped_events(n),
            ExporterState::V2(state) => state.dropped = state.dropped.saturating_add(n),
        }
    }

    pub fn note_dropped_batch(&mut self) {
        match self {
            ExporterState::V1(state) => state.note_dropped_batch(),
            ExporterState::V2(state) => state.dropped = state.dropped.saturating_add(1),
        }
    }

    pub fn note_rejected_points(&mut self, n: u64) {
        match self {
            ExporterState::V1(state) => state.note_rejected_points(n),
            ExporterState::V2(state) => state.dropped = state.dropped.saturating_add(n),
        }
    }

    pub fn in_flight(&self) -> u64 {
        match self {
            ExporterState::V1(state) => state.in_flight(),
            ExporterState::V2(state) => state.in_flight,
        }
    }

    pub fn mark_delivered(&mut self) {
        match self {
            ExporterState::V1(state) => state.mark_delivered(),
            ExporterState::V2(state) => state.in_flight = 0,
        }
    }

    pub fn dropped(&self) -> u64 {
        match self {
            ExporterState::V1(state) => state.dropped(),
            ExporterState::V2(state) => state.dropped,
        }
    }
}

#[cfg(test)]
mod tests;
