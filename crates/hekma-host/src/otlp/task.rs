//! The exporter task (AD-21): the bus-drain loop that subscribes read-only
//! to the engine event bus, folds events into the [`MetricState`] through a
//! BOUNDED queue (drop-oldest with a surfaced note), and flushes on the
//! flush interval with bounded POSTs — plus the shutdown handshake that
//! stops the exporter before/with the Control API, attempts one bounded
//! final flush, and never blocks the host's exit past the bound.
//!
//! Never-blocks-supervision discipline (the AD-21 liveness rule, mirrored
//! from the bus contract): a `Lagged(n)` from the bus is a SURFACED drop
//! count (note + `hekma.otlp.dropped`), never an error into supervision; a
//! queue overflow drops the OLDEST event with a surfaced note; a terminal
//! delivery failure surfaces a diagnostic and counts the batch; every POST
//! is timeout-bounded. The exporter holds NO engine lock (`subscribe()` is
//! lock-free by construction) and touches no durable state — the outbox
//! stays the only durable export surface.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::sync::{broadcast, watch};

use hekma_engine::{DiagnosticSink, EngineEvent, MetricObservation};

use super::client::{self, OtlpClient, PostOutcome};
use super::payload::{unix_nanos_now, EXPOSITION_NAME};
use super::spool::{DiskSpool, DEFAULT_SPOOL_MAX_BYTES};
use super::v2::ExporterState;
use super::Exposition;
use crate::Notifier;

/// Exporter runtime health returned by `GET /v0/telemetry` (Phase 4A / PR 4.3).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct OtlpHealthSnapshot {
    pub configured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposition: Option<String>,
    pub queue_depth: usize,
    pub queue_capacity: usize,
    pub exported_batches: u64,
    pub dropped_events: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_success_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    pub spool_pending_bytes: u64,
}

impl Default for OtlpHealthSnapshot {
    fn default() -> Self {
        Self {
            configured: false,
            endpoint: None,
            exposition: None,
            queue_depth: 0,
            queue_capacity: QUEUE_CAPACITY,
            exported_batches: 0,
            dropped_events: 0,
            last_success_at: None,
            last_error: None,
            spool_pending_bytes: 0,
        }
    }
}

/// Shared OTLP exporter health handle readable by Control API `GET /v0/telemetry`.
pub type SharedOtlpHealth = std::sync::Arc<std::sync::RwLock<OtlpHealthSnapshot>>;

/// The bounded queue capacity: the engine bus's own
/// [`EVENT_BUS_CAPACITY`](hekma_engine::EVENT_BUS_CAPACITY) shape — a flat,
/// known ceiling; overflow drops the OLDEST event, keeping memory flat under
/// collector outage.
const QUEUE_CAPACITY: usize = 1024;

/// The bounded final-flush budget at shutdown: the export stops, one last
/// cumulative snapshot is attempted, and the host's exit is never held past
/// this bound. `pub` because the serve wiring awaits the exporter's shutdown
/// with THIS bound (P7) — the two must never drift apart as magic numbers.
pub const FINAL_FLUSH_BOUND: Duration = Duration::from_secs(2);

/// The running exporter: the shutdown signal and the task handle — the
/// host's shutdown path awaits this beside the Control API's shutdown.
pub struct OtlpExporter {
    shutdown_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<u64>,
}

/// Everything the task needs — built once at serve time.
pub struct ExporterConfig {
    /// The validated endpoint (the POST URL derives from it).
    pub endpoint: String,
    /// The startup-RESOLVED headers (secret references already turned into
    /// values — they live only inside the client, never in a log).
    pub headers: Vec<(String, String)>,
    /// The flush interval (validated bounds, default 10s).
    pub flush_interval: Duration,
    /// The resource's `service.instance.id` (the state-dir lock identity).
    pub service_instance_id: String,
    /// Story 24-5: the exposition (v2 by default).
    pub exposition: Exposition,
    /// Story 24-5: the allow-listed label keys and their per-key cap.
    pub label_keys: Vec<String>,
    pub label_cardinality: u32,
    /// Story 24-5: a PEM root to trust for an `https://` collector.
    pub ca_file: Option<std::path::PathBuf>,
    /// Story 24-5: the engine's counters, sampled at each flush (v2).
    pub counters: Option<std::sync::Arc<dyn Fn() -> hekma_engine::ExportCounters + Send + Sync>>,
    /// Phase 3B (PR 3.5): optional shared live-reloaded headers handle.
    pub shared_headers: Option<SharedHeaders>,
    /// Phase 4A (PR 4.3): optional bounded on-disk ring-spool directory.
    pub spool_dir: Option<std::path::PathBuf>,
    /// Phase 4A (PR 4.3): optional shared health snapshot for `GET /v0/telemetry`.
    pub health: Option<SharedOtlpHealth>,
}

