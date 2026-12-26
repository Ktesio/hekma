//! Rolling/calendar UTC time-window budgets and binding-level cumulative caps
//! (Phase 4A / PR 4.1).
//!
//! Semver-additive companion to [`super::budget::TokenBudget`] and
//! [`super::cost::CostCap`]: adds `hourly`, `daily`, and `monthly` UTC window
//! scopes plus binding-level cumulative ceilings for wire/binding Runs that
//! carry no registered Agent Instance, without altering existing public
//! exhaustive structs or enums.

use serde::{Deserialize, Serialize};

use super::budget::BreachAction;
use super::cost::Micros;
use super::event::BreachDimension;

/// A UTC calendar time window for rolling/windowed token and dollar budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum TimeWindow {
    /// Current UTC hour (`YYYY-MM-DDTHH`).
    Hourly,
    /// Current UTC day (`YYYY-MM-DD`).
    Daily,
    /// Current UTC month (`YYYY-MM`).
    Monthly,
}

impl TimeWindow {
    /// All windows in evaluation precedence order (tightest window first).
    pub const ALL: [TimeWindow; 3] = [TimeWindow::Hourly, TimeWindow::Daily, TimeWindow::Monthly];

    /// Stable kebab-case wire spelling.
    pub fn as_str(&self) -> &'static str {
        match self {
            TimeWindow::Hourly => "hourly",
            TimeWindow::Daily => "daily",
            TimeWindow::Monthly => "monthly",
        }
    }

    /// Parse the wire form.
    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw {
            "hourly" => Some(TimeWindow::Hourly),
            "daily" => Some(TimeWindow::Daily),
            "monthly" => Some(TimeWindow::Monthly),
            _ => None,
        }
    }

    /// Derive the deterministic UTC bucket key from an RFC 3339 timestamp
    /// (e.g. `"2026-12-24T15:04:05Z"` → `"2026-12-24T15"`, `"2026-12-24"`,
    /// `"2026-12"`). Normalizes numeric offsets (e.g. `-02:00`, `+05:30`) to
    /// UTC and validates calendar dates via [`crate::time::parse_rfc3339`]
    /// (AI-55 M2).
    pub fn utc_bucket_key(&self, ts: &str) -> Option<String> {
        let (secs, _micros) = crate::time::parse_rfc3339(ts)?;
        let utc = crate::time::format_rfc3339(secs);
        match self {
            TimeWindow::Hourly => Some(utc[0..13].to_string()),
            TimeWindow::Daily => Some(utc[0..10].to_string()),
            TimeWindow::Monthly => Some(utc[0..7].to_string()),
        }
    }
}

impl std::fmt::Display for TimeWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What entity a window or binding-cumulative rollup is scoped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum WindowScopeKind {
    /// Scoped to a registered Agent Instance name.
    Instance,
    /// Scoped to a wire/proxy Binding name (team/project ceiling across wire Runs).
    Binding,
}

impl WindowScopeKind {
    /// Stable wire spelling.
    pub fn as_str(&self) -> &'static str {
        match self {
            WindowScopeKind::Instance => "instance",
            WindowScopeKind::Binding => "binding",
        }
    }

    /// Parse the wire spelling.
    pub fn from_wire(raw: &str) -> Option<Self> {
        match raw {
            "instance" => Some(WindowScopeKind::Instance),
            "binding" => Some(WindowScopeKind::Binding),
            _ => None,
        }
    }
}

/// All three UTC bucket keys derived from a single RFC 3339 timestamp.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UtcBuckets {
    pub hourly: String,
    pub daily: String,
    pub monthly: String,
}

impl UtcBuckets {
    /// Parse `(hourly, daily, monthly)` bucket keys from an RFC 3339 UTC timestamp.
    pub fn from_rfc3339(ts: &str) -> Option<Self> {
        Some(Self {
            hourly: TimeWindow::Hourly.utc_bucket_key(ts)?,
            daily: TimeWindow::Daily.utc_bucket_key(ts)?,
            monthly: TimeWindow::Monthly.utc_bucket_key(ts)?,
        })
    }

    /// Return the bucket key for a specific window.
    pub fn for_window(&self, window: TimeWindow) -> &str {
        match window {
            TimeWindow::Hourly => &self.hourly,
            TimeWindow::Daily => &self.daily,
            TimeWindow::Monthly => &self.monthly,
        }
    }
}

