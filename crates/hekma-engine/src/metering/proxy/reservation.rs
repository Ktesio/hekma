//! Opt-in pre-flight spend reservation (`budget.strict_reservation`, Phase 4A / PR 4.2).
//!
//! Prevents parallel bursts of in-flight calls on the same Run from collectively
//! overshooting a hard dollar Cost Cap before upstream responses arrive.
//! Engine-owned inside [`super::forward::ProxyShared`] (zero globals,
//! `embed_clean`-compliant), with an RAII [`ReservationGuard`] that releases
//! reserved micro-dollars automatically on completion, error, or disconnect.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::domain::{cost_micros, Micros, Rate};

/// Conservative default `max_tokens` ceiling when the request JSON omits an
/// explicit `max_tokens` / `max_completion_tokens` / `maxOutputTokens`.
const DEFAULT_MAX_OUTPUT_TOKENS: u64 = 4_096;

/// Per-Run opt-in strict reservation configuration (`budget.strict_reservation`).
#[derive(Clone, Copy, Debug)]
struct StrictRunBudget {
    cap_micros: Micros,
    rate: Rate,
    observed_micros: Micros,
}

/// Engine-owned per-Run in-flight micro-dollar reservation tracker.
#[derive(Debug, Default)]
pub(crate) struct SpendReservations {
    inner: Mutex<HashMap<String, i64>>,
    strict_runs: Mutex<HashMap<String, StrictRunBudget>>,
}

/// RAII guard that releases a pre-flight micro-dollar reservation on drop.
#[derive(Debug)]
pub(crate) struct ReservationGuard {
    tracker: Arc<SpendReservations>,
    run_id: String,
    reserved_micros: i64,
    released: bool,
}

impl Drop for ReservationGuard {
    fn drop(&mut self) {
        if !self.released && self.reserved_micros > 0 {
            self.tracker.release(&self.run_id, self.reserved_micros);
            self.released = true;
        }
    }
}

/// Result of attempting a pre-flight spend reservation.
#[derive(Debug)]
pub(crate) enum ReserveOutcome {
    /// Headroom was available and `guard` holds the reservation until drop.
    Reserved(ReservationGuard),
    /// Adding `estimated_micros` to `observed_micros + in_flight_micros` would
    /// exceed `cap_micros`.
    Exhausted {
        cap_micros: i64,
        projected_micros: i64,
    },
}

impl SpendReservations {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Record committed cost against a Run so subsequent pre-flight checks
    /// immediately observe the committed spend before the in-flight
    /// [`ReservationGuard`] drops (eliminating TOCTOU bursts — AI-55 C3).
    pub(crate) fn record_observed_cost(&self, run_id: &str, delta_micros: Micros) {
        if delta_micros.get() <= 0 {
            return;
        }
        let mut guard = self.strict_runs.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(entry) = guard.get_mut(run_id) {
            entry.observed_micros = entry.observed_micros.saturating_add(delta_micros);
        }
    }

    /// Check and atomically reserve upper-bound spend for `run_id` using the
    /// live `RunSnapshot` cap, rate, and committed baseline cost (AI-55 C3).
    pub(crate) fn try_reserve_with_budget(
        self: &Arc<Self>,
        run_id: &str,
        cap_micros: Micros,
        rate: Rate,
        snapshot_observed_micros: Micros,
        request_body: &[u8],
    ) -> Result<ReservationGuard, (i64, i64)> {
        let observed = {
            let mut map = self.strict_runs.lock().unwrap_or_else(|p| p.into_inner());
            let entry = map
                .entry(run_id.to_string())
                .and_modify(|e| {
                    e.cap_micros = cap_micros;
                    e.rate = rate;
                    if snapshot_observed_micros.get() > e.observed_micros.get() {
                        e.observed_micros = snapshot_observed_micros;
                    }
                })
                .or_insert(StrictRunBudget {
                    cap_micros,
                    rate,
                    observed_micros: snapshot_observed_micros,
                });
            entry.observed_micros
        };
        let est = Self::estimate_upper_bound(request_body, &rate);
        match self.try_reserve(run_id, observed, cap_micros, est) {
            ReserveOutcome::Reserved(guard) => Ok(guard),
            ReserveOutcome::Exhausted {
                cap_micros,
                projected_micros,
            } => Err((cap_micros, projected_micros)),
        }
    }

    /// Estimate conservative upper-bound micro-dollar cost for an outgoing
    /// request from its byte length (`~4 bytes/token`) and requested output
    /// token ceiling (`max_tokens`, `max_completion_tokens`, or
    /// `generationConfig.maxOutputTokens`).
    pub(crate) fn estimate_upper_bound(request_body: &[u8], rate: &Rate) -> Micros {
        // Rough conservative token ceiling for prompt: ceil(bytes / 4), at least 1.
        let est_input = ((request_body.len() as u64).saturating_add(3) / 4).max(1);
        let est_output =
            extract_max_output_tokens(request_body).unwrap_or(DEFAULT_MAX_OUTPUT_TOKENS);
        cost_micros(est_input, est_output, rate)
    }