/// Shared live-reloaded OTLP header table.
pub type SharedHeaders = std::sync::Arc<std::sync::RwLock<Vec<(String, String)>>>;

impl OtlpExporter {
    /// Subscribe-side handle is the caller's business (the host subscribes
    /// and hands the receiver in). Spawn the export task on the host's
    /// runtime — MUST be called inside the runtime context (the host wraps
    /// it in `rt.block_on`). Returns the handle the shutdown path awaits.
    pub fn start(
        rx: broadcast::Receiver<EngineEvent>,
        config: ExporterConfig,
        sink: DiagnosticSink,
    ) -> Self {
        Self::start_with_metrics(rx, None, config, sink)
    }

    /// Start the exporter subscribing to BOTH the engine event bus and the rich
    /// [`MetricObservation`] stream (Phase 4A / PR 4.3).
    pub fn start_with_metrics(
        rx: broadcast::Receiver<EngineEvent>,
        metrics_rx: Option<broadcast::Receiver<MetricObservation>>,
        config: ExporterConfig,
        sink: DiagnosticSink,
    ) -> Self {
        let notifier = Notifier::over(sink);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(run(rx, metrics_rx, config, shutdown_rx, notifier));
        OtlpExporter { shutdown_tx, task }
    }

    /// Stop the exporter: fire the shutdown signal and await the task —
    /// including its bounded final flush — bounded by the caller's bound so
    /// the host's exit is never blocked past it (the AD-21 shutdown rule).
    /// Returns the honest in-flight count the task reported (the points the
    /// final flush did NOT deliver; cumulative sums reset at restart), or
    /// `None` when the task could not be awaited within the bound.
    pub async fn shutdown(self, bound: Duration) -> Option<u64> {
        let _ = self.shutdown_tx.send(true);
        match tokio::time::timeout(bound, self.task).await {
            Ok(Ok(lost)) => Some(lost),
            // Timed out or the task panicked: the export surface is gone,
            // supervision is unaffected; the count is unknown.
            _ => None,
        }
    }
}

