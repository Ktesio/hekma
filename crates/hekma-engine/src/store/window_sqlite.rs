//! Schema v34 storage for rolling UTC time-window rollups, binding-level
//! cumulative rollups, per-Policy window limits, and per-model rate tiers /
//! pricing catalog provenance (Phase 4A / PR 4.1 + PR 4.2).

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};

use super::sqlite::backend;
use crate::domain::pricing_catalog::{PriceProvenance, RateTiers};
use crate::domain::window_budget::{
    TimeWindow, UtcBuckets, WindowBudget, WindowScopeKind, WindowTotals,
};
use crate::domain::{BreachAction, BreachDimension, Micros, Rate, RunId};
use crate::ports::StoreError;

/// Schema v34 DDL (additive):
/// - `usage_window_rollups`: UTC hourly/daily/monthly + cumulative rollups
///   scoped by `('instance', name)` or `('binding', binding_name)`.
/// - `policy_window_limits`: JSON-encoded [`WindowBudget`] per Policy name.
/// - `policy_rate_tiers`: optional `cache_write` / `reasoning` micro rates and
///   [`PriceProvenance`] (`configured` | `catalog` | `reconciled`) per
///   `(policy_name, model)`.
pub(super) const SCHEMA_V34: &str = "\
CREATE TABLE IF NOT EXISTS usage_window_rollups (
    scope_kind    TEXT NOT NULL CHECK (scope_kind IN ('instance', 'binding')),
    scope_key     TEXT NOT NULL,
    window_kind   TEXT NOT NULL CHECK (window_kind IN ('hourly', 'daily', 'monthly', 'cumulative')),
    bucket_key    TEXT NOT NULL,
    input_tokens  INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    cached_tokens INTEGER NOT NULL DEFAULT 0,
    cost_micros   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (scope_kind, scope_key, window_kind, bucket_key)
);
CREATE TABLE IF NOT EXISTS policy_window_limits (
    policy_name TEXT PRIMARY KEY REFERENCES policies(name) ON DELETE CASCADE,
    limits_json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS policy_rate_tiers (
    policy_name              TEXT NOT NULL REFERENCES policies(name) ON DELETE CASCADE,
    model                    TEXT NOT NULL,
    cache_write_micros_per_1m INTEGER,
    reasoning_micros_per_1m  INTEGER,
    provenance               TEXT NOT NULL CHECK (provenance IN ('configured', 'catalog', 'reconciled')),
    PRIMARY KEY (policy_name, model)
);
";

/// Apply schema v34 atomically.
pub(super) fn migrate_v34(conn: &Connection) -> Result<(), StoreError> {
    super::runs_sqlite::migrate_runs_step(conn, 34, SCHEMA_V34)
}

#[allow(clippy::too_many_arguments)]
fn upsert_bucket(
    conn: &Connection,
    scope_kind: &str,
    scope_key: &str,
    window_kind: &str,
    bucket_key: &str,
    input_tokens: u64,
    output_tokens: u64,
    cached_tokens: u64,
    cost_micros: i64,
) -> Result<(u64, Micros), StoreError> {
    let mut stmt = conn
        .prepare_cached(
            "INSERT INTO usage_window_rollups
                (scope_kind, scope_key, window_kind, bucket_key, input_tokens, output_tokens, cached_tokens, cost_micros)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(scope_kind, scope_key, window_kind, bucket_key) DO UPDATE SET
                input_tokens  = input_tokens + excluded.input_tokens,
                output_tokens = output_tokens + excluded.output_tokens,
                cached_tokens = cached_tokens + excluded.cached_tokens,
                cost_micros   = cost_micros + excluded.cost_micros
             RETURNING input_tokens, output_tokens, cost_micros",
        )
        .map_err(backend)?;
    let (inp, out, cost): (i64, i64, i64) = stmt
        .query_row(
            params![
                scope_kind,
                scope_key,
                window_kind,
                bucket_key,
                input_tokens.min(i64::MAX as u64) as i64,
                output_tokens.min(i64::MAX as u64) as i64,
                cached_tokens.min(i64::MAX as u64) as i64,
                cost_micros,
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(backend)?;
    let total_tokens = (inp.max(0) as u64).saturating_add(out.max(0) as u64);
    Ok((total_tokens, Micros(cost.max(0))))
}

fn read_bucket(
    conn: &Connection,
    scope_kind: &str,
    scope_key: &str,
    window_kind: &str,
    bucket_key: &str,
) -> Result<(u64, Micros), StoreError> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT input_tokens, output_tokens, cost_micros
             FROM usage_window_rollups
             WHERE scope_kind = ?1 AND scope_key = ?2 AND window_kind = ?3 AND bucket_key = ?4",
        )
        .map_err(backend)?;
    let row: Option<(i64, i64, i64)> = stmt
        .query_row(
            params![scope_kind, scope_key, window_kind, bucket_key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(backend)?;
    Ok(match row {
        Some((inp, out, cost)) => (
            (inp.max(0) as u64).saturating_add(out.max(0) as u64),
            Micros(cost.max(0)),
        ),
        None => (0, Micros::ZERO),
    })
}

impl super::SqliteStore {
    /// Fold one usage delta into the active UTC `hourly`, `daily`, `monthly`,
    /// and `cumulative` buckets for `(scope_kind, scope_key)` and return the
    /// resulting [`WindowTotals`].
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fold_window_usage(
        &self,
        scope_kind: WindowScopeKind,
        scope_key: &str,
        buckets: &UtcBuckets,
        input_tokens: u64,
        output_tokens: u64,
        cached_tokens: u64,
        cost_micros: Micros,
    ) -> Result<WindowTotals, StoreError> {
        let conn = self.conn();
        let kind = scope_kind.as_str();
        let cost = cost_micros.get().max(0);

        let (hourly_tokens, hourly_cost) = upsert_bucket(
            conn,
            kind,
            scope_key,
            TimeWindow::Hourly.as_str(),
            &buckets.hourly,
            input_tokens,
            output_tokens,
            cached_tokens,
            cost,
        )?;
        let (daily_tokens, daily_cost) = upsert_bucket(
            conn,
            kind,
            scope_key,
            TimeWindow::Daily.as_str(),
            &buckets.daily,
            input_tokens,
            output_tokens,
            cached_tokens,
            cost,
        )?;
        let (monthly_tokens, monthly_cost) = upsert_bucket(
            conn,
            kind,
            scope_key,
            TimeWindow::Monthly.as_str(),
            &buckets.monthly,
            input_tokens,
            output_tokens,
            cached_tokens,
            cost,
        )?;
        let (cumulative_tokens, cumulative_cost) = upsert_bucket(
            conn,
            kind,
            scope_key,
            "cumulative",
            "all",
            input_tokens,
            output_tokens,
            cached_tokens,
            cost,
        )?;

        Ok(WindowTotals {
            hourly_tokens,
            daily_tokens,
            monthly_tokens,
            hourly_cost,
            daily_cost,
            monthly_cost,
            cumulative_tokens,
            cumulative_cost,
        })
    }

    /// Read current [`WindowTotals`] for `(scope_kind, scope_key)` at `buckets`.
    pub(crate) fn read_window_totals(
        &self,
        scope_kind: WindowScopeKind,
        scope_key: &str,
        buckets: &UtcBuckets,
    ) -> Result<WindowTotals, StoreError> {
        let conn = self.conn();
        let kind = scope_kind.as_str();
        let (hourly_tokens, hourly_cost) = read_bucket(
            conn,
            kind,
            scope_key,
            TimeWindow::Hourly.as_str(),
            &buckets.hourly,
        )?;
        let (daily_tokens, daily_cost) = read_bucket(
            conn,
            kind,
            scope_key,
            TimeWindow::Daily.as_str(),
            &buckets.daily,
        )?;
        let (monthly_tokens, monthly_cost) = read_bucket(
            conn,
            kind,
            scope_key,
            TimeWindow::Monthly.as_str(),
            &buckets.monthly,
        )?;
        let (cumulative_tokens, cumulative_cost) =
            read_bucket(conn, kind, scope_key, "cumulative", "all")?;

        Ok(WindowTotals {
            hourly_tokens,
            daily_tokens,
            monthly_tokens,
            hourly_cost,
            daily_cost,
            monthly_cost,
            cumulative_tokens,
            cumulative_cost,
        })
    }

    /// Persist (or clear when empty) window/binding ceilings for `policy_name`.
    pub(crate) fn set_policy_window_limits(
        &self,
        policy_name: &str,
        budget: &WindowBudget,
    ) -> Result<(), StoreError> {
        if !budget.is_set() {
            self.conn()
                .execute(
                    "DELETE FROM policy_window_limits WHERE policy_name = ?1",
                    params![policy_name],
                )
                .map_err(backend)?;
            return Ok(());
        }
        let json = serde_json::to_string(budget).map_err(|e| {
            StoreError::Backend(format!("could not encode policy window limits: {e}"))
        })?;
        self.conn()
            .execute(
                "INSERT INTO policy_window_limits (policy_name, limits_json)
                 VALUES (?1, ?2)
                 ON CONFLICT(policy_name) DO UPDATE SET limits_json = excluded.limits_json",
                params![policy_name, json],
            )
            .map_err(backend)?;
        Ok(())
    }

    /// Read window/binding ceilings stored for `policy_name`.
    pub(crate) fn get_policy_window_limits(
        &self,
        policy_name: &str,
    ) -> Result<WindowBudget, StoreError> {
        let raw: Option<String> = self
            .conn()
            .query_row(
                "SELECT limits_json FROM policy_window_limits WHERE policy_name = ?1",
                params![policy_name],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)?;
        match raw {
            Some(json) => serde_json::from_str(&json).map_err(|e| {
                StoreError::Backend(format!(
                    "corrupt policy_window_limits for '{policy_name}': {e}"
                ))
            }),
            None => Ok(WindowBudget::none()),
        }
    }

    /// Read all stored policy window limits keyed by policy name.
    pub(crate) fn all_policy_window_limits(
        &self,
    ) -> Result<BTreeMap<String, WindowBudget>, StoreError> {
        let mut stmt = self
            .conn()
            .prepare_cached("SELECT policy_name, limits_json FROM policy_window_limits")
            .map_err(backend)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(backend)?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (name, json) = row.map_err(backend)?;
            let parsed: WindowBudget = serde_json::from_str(&json).map_err(|e| {
                StoreError::Backend(format!("corrupt policy_window_limits for '{name}': {e}"))
            })?;
            out.insert(name, parsed);
        }
        Ok(out)
    }

    /// Store extended rate tiers + provenance for `(policy_name, model)`.
    pub(crate) fn set_policy_rate_tier(
        &self,
        policy_name: &str,
        model: &str,
        tiers: &RateTiers,
    ) -> Result<(), StoreError> {
        self.conn()
            .execute(
                "INSERT INTO policy_rate_tiers
                    (policy_name, model, cache_write_micros_per_1m, reasoning_micros_per_1m, provenance)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(policy_name, model) DO UPDATE SET
                    cache_write_micros_per_1m = excluded.cache_write_micros_per_1m,
                    reasoning_micros_per_1m  = excluded.reasoning_micros_per_1m,
                    provenance               = excluded.provenance",
                params![
                    policy_name,
                    model,
                    tiers.cache_write_micros_per_1m.map(|v| v.min(i64::MAX as u64) as i64),
                    tiers.reasoning_micros_per_1m.map(|v| v.min(i64::MAX as u64) as i64),
                    tiers.provenance.source_str(),
                ],
            )
            .map_err(backend)?;
        Ok(())
    }

    /// Delete stored rate tier metadata for `(policy_name, model)`.
    #[allow(dead_code)]
    pub(crate) fn delete_policy_rate_tier(
        &self,
        policy_name: &str,
        model: &str,
    ) -> Result<(), StoreError> {
        self.conn()
            .execute(
                "DELETE FROM policy_rate_tiers WHERE policy_name = ?1 AND model = ?2",
                params![policy_name, model],
            )
            .map_err(backend)?;
        Ok(())
    }

    /// Read all extended rate tiers stored for `policy_name`.
    pub(crate) fn get_policy_rate_tiers(
        &self,
        policy_name: &str,
        base_rates: &BTreeMap<String, Rate>,
    ) -> Result<BTreeMap<String, RateTiers>, StoreError> {
        let mut stmt = self
            .conn()
            .prepare_cached(
                "SELECT model, cache_write_micros_per_1m, reasoning_micros_per_1m, provenance
                 FROM policy_rate_tiers
                 WHERE policy_name = ?1",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map(params![policy_name], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(backend)?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (model, cw, reasoning, prov) = row.map_err(backend)?;
            let base = base_rates.get(&model).copied().unwrap_or_default();
            let mut tiers = RateTiers::from_rate(base)
                .with_provenance(PriceProvenance::from_wire(&prov).unwrap_or_default());
            if let Some(v) = cw.filter(|&x| x >= 0) {
                tiers = tiers.with_cache_write(v as u64);
            }
            if let Some(v) = reasoning.filter(|&x| x >= 0) {
                tiers = tiers.with_reasoning(v as u64);
            }
            out.insert(model, tiers);
        }
        Ok(out)
    }

    /// Check whether a window/binding breach latch key is already present for
    /// `(run_id, dimension, latch_scope_key, action)` in `run_latches`.
    pub(crate) fn has_window_latch(
        &self,
        run_id: &RunId,
        dimension: BreachDimension,
        latch_scope_key: &str,
        action: BreachAction,
    ) -> Result<bool, StoreError> {
        let found: Option<i64> = self
            .conn()
            .prepare_cached(
                "SELECT 1 FROM run_latches
                 WHERE run_id = ?1 AND dimension = ?2 AND scope = ?3 AND action = ?4",
            )
            .map_err(backend)?
            .query_row(
                params![
                    run_id.as_str(),
                    dimension.as_str(),
                    latch_scope_key,
                    action.as_str()
                ],
                |r| r.get(0),
            )
            .optional()
            .map_err(backend)?;
        Ok(found.is_some())
    }

    /// Persist a window/binding breach latch into `run_latches`.
    pub(crate) fn insert_window_latch(
        &self,
        run_id: &RunId,
        dimension: BreachDimension,
        latch_scope_key: &str,
        action: BreachAction,
        latched_at: &str,
    ) -> Result<(), StoreError> {
        self.conn()
            .prepare_cached(
                "INSERT OR REPLACE INTO run_latches (run_id, dimension, scope, action, latched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .map_err(backend)?
            .execute(params![
                run_id.as_str(),
                dimension.as_str(),
                latch_scope_key,
                action.as_str(),
                latched_at,
            ])
            .map_err(backend)?;
        Ok(())
    }

    /// Look up the bound `binding` label on `run_id` (if this Run belongs to a
    /// wire/proxy Binding) so usage folds into the Binding's window &
    /// cumulative rollups.
    pub(crate) fn run_binding_name(&self, run_id: &RunId) -> Result<Option<String>, StoreError> {
        let binding: Option<String> = self
            .conn()
            .prepare_cached(
                "SELECT value FROM run_labels
                 WHERE run_id = ?1 AND key = 'binding' AND origin = 'bound'
                 LIMIT 1",
            )
            .map_err(backend)?
            .query_row(params![run_id.as_str()], |r| r.get(0))
            .optional()
            .map_err(backend)?;
        Ok(binding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::SqliteStore;

    #[test]
    fn window_rollups_fold_across_buckets_and_reset_on_rollover() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open(&dir.path().join("state.db")).unwrap();
        let b1 = UtcBuckets::from_rfc3339("2026-12-24T10:05:00Z").unwrap();
        let b2 = UtcBuckets::from_rfc3339("2026-12-24T11:05:00Z").unwrap();

        let t1 = store
            .fold_window_usage(
                WindowScopeKind::Instance,
                "coder",
                &b1,
                100,
                50,
                10,
                Micros(500),
            )
            .unwrap();
        assert_eq!(t1.hourly_tokens, 150);
        assert_eq!(t1.daily_tokens, 150);
        assert_eq!(t1.monthly_tokens, 150);
        assert_eq!(t1.cumulative_tokens, 150);
        assert_eq!(t1.hourly_cost, Micros(500));

        // Next hour: hourly resets, daily/monthly/cumulative accumulate.
        let t2 = store
            .fold_window_usage(
                WindowScopeKind::Instance,
                "coder",
                &b2,
                200,
                100,
                0,
                Micros(1_000),
            )
            .unwrap();
        assert_eq!(t2.hourly_tokens, 300);
        assert_eq!(t2.daily_tokens, 450);
        assert_eq!(t2.monthly_tokens, 450);
        assert_eq!(t2.cumulative_tokens, 450);
        assert_eq!(t2.hourly_cost, Micros(1_000));
        assert_eq!(t2.daily_cost, Micros(1_500));

        // Read back matches folded totals.
        let read_back = store
            .read_window_totals(WindowScopeKind::Instance, "coder", &b2)
            .unwrap();
        assert_eq!(read_back, t2);
    }

    #[test]
    fn policy_window_limits_and_rate_tiers_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open(&dir.path().join("state.db")).unwrap();

        let mut wb = WindowBudget::none();
        wb.daily_tokens = Some(100_000);
        wb.monthly_dollars_micros = Some(Micros(50_000_000));
        wb.binding_cumulative_dollars_micros = Some(Micros(200_000_000));
        store.set_policy_window_limits("default", &wb).unwrap();
        assert_eq!(store.get_policy_window_limits("default").unwrap(), wb);
        assert_eq!(store.all_policy_window_limits().unwrap().len(), 1);

        let tiers = RateTiers::from_rate(Rate::new(3_000_000, 15_000_000).with_cached(300_000))
            .with_cache_write(3_750_000)
            .with_reasoning(15_000_000)
            .with_provenance(PriceProvenance::Catalog);
        store
            .set_policy_rate_tier("default", "claude-sonnet-4", &tiers)
            .unwrap();
        let mut bases = BTreeMap::new();
        bases.insert("claude-sonnet-4".to_string(), tiers.base);
        let loaded = store.get_policy_rate_tiers("default", &bases).unwrap();
        assert_eq!(loaded.get("claude-sonnet-4"), Some(&tiers));

        store
            .delete_policy_rate_tier("default", "claude-sonnet-4")
            .unwrap();
        assert!(store
            .get_policy_rate_tiers("default", &bases)
            .unwrap()
            .is_empty());

        // Clearing window limits deletes row.
        store
            .set_policy_window_limits("default", &WindowBudget::none())
            .unwrap();
        assert!(!store.get_policy_window_limits("default").unwrap().is_set());
    }
}
