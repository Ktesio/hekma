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
CREATE TABLE IF NOT EXISTS window_latches (
    run_id     TEXT NOT NULL REFERENCES runs(run_id) ON DELETE CASCADE,
    dimension  TEXT NOT NULL,
    scope      TEXT NOT NULL,
    action     TEXT NOT NULL,
    latched_at TEXT NOT NULL,
    PRIMARY KEY (run_id, dimension, scope, action)
);
CREATE TABLE IF NOT EXISTS instance_finops_config (
    instance_name             TEXT PRIMARY KEY,
    window_budget_json        TEXT,
    cache_write_micros_per_1m INTEGER,
    reasoning_micros_per_1m   INTEGER,
    strict_reservation        INTEGER NOT NULL DEFAULT 0
);
";

/// Apply schema v34 atomically (idempotent against re-runs on older user_version
/// fixtures that already contain the `extra_cost_micros` column).
pub(super) fn migrate_v34(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch("BEGIN IMMEDIATE").map_err(backend)?;
    let body = || -> Result<bool, StoreError> {
        let current: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(backend)?;
        if current >= 34 {
            return Ok(false);
        }
        conn.execute_batch(SCHEMA_V34).map_err(backend)?;
        let has_col: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM pragma_table_info('usage_events') WHERE name = 'extra_cost_micros'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(backend)?;
        if has_col.is_none() {
            conn.execute_batch(
                "ALTER TABLE usage_events ADD COLUMN extra_cost_micros INTEGER NOT NULL DEFAULT 0;",
            )
            .map_err(backend)?;
        }
        conn.execute_batch("PRAGMA user_version = 34")
            .map_err(backend)?;
        Ok(true)
    };
    match body() {
        Ok(true) => conn.execute_batch("COMMIT").map_err(|err| {
            let _ = conn.execute_batch("ROLLBACK");
            backend(err)
        }),
        Ok(false) => {
            let _ = conn.execute_batch("ROLLBACK");
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(err)
        }
    }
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
    // Read-modify-write with saturating Rust arithmetic so large sums never
    // silently promote SQLite INTEGER columns to IEEE-754 REAL (AI-55 M1).
    let existing: Option<(i64, i64, i64, i64)> = conn
        .prepare_cached(
            "SELECT input_tokens, output_tokens, cached_tokens, cost_micros
             FROM usage_window_rollups
             WHERE scope_kind = ?1 AND scope_key = ?2 AND window_kind = ?3 AND bucket_key = ?4",
        )
        .map_err(backend)?
        .query_row(
            params![scope_kind, scope_key, window_kind, bucket_key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(backend)?;
    let (cur_in, cur_out, cur_cached, cur_cost) = existing.unwrap_or((0, 0, 0, 0));
    let new_in = (cur_in.max(0) as u64)
        .saturating_add(input_tokens)
        .min(i64::MAX as u64) as i64;
    let new_out = (cur_out.max(0) as u64)
        .saturating_add(output_tokens)
        .min(i64::MAX as u64) as i64;
    let new_cached = (cur_cached.max(0) as u64)
        .saturating_add(cached_tokens)
        .min(i64::MAX as u64) as i64;
    let new_cost = cur_cost.max(0).saturating_add(cost_micros.max(0));
    conn.prepare_cached(
        "INSERT INTO usage_window_rollups
            (scope_kind, scope_key, window_kind, bucket_key, input_tokens, output_tokens, cached_tokens, cost_micros)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(scope_kind, scope_key, window_kind, bucket_key) DO UPDATE SET
            input_tokens  = excluded.input_tokens,
            output_tokens = excluded.output_tokens,
            cached_tokens = excluded.cached_tokens,
            cost_micros   = excluded.cost_micros",
    )
    .map_err(backend)?
    .execute(params![
        scope_kind,
        scope_key,
        window_kind,
        bucket_key,
        new_in,
        new_out,
        new_cached,
        new_cost,
    ])
    .map_err(backend)?;
    let total_tokens = (new_in.max(0) as u64).saturating_add(new_out.max(0) as u64);
    Ok((total_tokens, Micros(new_cost.max(0))))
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
    /// `(run_id, dimension, latch_scope_key, action)` in `window_latches`
    /// (isolated from `run_latches` so standard `per-run`/`cumulative` readers
    /// never encounter window scope strings — AI-55 C1).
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
                "SELECT 1 FROM window_latches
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

    /// Persist a window/binding breach latch into `window_latches`.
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
                "INSERT OR REPLACE INTO window_latches (run_id, dimension, scope, action, latched_at)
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

    /// Read active window/binding latches for `run_id` matching the current
    /// UTC buckets (or binding-cumulative) so `RunSnapshot` enforces active
    /// window `block` / `pause` / `stop` fences and automatically releases
    /// them once a UTC window rolls over.
    pub(crate) fn active_window_latches(
        &self,
        run_id: &RunId,
        buckets: &UtcBuckets,
    ) -> Result<Vec<(BreachDimension, BreachAction)>, StoreError> {
        let mut stmt = self
            .conn()
            .prepare_cached("SELECT dimension, scope, action FROM window_latches WHERE run_id = ?1")
            .map_err(backend)?;
        let rows = stmt
            .query_map(params![run_id.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(backend)?;
        let active_scopes = [
            format!("window:hourly:{}", buckets.hourly),
            format!("window:daily:{}", buckets.daily),
            format!("window:monthly:{}", buckets.monthly),
            format!("binding:hourly:{}", buckets.hourly),
            format!("binding:daily:{}", buckets.daily),
            format!("binding:monthly:{}", buckets.monthly),
            "binding:cumulative".to_string(),
            "instance:cumulative".to_string(),
        ];
        let mut out = Vec::new();
        for row in rows {
            let (dim_s, scope, act_s) = row.map_err(backend)?;
            if !active_scopes.iter().any(|s| s == &scope) {
                continue;
            }
            let dim = match dim_s.as_str() {
                "tokens" => BreachDimension::Tokens,
                "dollars" => BreachDimension::Dollars,
                _ => continue,
            };
            let Ok(act) = act_s.parse::<BreachAction>() else {
                continue;
            };
            out.push((dim, act));
        }
        Ok(out)
    }

    /// Persist instance-level FinOps configuration (rolling window ceilings,
    /// `cache_write`/`reasoning` rate tiers, and `budget.strict_reservation`)
    /// so proxied usage commits inside `StoreWriter` see instance config
    /// without touching the filesystem (AI-55 C3 & C4).
    pub(crate) fn set_instance_finops_config(
        &self,
        instance_name: &str,
        window_budget: &WindowBudget,
        cache_write_micros_per_1m: Option<u64>,
        reasoning_micros_per_1m: Option<u64>,
        strict_reservation: bool,
    ) -> Result<(), StoreError> {
        let wb_json = if window_budget.is_set() {
            Some(serde_json::to_string(window_budget).map_err(|e| {
                StoreError::Backend(format!("could not encode instance window budget: {e}"))
            })?)
        } else {
            None
        };
        if wb_json.is_none()
            && cache_write_micros_per_1m.is_none()
            && reasoning_micros_per_1m.is_none()
            && !strict_reservation
        {
            self.conn()
                .execute(
                    "DELETE FROM instance_finops_config WHERE instance_name = ?1",
                    params![instance_name],
                )
                .map_err(backend)?;
            return Ok(());
        }
        self.conn()
            .execute(
                "INSERT INTO instance_finops_config
                    (instance_name, window_budget_json, cache_write_micros_per_1m, reasoning_micros_per_1m, strict_reservation)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(instance_name) DO UPDATE SET
                    window_budget_json        = excluded.window_budget_json,
                    cache_write_micros_per_1m = excluded.cache_write_micros_per_1m,
                    reasoning_micros_per_1m   = excluded.reasoning_micros_per_1m,
                    strict_reservation        = excluded.strict_reservation",
                params![
                    instance_name,
                    wb_json,
                    cache_write_micros_per_1m.map(|v| v.min(i64::MAX as u64) as i64),
                    reasoning_micros_per_1m.map(|v| v.min(i64::MAX as u64) as i64),
                    i64::from(strict_reservation),
                ],
            )
            .map_err(backend)?;
        Ok(())
    }

    /// Read stored instance-level FinOps configuration for `instance_name`.
    pub(crate) fn get_instance_finops_config(
        &self,
        instance_name: &str,
    ) -> Result<(WindowBudget, Option<u64>, Option<u64>, bool), StoreError> {
        type FinopsConfigRow = (Option<String>, Option<i64>, Option<i64>, i64);
        let row: Option<FinopsConfigRow> = self
            .conn()
            .prepare_cached(
                "SELECT window_budget_json, cache_write_micros_per_1m, reasoning_micros_per_1m, strict_reservation
                 FROM instance_finops_config WHERE instance_name = ?1",
            )
            .map_err(backend)?
            .query_row(params![instance_name], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()
            .map_err(backend)?;
        let Some((wb_json, cw, reasoning, strict)) = row else {
            return Ok((WindowBudget::none(), None, None, false));
        };
        let wb = match wb_json {
            Some(json) => serde_json::from_str(&json).map_err(|e| {
                StoreError::Backend(format!(
                    "corrupt instance_finops_config for '{instance_name}': {e}"
                ))
            })?,
            None => WindowBudget::none(),
        };
        Ok((
            wb,
            cw.filter(|&v| v >= 0).map(|v| v as u64),
            reasoning.filter(|&v| v >= 0).map(|v| v as u64),
            strict != 0,
        ))
    }

    /// Return all open Run IDs belonging to `binding_name` (via `run_identities`
    /// where namespaces are stored as `binding:<name>`, or a bound `binding` label).
    pub(crate) fn open_runs_for_binding(
        &self,
        binding_name: &str,
    ) -> Result<Vec<RunId>, StoreError> {
        let namespaced = format!("binding:{binding_name}");
        let mut stmt = self
            .conn()
            .prepare_cached(
                "SELECT DISTINCT r.run_id
                 FROM runs r
                 LEFT JOIN run_identities ri ON ri.run_id = r.run_id
                 LEFT JOIN run_labels l ON l.run_id = r.run_id
                   AND l.key = 'binding' AND l.source != 'caller'
                 WHERE r.status != 'ended'
                   AND (ri.binding = ?1 OR ri.binding = ?2 OR l.value = ?1)",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map(params![binding_name, namespaced], |r| r.get::<_, String>(0))
            .map_err(backend)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(RunId::from_wire(row.map_err(backend)?));
        }
        Ok(out)
    }

    /// Look up the Binding name for `run_id` (from `run_identities.binding`
    /// stripping the `"binding:"` namespace prefix, falling back to a bound
    /// `binding` label in `run_labels`) so usage folds into the Binding's
    /// window & cumulative rollups.
    pub(crate) fn run_binding_name(&self, run_id: &RunId) -> Result<Option<String>, StoreError> {
        let from_identity: Option<String> = self
            .conn()
            .prepare_cached("SELECT binding FROM run_identities WHERE run_id = ?1 LIMIT 1")
            .map_err(backend)?
            .query_row(params![run_id.as_str()], |r| r.get(0))
            .optional()
            .map_err(backend)?;
        if let Some(ns) = from_identity {
            if let Some(name) = ns.strip_prefix("binding:") {
                return Ok(Some(name.to_string()));
            }
            return Ok(Some(ns));
        }
        let from_label: Option<String> = self
            .conn()
            .prepare_cached(
                "SELECT value FROM run_labels
                 WHERE run_id = ?1 AND key = 'binding' AND source != 'caller'
                 LIMIT 1",
            )
            .map_err(backend)?
            .query_row(params![run_id.as_str()], |r| r.get(0))
            .optional()
            .map_err(backend)?;
        Ok(from_label)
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

    #[test]
    fn instance_finops_config_binding_lookups_and_active_window_latches_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = SqliteStore::open(&dir.path().join("state.db")).unwrap();

        // Missing config returns empty defaults.
        assert_eq!(
            store.get_instance_finops_config("coder").unwrap(),
            (WindowBudget::none(), None, None, false)
        );

        let mut wb = WindowBudget::none();
        wb.hourly_tokens = Some(10_000);
        wb.daily_dollars_micros = Some(Micros(5_000_000));
        store
            .set_instance_finops_config("coder", &wb, Some(3_750_000), Some(15_000_000), true)
            .unwrap();
        assert_eq!(
            store.get_instance_finops_config("coder").unwrap(),
            (wb, Some(3_750_000), Some(15_000_000), true)
        );

        // Clearing every field deletes the row cleanly.
        store
            .set_instance_finops_config("coder", &WindowBudget::none(), None, None, false)
            .unwrap();
        assert_eq!(
            store.get_instance_finops_config("coder").unwrap(),
            (WindowBudget::none(), None, None, false)
        );

        // Seed two runs: one with run_identities binding:team-a, one via bound run_labels.
        store
            .conn()
            .execute_batch(
                "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, process_owner, created_at, updated_at)
                 VALUES ('run_BIND1', 'announced', 1, 'active', '', 0, '2026-12-24T10:00:00Z', '2026-12-24T10:00:00Z'),
                        ('run_BIND2', 'announced', 1, 'active', '', 0, '2026-12-24T10:00:00Z', '2026-12-24T10:00:00Z');
                 INSERT INTO run_identities (run_id, binding, external_id, created_at)
                 VALUES ('run_BIND1', 'binding:team-a', 'ext-1', '2026-12-24T10:00:00Z');
                 INSERT INTO run_labels (run_id, key, value, source)
                 VALUES ('run_BIND2', 'binding', 'team-a', 'binding');",
            )
            .unwrap();
        let r1 = RunId::from_wire("run_BIND1");
        let r2 = RunId::from_wire("run_BIND2");
        assert_eq!(
            store.run_binding_name(&r1).unwrap().as_deref(),
            Some("team-a")
        );
        assert_eq!(
            store.run_binding_name(&r2).unwrap().as_deref(),
            Some("team-a")
        );
        let open = store.open_runs_for_binding("team-a").unwrap();
        assert_eq!(open.len(), 2);

        // Active window latches filter to active UTC buckets & cumulative scopes.
        let buckets = UtcBuckets::from_rfc3339("2026-12-24T10:05:00Z").unwrap();
        store
            .insert_window_latch(
                &r1,
                BreachDimension::Tokens,
                &format!("window:hourly:{}", buckets.hourly),
                BreachAction::Block,
                "2026-12-24T10:05:00Z",
            )
            .unwrap();
        store
            .insert_window_latch(
                &r1,
                BreachDimension::Dollars,
                "window:hourly:2026-12-24T09",
                BreachAction::Pause,
                "2026-12-24T09:59:00Z",
            )
            .unwrap();
        let active = store.active_window_latches(&r1, &buckets).unwrap();
        assert_eq!(active, vec![(BreachDimension::Tokens, BreachAction::Block)]);
    }
}