/// The task body: drain → queue → flush loop with the cancel-safe shutdown
/// race (the sse.rs pattern: both `recv` and `changed` are cancel-safe, so
/// the `select!` loses nothing on either side). Returns the in-flight count
/// the shutdown path reports honestly.
async fn run(
    mut rx: broadcast::Receiver<EngineEvent>,
    mut metrics_rx: Option<broadcast::Receiver<MetricObservation>>,
    config: ExporterConfig,
    mut shutdown: watch::Receiver<bool>,
    notifier: Notifier,
) -> u64 {
    let health = config.health.clone();
    let spool = config.spool_dir.clone().and_then(|dir| {
        match DiskSpool::open(dir, DEFAULT_SPOOL_MAX_BYTES) {
            Ok(s) => Some(s),
            Err(err) => {
                notifier.note(&format!(
                    "otlp export: could not open spool dir ({err}); continuing without disk spool"
                ));
                None
            }
        }
    });
    let client = match config.shared_headers {
        Some(shared) => {
            OtlpClient::with_shared_headers(&config.endpoint, shared, config.ca_file.as_deref())
        }
        None => OtlpClient::with_ca(&config.endpoint, config.headers, config.ca_file.as_deref()),
    };
    let client = match client {
        Ok(client) => client,
        Err(message) => {
            // Unreachable in practice (the endpoint is validated at option
            // parse time) — but a surfaced diagnostic beats a silent export
            // stop (AI-18), and the task ends without touching supervision.
            if let Some(slot) = &health {
                let mut h = slot.write().unwrap_or_else(|p| p.into_inner());
                h.last_error = Some(message.clone());
            }
            notifier.note(&format!(
                "otlp export DOWN before it started ({message}) — supervision continues"
            ));
            return 0;
        }
    };
    if let Some(slot) = &health {
        let mut h = slot.write().unwrap_or_else(|p| p.into_inner());
        h.configured = true;
        h.endpoint = Some(client.post_url().to_string());
        h.exposition = Some(config.exposition.as_str().to_string());
        h.spool_pending_bytes = spool.as_ref().map_or(0, DiskSpool::pending_bytes);
    }
    let mut state = ExporterState::new(
        config.exposition,
        unix_nanos_now(),
        config.service_instance_id,
        config.label_keys,
        config.label_cardinality,
    );
    let counters = config.counters;
    let mut interval = tokio::time::interval(config.flush_interval);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Consume the interval's immediate first tick: the exporter must not
    // flush an (empty) batch the moment it starts.
    interval.tick().await;
    notifier.note(&format!(
        "otlp export enabled ({EXPOSITION_NAME} {}): POSTing metrics \
         to {} every {}s (metrics-only — no agent content, no secrets)",
        state.version(),
        client.post_url(),
        config.flush_interval.as_secs()
    ));
    let mut queue: VecDeque<EngineEvent> = VecDeque::with_capacity(QUEUE_CAPACITY);
    let mut overflow_noted = false;
    let mut exported_batches: u64 = 0;

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                // The host is shutting down: stop BEFORE/WITH the Control
                // API, then run the bounded final flush below.
                break;
            }
            event = rx.recv() => match event {
                Ok(event) => {
                    push(&mut queue, event, &mut state, &notifier, &mut overflow_noted);
                    if let Some(slot) = &health {
                        let mut h = slot.write().unwrap_or_else(|p| p.into_inner());
                        h.queue_depth = queue.len();
                    }
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    // Surfaced drop count (AI-18): the note AND the
                    // self-metric; the receiver resyncs at the tail and the
                    // loop CONTINUES — never an error into supervision.
                    state.note_dropped_events(n);
                    notifier.note(&format!(
                        "otlp export: the event bus lagged — {n} committed event(s) \
                         were not exported (still visible in the durable logs; the \
                         hekma.otlp.dropped counter grew)"
                    ));
                }
                Err(broadcast::error::RecvError::Closed) => {
                    // The engine (and its senders) are gone: no further
                    // events will ever arrive. End the loop — the host is
                    // tearing down anyway.
                    break;
                }
            },
            metric = async {
                match metrics_rx.as_mut() {
                    Some(rx) => rx.recv().await,
                    None => std::future::pending().await,
                }
            } => match metric {
                Ok(obs) => state.observe_metric(&obs),
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    state.note_dropped_events(n);
                }
                Err(broadcast::error::RecvError::Closed) => {
                    metrics_rx = None;
                }
            },
            _ = interval.tick() => {
                drain_bus(&mut rx, &mut queue, &mut state, &notifier, &mut overflow_noted);
                drain_metrics(metrics_rx.as_mut(), &mut state);
                if let Some(sample) = &counters {
                    state.sample(sample());
                }
                flush(
                    &client,
                    &mut queue,
                    &mut state,
                    &notifier,
                    spool.as_ref(),
                    health.as_ref(),
                    &mut exported_batches,
                )
                .await;
                // A new flush cycle opens: the next overflow may note again.
                overflow_noted = false;
            }
        }
    }

    // The bounded final flush: drain the bus tail best-effort, then deliver
    // once (retries included) inside the bound — the host's exit is never
    // held past it. Whether the flush LANDED decides how the in-flight
    // count is reported (AI-18: the restart note names the loss).
    drain_bus(
        &mut rx,
        &mut queue,
        &mut state,
        &notifier,
        &mut overflow_noted,
    );
    drain_metrics(metrics_rx.as_mut(), &mut state);
    // Fold the drained tail BEFORE the bound starts (P2a): the fold is pure
    // CPU over a flat queue, and the in-flight count the timeout note
    // reports must INCLUDE the tail — capturing it before the fold would
    // undercount exactly the events the final flush was supposed to carry.
    for event in queue.drain(..) {
        state.observe(&event);
    }
    if let Some(sample) = &counters {
        state.sample(sample());
    }
    let in_flight_at_stop = state.in_flight();
    let flush = tokio::time::timeout(
        FINAL_FLUSH_BOUND,
        flush(
            &client,
            &mut queue,
            &mut state,
            &notifier,
            spool.as_ref(),
            health.as_ref(),
            &mut exported_batches,
        ),
    );
    if flush.await.is_err() {
        notifier.note(&format!(
            "otlp export stopped: the final flush did not complete within the {}ms \
             bound — {in_flight_at_stop} in-flight observation(s) were NOT delivered; \
             cumulative sums reset at restart (documented restart-reset)",
            FINAL_FLUSH_BOUND.as_millis()
        ));
        return in_flight_at_stop;
    }
    let lost = state.in_flight();
    let total_dropped = state.dropped();
    if lost > 0 {
        notifier.note(&format!(
            "otlp export stopped: the final flush did not deliver — {lost} in-flight \
             observation(s) were NOT delivered; cumulative sums reset at restart \
             (documented restart-reset)"
        ));
    } else {
        notifier.note(&format!(
            "otlp export stopped cleanly (lifetime dropped-event counter: \
             {total_dropped}; cumulative sums reset at restart — the documented \
             restart-reset)"
        ));
    }
    lost
}