    /// Atomically check `observed_micros + in_flight + estimated_micros <= cap_micros`
    /// and reserve `estimated_micros` if headroom permits.
    pub(crate) fn try_reserve(
        self: &Arc<Self>,
        run_id: &str,
        observed_micros: Micros,
        cap_micros: Micros,
        estimated_micros: Micros,
    ) -> ReserveOutcome {
        let est = estimated_micros.get().max(0);
        let cap = cap_micros.get().max(0);
        let observed = observed_micros.get().max(0);

        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let in_flight = guard.get(run_id).copied().unwrap_or(0).max(0);
        let projected = observed.saturating_add(in_flight).saturating_add(est);
        if projected > cap {
            return ReserveOutcome::Exhausted {
                cap_micros: cap,
                projected_micros: projected,
            };
        }
        if est > 0 {
            *guard.entry(run_id.to_string()).or_insert(0) = in_flight.saturating_add(est);
        }
        drop(guard);

        ReserveOutcome::Reserved(ReservationGuard {
            tracker: Arc::clone(self),
            run_id: run_id.to_string(),
            reserved_micros: est,
            released: false,
        })
    }

    /// Current in-flight reserved micro-dollars for `run_id` (observability / tests).
    #[cfg(test)]
    pub(crate) fn in_flight_micros(&self, run_id: &str) -> i64 {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(run_id)
            .copied()
            .unwrap_or(0)
    }

    fn release(&self, run_id: &str, amount: i64) {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(slot) = guard.get_mut(run_id) {
            *slot = slot.saturating_sub(amount);
            if *slot <= 0 {
                guard.remove(run_id);
            }
        }
    }
}

fn extract_max_output_tokens(body: &[u8]) -> Option<u64> {
    let val: serde_json::Value = serde_json::from_slice(body).ok()?;
    val.get("max_completion_tokens")
        .and_then(|v| v.as_u64())
        .or_else(|| val.get("max_tokens").and_then(|v| v.as_u64()))
        .or_else(|| val.get("max_output_tokens").and_then(|v| v.as_u64()))
        .or_else(|| {
            val.pointer("/generationConfig/maxOutputTokens")
                .and_then(|v| v.as_u64())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_reservations_block_burst_overshoot_and_release_on_drop() {
        let tracker = Arc::new(SpendReservations::new());
        let rate = Rate::new(10_000_000, 10_000_000); // $10/1M in & out
        let body = br#"{"model":"gpt-4o","max_tokens":100000,"messages":[{"role":"user","content":"hi"}]}"#;
        let est = SpendReservations::estimate_upper_bound(body, &rate);
        // ~100k output @ $10/1M ~= $1.00 = 1_000_000 micros (+ tiny input).
        assert!(est.get() >= 1_000_000 && est.get() < 1_010_000, "{est:?}");

        let cap = Micros(2_500_000); // $2.50 cap -> fits 2 concurrent calls, blocks 3rd
        let g1 = match tracker.try_reserve("run-1", Micros::ZERO, cap, est) {
            ReserveOutcome::Reserved(g) => g,
            ReserveOutcome::Exhausted { .. } => panic!("first call should fit"),
        };
        let g2 = match tracker.try_reserve("run-1", Micros::ZERO, cap, est) {
            ReserveOutcome::Reserved(g) => g,
            ReserveOutcome::Exhausted { .. } => panic!("second call should fit"),
        };
        assert!(matches!(
            tracker.try_reserve("run-1", Micros::ZERO, cap, est),
            ReserveOutcome::Exhausted { .. }
        ));

        // Dropping g1 frees headroom immediately so a 3rd call can proceed.
        drop(g1);
        let g3 = match tracker.try_reserve("run-1", Micros::ZERO, cap, est) {
            ReserveOutcome::Reserved(g) => g,
            ReserveOutcome::Exhausted { .. } => panic!("third call should fit after release"),
        };
        drop(g2);
        drop(g3);
        assert_eq!(tracker.in_flight_micros("run-1"), 0);

        // Exercise try_reserve_with_budget + record_observed_cost baseline tracking.
        let g4 = tracker
            .try_reserve_with_budget("run-2", Micros(2_500_000), rate, Micros::ZERO, body)
            .expect("first strict reservation fits");
        tracker.record_observed_cost("run-2", Micros(0)); // zero delta ignored
        tracker.record_observed_cost("run-2", Micros(1_600_000));
        // Now observed (1.6M) + in_flight (~1.0M) + next (~1.0M) > 2.5M -> Exhausted!
        assert!(tracker
            .try_reserve_with_budget("run-2", Micros(2_500_000), rate, Micros(1_000_000), body)
            .is_err());
        drop(g4);
        // After dropping g4, observed (1.6M) + next (~1.0M) > 2.5M still exhausted,
        // while raising the cap to 3.0M allows it again.
        let g5 = tracker
            .try_reserve_with_budget("run-2", Micros(3_000_000), rate, Micros(1_700_000), body)
            .expect("raised cap permits reservation");
        drop(g5);
    }

    #[test]
    fn extract_max_output_tokens_handles_openai_anthropic_and_gemini() {
        assert_eq!(
            extract_max_output_tokens(br#"{"max_completion_tokens":2048,"max_tokens":512}"#),
            Some(2048)
        );
        assert_eq!(
            extract_max_output_tokens(br#"{"max_tokens":1024}"#),
            Some(1024)
        );
        assert_eq!(
            extract_max_output_tokens(br#"{"max_output_tokens":4096}"#),
            Some(4096)
        );
        assert_eq!(
            extract_max_output_tokens(br#"{"generationConfig":{"maxOutputTokens":8192}}"#),
            Some(8192)
        );
        assert_eq!(extract_max_output_tokens(b"not json"), None);
    }
}