/// Optional rolling-window and binding-cumulative budget ceilings.
///
/// Every field is optional: an unset ceiling (`None`) never breaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WindowBudget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly_dollars_micros: Option<Micros>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_dollars_micros: Option<Micros>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_dollars_micros: Option<Micros>,
    /// Lifetime cumulative token cap across all Runs sharing a Binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding_cumulative_tokens: Option<u64>,
    /// Lifetime cumulative dollar cap across all Runs sharing a Binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding_cumulative_dollars_micros: Option<Micros>,
}

impl WindowBudget {
    /// An empty window budget with all ceilings unset.
    pub const fn none() -> Self {
        Self {
            hourly_tokens: None,
            daily_tokens: None,
            monthly_tokens: None,
            hourly_dollars_micros: None,
            daily_dollars_micros: None,
            monthly_dollars_micros: None,
            binding_cumulative_tokens: None,
            binding_cumulative_dollars_micros: None,
        }
    }

    /// Whether at least one window or binding-cumulative ceiling is configured.
    pub fn is_set(&self) -> bool {
        self.hourly_tokens.is_some()
            || self.daily_tokens.is_some()
            || self.monthly_tokens.is_some()
            || self.hourly_dollars_micros.is_some()
            || self.daily_dollars_micros.is_some()
            || self.monthly_dollars_micros.is_some()
            || self.binding_cumulative_tokens.is_some()
            || self.binding_cumulative_dollars_micros.is_some()
    }

    /// Merge `fallback` into any `None` fields of `self` (higher-precedence
    /// layers win per field).
    pub fn merge_fallback(&self, fallback: &WindowBudget) -> WindowBudget {
        WindowBudget {
            hourly_tokens: self.hourly_tokens.or(fallback.hourly_tokens),
            daily_tokens: self.daily_tokens.or(fallback.daily_tokens),
            monthly_tokens: self.monthly_tokens.or(fallback.monthly_tokens),
            hourly_dollars_micros: self
                .hourly_dollars_micros
                .or(fallback.hourly_dollars_micros),
            daily_dollars_micros: self.daily_dollars_micros.or(fallback.daily_dollars_micros),
            monthly_dollars_micros: self
                .monthly_dollars_micros
                .or(fallback.monthly_dollars_micros),
            binding_cumulative_tokens: self
                .binding_cumulative_tokens
                .or(fallback.binding_cumulative_tokens),
            binding_cumulative_dollars_micros: self
                .binding_cumulative_dollars_micros
                .or(fallback.binding_cumulative_dollars_micros),
        }
    }

    /// Tighten `self` with `other` (minimum ceiling per field — used for
    /// policy tie-breaking).
    pub fn tighten(&self, other: &WindowBudget) -> WindowBudget {
        fn min_u64(a: Option<u64>, b: Option<u64>) -> Option<u64> {
            match (a, b) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (Some(x), None) | (None, Some(x)) => Some(x),
                (None, None) => None,
            }
        }
        fn min_micros(a: Option<Micros>, b: Option<Micros>) -> Option<Micros> {
            match (a, b) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (Some(x), None) | (None, Some(x)) => Some(x),
                (None, None) => None,
            }
        }
        WindowBudget {
            hourly_tokens: min_u64(self.hourly_tokens, other.hourly_tokens),
            daily_tokens: min_u64(self.daily_tokens, other.daily_tokens),
            monthly_tokens: min_u64(self.monthly_tokens, other.monthly_tokens),
            hourly_dollars_micros: min_micros(
                self.hourly_dollars_micros,
                other.hourly_dollars_micros,
            ),
            daily_dollars_micros: min_micros(self.daily_dollars_micros, other.daily_dollars_micros),
            monthly_dollars_micros: min_micros(
                self.monthly_dollars_micros,
                other.monthly_dollars_micros,
            ),
            binding_cumulative_tokens: min_u64(
                self.binding_cumulative_tokens,
                other.binding_cumulative_tokens,
            ),
            binding_cumulative_dollars_micros: min_micros(
                self.binding_cumulative_dollars_micros,
                other.binding_cumulative_dollars_micros,
            ),
        }
    }

    /// Token ceiling for `window`.
    pub fn tokens_for(&self, window: TimeWindow) -> Option<u64> {
        match window {
            TimeWindow::Hourly => self.hourly_tokens,
            TimeWindow::Daily => self.daily_tokens,
            TimeWindow::Monthly => self.monthly_tokens,
        }
    }

    /// Dollar ceiling for `window`.
    pub fn dollars_for(&self, window: TimeWindow) -> Option<Micros> {
        match window {
            TimeWindow::Hourly => self.hourly_dollars_micros,
            TimeWindow::Daily => self.daily_dollars_micros,
            TimeWindow::Monthly => self.monthly_dollars_micros,
        }
    }
}