/// Push one event into the bounded queue, dropping the OLDEST on overflow —
/// surfaced (AI-18) through the self-metric on EVERY drop, but the stderr
/// NOTE at most once per flush cycle (P2b): a sustained collector outage
/// fills the queue and would otherwise print one line per incoming event.
/// `noted_this_cycle` is the cycle's flag — the flush loop resets it after
/// each flush; the counter stays exact either way.
fn push(
    queue: &mut VecDeque<EngineEvent>,
    event: EngineEvent,
    state: &mut ExporterState,
    notifier: &Notifier,
    noted_this_cycle: &mut bool,
) {
    if queue.len() >= QUEUE_CAPACITY {
        state.note_dropped_events(1);
        drop(queue.pop_front());
        if !*noted_this_cycle {
            *noted_this_cycle = true;
            notifier.note(
                "otlp export: the export queue is full — the OLDEST event was dropped \
                 (every further overflow this flush cycle is counted in \
                 hekma.otlp.dropped without a repeat note); collector delivery \
                 may be falling behind event volume",
            );
        }
    }
    queue.push_back(event);
}

/// Non-blocking tail drain: fold everything currently buffered on the bus
/// into the queue (through the same bounded push), honoring Lagged markers.
fn drain_bus(
    rx: &mut broadcast::Receiver<EngineEvent>,
    queue: &mut VecDeque<EngineEvent>,
    state: &mut ExporterState,
    notifier: &Notifier,
    noted_this_cycle: &mut bool,
) {
    loop {
        match rx.try_recv() {
            Ok(event) => push(queue, event, state, notifier, noted_this_cycle),
            Err(broadcast::error::TryRecvError::Lagged(n)) => {
                state.note_dropped_events(n);
                notifier.note(&format!(
                    "otlp export: the event bus lagged — {n} committed event(s) were \
                     not exported (still visible in the durable logs; the \
                     hekma.otlp.dropped counter grew)"
                ));
            }
            Err(broadcast::error::TryRecvError::Empty)
            | Err(broadcast::error::TryRecvError::Closed) => {
                return;
            }
        }
    }
}

fn drain_metrics(
    metrics_rx: Option<&mut broadcast::Receiver<MetricObservation>>,
    state: &mut ExporterState,
) {
    let Some(rx) = metrics_rx else { return };
    loop {
        match rx.try_recv() {
            Ok(obs) => state.observe_metric(&obs),
            Err(broadcast::error::TryRecvError::Lagged(n)) => state.note_dropped_events(n),
            Err(broadcast::error::TryRecvError::Empty | broadcast::error::TryRecvError::Closed) => {
                return;
            }
        }
    }
}