/// Observed totals for one scope (an Instance or a Binding) across the active
/// UTC hour/day/month buckets plus lifetime cumulative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WindowTotals {
    pub hourly_tokens: u64,
    pub daily_tokens: u64,
    pub monthly_tokens: u64,
    pub hourly_cost: Micros,
    pub daily_cost: Micros,
    pub monthly_cost: Micros,
    pub cumulative_tokens: u64,
    pub cumulative_cost: Micros,
}

impl WindowTotals {
    /// Observed tokens in `window`.
    pub fn tokens_for(&self, window: TimeWindow) -> u64 {
        match window {
            TimeWindow::Hourly => self.hourly_tokens,
            TimeWindow::Daily => self.daily_tokens,
            TimeWindow::Monthly => self.monthly_tokens,
        }
    }

    /// Observed cost in `window`.
    pub fn cost_for(&self, window: TimeWindow) -> Micros {
        match window {
            TimeWindow::Hourly => self.hourly_cost,
            TimeWindow::Daily => self.daily_cost,
            TimeWindow::Monthly => self.monthly_cost,
        }
    }
}

/// One window or binding-cumulative breach decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WindowBreach {
    pub scope_kind: WindowScopeKind,
    pub scope_key: String,
    /// `Some(window)` for a time-window breach; `None` for a binding-level
    /// cumulative breach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<TimeWindow>,
    pub dimension: BreachDimension,
    pub action: BreachAction,
    pub limit: u64,
    pub observed: u64,
    /// The UTC bucket key (or `"all"` for binding-cumulative) that tripped.
    pub bucket_key: String,
}

impl WindowBreach {
    /// Construct a [`WindowBreach`] value (for cross-crate tests and callers).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        scope_kind: WindowScopeKind,
        scope_key: impl Into<String>,
        window: Option<TimeWindow>,
        dimension: BreachDimension,
        action: BreachAction,
        limit: u64,
        observed: u64,
        bucket_key: impl Into<String>,
    ) -> Self {
        Self {
            scope_kind,
            scope_key: scope_key.into(),
            window,
            dimension,
            action,
            limit,
            observed,
            bucket_key: bucket_key.into(),
        }
    }

    /// Deterministic latch scope identifier persisted in `run_latches.scope`
    /// so window breaches re-arm automatically when the UTC bucket rolls over
    /// without colliding with `per-run` or `cumulative` latches.
    pub fn latch_scope_key(&self) -> String {
        match (self.scope_kind, self.window) {
            (WindowScopeKind::Instance, Some(w)) => {
                format!("window:{}:{}", w.as_str(), self.bucket_key)
            }
            (WindowScopeKind::Binding, Some(w)) => {
                format!("binding:{}:{}", w.as_str(), self.bucket_key)
            }
            (WindowScopeKind::Binding, None) => "binding:cumulative".to_string(),
            (WindowScopeKind::Instance, None) => "instance:cumulative".to_string(),
        }
    }

    /// Human-readable scope label for breach notes and telemetry.
    pub fn scope_label(&self) -> &'static str {
        match self.window {
            Some(TimeWindow::Hourly) => "hourly",
            Some(TimeWindow::Daily) => "daily",
            Some(TimeWindow::Monthly) => "monthly",
            None => "binding-cumulative",
        }
    }
}

/// Pure, I/O-free evaluator for rolling UTC window and binding-cumulative
/// budgets (mirrors [`super::budget::BudgetEvaluator`] and
/// [`super::cost::CostEvaluator`]).
pub struct WindowBudgetEvaluator;

impl WindowBudgetEvaluator {
    /// Evaluate observed totals against `budget` at `buckets`.
    ///
    /// - Threshold semantics: `>=` (at-or-over ceiling).
    /// - Evaluation order: token dimension first, then dollar dimension;
    ///   within each dimension `hourly` → `daily` → `monthly`, then
    ///   `binding-cumulative` (only when `scope_kind == Binding`).
    /// - Dollar ceilings are inert unless `priced` is `true` (AD-8).
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_windows(
        scope_kind: WindowScopeKind,
        scope_key: &str,
        buckets: &UtcBuckets,
        totals: &WindowTotals,
        budget: &WindowBudget,
        token_action: BreachAction,
        cost_action: BreachAction,
        priced: bool,
    ) -> Vec<WindowBreach> {
        let mut breaches = Vec::new();
        // 1. Token dimension (hourly -> daily -> monthly -> binding-cumulative).
        for window in TimeWindow::ALL {
            if let Some(limit) = budget.tokens_for(window) {
                let observed = totals.tokens_for(window);
                if observed >= limit {
                    breaches.push(WindowBreach {
                        scope_kind,
                        scope_key: scope_key.to_string(),
                        window: Some(window),
                        dimension: BreachDimension::Tokens,
                        action: token_action,
                        limit,
                        observed,
                        bucket_key: buckets.for_window(window).to_string(),
                    });
                }
            }
        }
        if scope_kind == WindowScopeKind::Binding {
            if let Some(limit) = budget.binding_cumulative_tokens {
                if totals.cumulative_tokens >= limit {
                    breaches.push(WindowBreach {
                        scope_kind,
                        scope_key: scope_key.to_string(),
                        window: None,
                        dimension: BreachDimension::Tokens,
                        action: token_action,
                        limit,
                        observed: totals.cumulative_tokens,
                        bucket_key: "all".to_string(),
                    });
                }
            }
        }
        // 2. Dollar dimension (inert when unpriced).
        if priced {
            for window in TimeWindow::ALL {
                if let Some(limit) = budget.dollars_for(window) {
                    let observed = totals.cost_for(window);
                    if observed >= limit {
                        breaches.push(WindowBreach {
                            scope_kind,
                            scope_key: scope_key.to_string(),
                            window: Some(window),
                            dimension: BreachDimension::Dollars,
                            action: cost_action,
                            limit: u64::try_from(limit.get()).unwrap_or(0),
                            observed: u64::try_from(observed.get()).unwrap_or(0),
                            bucket_key: buckets.for_window(window).to_string(),
                        });
                    }
                }
            }
            if scope_kind == WindowScopeKind::Binding {
                if let Some(limit) = budget.binding_cumulative_dollars_micros {
                    if totals.cumulative_cost >= limit {
                        breaches.push(WindowBreach {
                            scope_kind,
                            scope_key: scope_key.to_string(),
                            window: None,
                            dimension: BreachDimension::Dollars,
                            action: cost_action,
                            limit: u64::try_from(limit.get()).unwrap_or(0),
                            observed: u64::try_from(totals.cumulative_cost.get()).unwrap_or(0),
                            bucket_key: "all".to_string(),
                        });
                    }
                }
            }
        }
        breaches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_buckets_parse_cleanly_and_reject_malformed_timestamps() {
        let b = UtcBuckets::from_rfc3339("2026-12-24T23:59:59Z").unwrap();
        assert_eq!(b.hourly, "2026-12-24T23");
        assert_eq!(b.daily, "2026-12-24");
        assert_eq!(b.monthly, "2026-12");
        assert_eq!(b.for_window(TimeWindow::Hourly), "2026-12-24T23");
        assert_eq!(b.for_window(TimeWindow::Daily), "2026-12-24");
        assert_eq!(b.for_window(TimeWindow::Monthly), "2026-12");

        // Rollover into next hour/day/month/year produces distinct bucket keys.
        let next = UtcBuckets::from_rfc3339("2027-01-01T00:00:00Z").unwrap();
        assert_ne!(b.hourly, next.hourly);
        assert_ne!(b.daily, next.daily);
        assert_ne!(b.monthly, next.monthly);
        assert_eq!(next.hourly, "2027-01-01T00");
        assert_eq!(next.daily, "2027-01-01");
        assert_eq!(next.monthly, "2027-01");

        // Reject short / invalid timestamps.
        assert!(UtcBuckets::from_rfc3339("short").is_none());
        assert!(UtcBuckets::from_rfc3339("2026-13-01T00:00:00Z").is_none());
        assert!(UtcBuckets::from_rfc3339("2026-12-01T24:00:00Z").is_none());
    }

    #[test]
    fn window_evaluator_enforces_precedence_threshold_and_rearm_keys() {
        let b1 = UtcBuckets::from_rfc3339("2026-12-24T10:15:00Z").unwrap();
        let b2 = UtcBuckets::from_rfc3339("2026-12-24T11:00:00Z").unwrap();
        let mut budget = WindowBudget::none();
        budget.hourly_tokens = Some(1_000);
        budget.daily_tokens = Some(5_000);
        budget.daily_dollars_micros = Some(Micros(2_000_000));
        assert!(budget.is_set());

        let totals = WindowTotals {
            hourly_tokens: 1_000,
            daily_tokens: 6_000,
            daily_cost: Micros(2_000_000),
            ..Default::default()
        };

        // Priced: hourly token, daily token, and daily dollar all fire without
        // hourly shadowing daily (AI-55 M3).
        let fired = WindowBudgetEvaluator::evaluate_windows(
            WindowScopeKind::Instance,
            "coder",
            &b1,
            &totals,
            &budget,
            BreachAction::Pause,
            BreachAction::Block,
            true,
        );
        assert_eq!(fired.len(), 3);
        assert_eq!(fired[0].dimension, BreachDimension::Tokens);
        assert_eq!(fired[0].window, Some(TimeWindow::Hourly));
        assert_eq!(fired[0].latch_scope_key(), "window:hourly:2026-12-24T10");
        assert_eq!(fired[1].dimension, BreachDimension::Tokens);
        assert_eq!(fired[1].window, Some(TimeWindow::Daily));
        assert_eq!(fired[2].dimension, BreachDimension::Dollars);
        assert_eq!(fired[2].window, Some(TimeWindow::Daily));
        assert_eq!(fired[2].action, BreachAction::Block);

        // Next hour has a distinct latch scope key (automatic window re-arm).
        let fired_next = WindowBudgetEvaluator::evaluate_windows(
            WindowScopeKind::Instance,
            "coder",
            &b2,
            &totals,
            &budget,
            BreachAction::Pause,
            BreachAction::Block,
            false, // unpriced => dollar cap inert
        );
        assert_eq!(fired_next.len(), 2);
        assert_eq!(
            fired_next[0].latch_scope_key(),
            "window:hourly:2026-12-24T11"
        );
    }

    #[test]
    fn binding_cumulative_caps_fire_only_on_binding_scope() {
        let b = UtcBuckets::from_rfc3339("2026-12-24T10:15:00Z").unwrap();
        let mut budget = WindowBudget::none();
        budget.binding_cumulative_tokens = Some(10_000);
        budget.binding_cumulative_dollars_micros = Some(Micros(5_000_000));

        let totals = WindowTotals {
            cumulative_tokens: 10_000,
            cumulative_cost: Micros(5_500_000),
            ..Default::default()
        };

        // On Instance scope, binding-cumulative fields do not fire.
        let inst = WindowBudgetEvaluator::evaluate_windows(
            WindowScopeKind::Instance,
            "coder",
            &b,
            &totals,
            &budget,
            BreachAction::Warn,
            BreachAction::Warn,
            true,
        );
        assert!(inst.is_empty());

        // On Binding scope, both fire.
        let bind = WindowBudgetEvaluator::evaluate_windows(
            WindowScopeKind::Binding,
            "team-alpha",
            &b,
            &totals,
            &budget,
            BreachAction::Block,
            BreachAction::Block,
            true,
        );
        assert_eq!(bind.len(), 2);
        assert_eq!(bind[0].scope_kind, WindowScopeKind::Binding);
        assert_eq!(bind[0].window, None);
        assert_eq!(bind[0].latch_scope_key(), "binding:cumulative");
        assert_eq!(bind[1].dimension, BreachDimension::Dollars);
    }

    #[test]
    fn merge_fallback_and_tighten_follow_precedence_and_min_rules() {
        let mut high = WindowBudget::none();
        high.hourly_tokens = Some(500);
        let mut low = WindowBudget::none();
        low.hourly_tokens = Some(200);
        low.daily_tokens = Some(1_000);

        let merged = high.merge_fallback(&low);
        assert_eq!(merged.hourly_tokens, Some(500));
        assert_eq!(merged.daily_tokens, Some(1_000));

        let tightened = high.tighten(&low);
        assert_eq!(tightened.hourly_tokens, Some(200));
        assert_eq!(tightened.daily_tokens, Some(1_000));
    }

    #[test]
    fn utc_buckets_normalize_numeric_offsets_and_reject_invalid_dates() {
        // 23:30-02:00 is 01:30Z on the NEXT UTC day! (AI-55 M2)
        let shifted = UtcBuckets::from_rfc3339("2026-12-24T23:30:00-02:00").unwrap();
        assert_eq!(shifted.hourly, "2026-12-25T01");
        assert_eq!(shifted.daily, "2026-12-25");
        assert_eq!(shifted.monthly, "2026-12");

        // Invalid calendar dates and garbage strings are rejected.
        assert!(UtcBuckets::from_rfc3339("2026-02-30T10:00:00Z").is_none());
        assert!(UtcBuckets::from_rfc3339("2026-02-30T10garbage").is_none());
    }

    #[test]
    fn evaluator_returns_both_hourly_and_daily_breaches_without_shadowing() {
        // AI-55 M3: hourly breach must not suppress daily/monthly evaluation.
        let b = UtcBuckets::from_rfc3339("2026-12-24T15:00:00Z").unwrap();
        let mut budget = WindowBudget::none();
        budget.hourly_tokens = Some(100);
        budget.daily_tokens = Some(200);
        budget.monthly_tokens = Some(500);
        let totals = WindowTotals {
            hourly_tokens: 250,
            daily_tokens: 250,
            monthly_tokens: 250,
            ..WindowTotals::default()
        };
        let breaches = WindowBudgetEvaluator::evaluate_windows(
            WindowScopeKind::Instance,
            "coder",
            &b,
            &totals,
            &budget,
            BreachAction::Block,
            BreachAction::Block,
            false,
        );
        assert_eq!(breaches.len(), 2);
        assert_eq!(breaches[0].window, Some(TimeWindow::Hourly));
        assert_eq!(breaches[1].window, Some(TimeWindow::Daily));

        // Cover TimeWindow & WindowScopeKind wire parsing + Display.
        for w in TimeWindow::ALL {
            assert_eq!(TimeWindow::from_wire(w.as_str()), Some(w));
            assert_eq!(w.to_string(), w.as_str());
        }
        assert_eq!(TimeWindow::from_wire("weekly"), None);
        for sk in [WindowScopeKind::Instance, WindowScopeKind::Binding] {
            assert_eq!(WindowScopeKind::from_wire(sk.as_str()), Some(sk));
        }
        assert_eq!(WindowScopeKind::from_wire("fleet"), None);

        // Full merge_fallback and tighten across all 8 fields.
        let a = WindowBudget {
            hourly_tokens: Some(100),
            daily_tokens: None,
            monthly_tokens: Some(3000),
            hourly_dollars_micros: Some(Micros(10)),
            daily_dollars_micros: None,
            monthly_dollars_micros: Some(Micros(300)),
            binding_cumulative_tokens: Some(5000),
            binding_cumulative_dollars_micros: None,
        };
        let b2 = WindowBudget {
            hourly_tokens: Some(50),
            daily_tokens: Some(500),
            monthly_tokens: Some(4000),
            hourly_dollars_micros: Some(Micros(5)),
            daily_dollars_micros: Some(Micros(50)),
            monthly_dollars_micros: Some(Micros(200)),
            binding_cumulative_tokens: Some(4000),
            binding_cumulative_dollars_micros: Some(Micros(900)),
        };
        let m = a.merge_fallback(&b2);
        assert_eq!(m.daily_tokens, Some(500));
        assert_eq!(m.binding_cumulative_dollars_micros, Some(Micros(900)));
        let t = a.tighten(&b2);
        assert_eq!(t.hourly_tokens, Some(50));
        assert_eq!(t.monthly_dollars_micros, Some(Micros(200)));
        assert_eq!(t.binding_cumulative_tokens, Some(4000));
    }
}