/// Fold the queued events into the cumulative state and deliver ONE batch:
/// observe → snapshot → bounded POST with the bounded retry budget. A
/// delivered batch clears the in-flight count; a failed batch surfaces a
/// diagnostic, optionally spools to disk, and counts itself; supervision is
/// never touched.
async fn flush(
    client: &OtlpClient,
    queue: &mut VecDeque<EngineEvent>,
    state: &mut ExporterState,
    notifier: &Notifier,
    spool: Option<&DiskSpool>,
    health: Option<&SharedOtlpHealth>,
    exported_batches: &mut u64,
) {
    let queue_depth = queue.len();
    for event in queue.drain(..) {
        state.observe(&event);
    }
    // The run-window eviction note (P5): ONE surfaced note per flush cycle
    // naming each instance's evicted-run count — the window is bounded by
    // design, and the eviction is visible, not silent.
    for note in state.take_notes() {
        notifier.note(&note);
    }
    let payload = serde_json::to_string(&state.snapshot(unix_nanos_now()))
        // Unreachable for the plain derive structs; an honest empty-batch
        // skip beats a panic in the export path.
        .unwrap_or_default();
    if payload.is_empty() {
        return;
    }
    let mut last_err: Option<String> = None;
    let mut delivered_now = false;
    // Deliver the fresh cumulative snapshot FIRST so out-of-order stale
    // spooled snapshots never regress monotonic cumulative counters (AI-55 M4).
    match client::deliver(client, payload.clone()).await {
        PostOutcome::Delivered => {
            state.mark_delivered();
            *exported_batches = exported_batches.saturating_add(1);
            delivered_now = true;
        }
        PostOutcome::DeliveredWithRejections {
            rejected_points,
            error_message,
        } => {
            state.mark_delivered();
            state.note_rejected_points(rejected_points);
            *exported_batches = exported_batches.saturating_add(1);
            delivered_now = true;
            last_err = Some(format!(
                "partialSuccess rejected {rejected_points} point(s): {error_message}"
            ));
            notifier.note(&format!(
                "otlp export: the collector accepted the batch but REJECTED \
                 {rejected_points} point(s) (partialSuccess: {error_message}) — the \
                 hekma.otlp.dropped counter grew; check the collector's acceptance \
                 policy for the otlp-metrics families"
            ));
        }
        PostOutcome::Retryable(reason) | PostOutcome::Terminal(reason) => {
            state.note_dropped_batch();
            last_err = Some(reason.clone());
            if let Some(disk) = spool {
                if let Err(err) = disk.push(&payload) {
                    notifier.note(&format!(
                        "otlp export: could not spool failed batch to disk ({err}); \
                         batch dropped from disk spool"
                    ));
                }
            }
            notifier.note(&format!(
                "otlp export: the metrics batch was NOT delivered ({reason}) — the \
                 next flush re-exports the cumulative state; the \
                 hekma.otlp.dropped counter grew; supervision is unaffected"
            ));
        }
    }
    // Replay up to 8 spooled batches once the collector is healthy again;
    // evict poison-pill 4xx payloads (`Terminal`) loudly instead of wedging
    // the spool forever (AI-55 M4).
    if delivered_now {
        if let Some(disk) = spool {
            for (path, spooled_payload) in disk.peek(8) {
                match client::deliver(client, spooled_payload).await {
                    PostOutcome::Delivered | PostOutcome::DeliveredWithRejections { .. } => {
                        disk.ack(&path);
                        *exported_batches = exported_batches.saturating_add(1);
                    }
                    PostOutcome::Terminal(reason) => {
                        disk.ack(&path);
                        state.note_dropped_batch();
                        notifier.note(&format!(
                            "otlp export: evicted unrecoverable spooled batch ({reason}) \
                             so spool replay can continue"
                        ));
                    }
                    PostOutcome::Retryable(_) => {
                        break;
                    }
                }
            }
        }
    }
    if let Some(slot) = health {
        let mut h = slot.write().unwrap_or_else(|p| p.into_inner());
        h.queue_depth = queue.len();
        let _ = queue_depth;
        h.exported_batches = *exported_batches;
        h.dropped_events = state.dropped();
        h.spool_pending_bytes = spool.map_or(0, DiskSpool::pending_bytes);
        if delivered_now {
            h.last_success_at = Some(hekma_engine::format_rfc3339(hekma_engine::now_unix_secs()));
            h.last_error = last_err;
        } else if last_err.is_some() {
            h.last_error = last_err;
        }
    }
}

#[cfg(test)]
mod tests;
