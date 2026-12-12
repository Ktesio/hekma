//! The insight reads over state.db (since 0.13.0): the Usage Ledger rows
//! committed in a recent window, the times breaches latched, Run ids by
//! suffix, an agent's ledger rows over a period, and the priced cost of the
//! proxied calls. Read-only: every query runs on the registry's read-only
//! connection.

use std::collections::HashMap;

use super::sqlite::backend;
use super::SqliteStore;
use crate::domain::{InstanceName, Micros, Rate, RunId};
use crate::ports::StoreError;

/// How far behind the window a ledger walk keeps reading before it stops:
/// commit times are second-grained and rows commit in near order, so a row
/// a few seconds out of order is still counted.
const WALK_SLACK_SECS: u64 = 5;

/// The most ledger rows one recent-window walk reads (a flood past it is
/// cut, and the rate then covers the newest rows only).
pub(crate) const RECENT_WALK_CAP: usize = 200_000;

/// One ledger row's pricing columns, as stored.
pub(crate) struct PricedRow {
    pub(crate) input: u64,
    pub(crate) output: u64,
    pub(crate) cached: Option<u64>,
    pub(crate) rate_input: Option<i64>,
    pub(crate) rate_output: Option<i64>,
    pub(crate) rate_cached: Option<i64>,
}

impl PricedRow {
    /// The row's cost at its stored Rate: `None` when it was committed with
    /// no Rate (both directions must be priced, as every ledger sum reads it).
    pub(crate) fn cost(&self) -> Option<Micros> {
        let (Some(ri), Some(ro)) = (self.rate_input, self.rate_output) else {
            return None;
        };
        let mut rate = Rate::new(ri.max(0) as u64, ro.max(0) as u64);
        if let Some(rc) = self.rate_cached {
            rate = rate.with_cached(rc.max(0) as u64);
        }
        Some(crate::domain::cost_micros_with_cached(
            self.input,
            self.output,
            self.cached,
            &rate,
        ))
    }
}

fn priced(row: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<PricedRow> {
    let count = |value: i64| value.max(0) as u64;
    Ok(PricedRow {
        input: count(row.get(at)?),
        output: count(row.get(at + 1)?),
        cached: row.get::<_, Option<i64>>(at + 2)?.map(count),
        rate_input: row.get(at + 3)?,
        rate_output: row.get(at + 4)?,
        rate_cached: row.get(at + 5)?,
    })
}

const PRICED_COLUMNS: &str = "input_tokens, output_tokens, cached_tokens, input_micros_per_1m, \
     output_micros_per_1m, cached_micros_per_1m";

impl SqliteStore {
    /// The ledger rows committed at or after `cutoff_secs`, as `(run id,
    /// tokens)`: a walk from the newest row back, stopping once rows are
    /// [`WALK_SLACK_SECS`] older than the cutoff (or at
    /// [`RECENT_WALK_CAP`] rows). The second value says whether the cap cut
    /// the walk.
    pub(crate) fn recent_usage(
        &self,
        cutoff_secs: u64,
    ) -> Result<(Vec<(String, u64)>, bool), StoreError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT run_id, input_tokens, output_tokens, occurred_at FROM usage_events \
                 ORDER BY id DESC",
            )
            .map_err(backend)?;
        let mut rows = stmt.query([]).map_err(backend)?;
        let mut found = Vec::new();
        let mut read = 0usize;
        while let Some(row) = rows.next().map_err(backend)? {
            if read >= RECENT_WALK_CAP {
                return Ok((found, true));
            }
            read += 1;
            let at: String = row.get(3).map_err(backend)?;
            let Some((secs, _)) = crate::time::parse_rfc3339(&at) else {
                continue;
            };
            if secs.saturating_add(WALK_SLACK_SECS) < cutoff_secs {
                break;
            }
            if secs < cutoff_secs {
                continue;
            }
            let input = row.get::<_, i64>(1).map_err(backend)?.max(0) as u64;
            let output = row.get::<_, i64>(2).map_err(backend)?.max(0) as u64;
            found.push((
                row.get::<_, String>(0).map_err(backend)?,
                input.saturating_add(output),
            ));
        }
        Ok((found, false))
    }

    /// When each of a Run's breaches latched, keyed by the stored
    /// `(dimension, scope, action)` words.
    pub(crate) fn latch_times(
        &self,
        run_id: &RunId,
    ) -> Result<HashMap<(String, String, String), String>, StoreError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT dimension, scope, action, latched_at FROM run_latches WHERE run_id = ?1",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map([run_id.as_str()], |row| {
                Ok((
                    (
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ),
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(backend)?;
        rows.collect::<Result<HashMap<_, _>, _>>().map_err(backend)
    }

    /// The ULID Run ids ending in `suffix` (upper-case Crockford, already
    /// validated), newest first, at most `limit + 1` (one more than asked
    /// tells a cut list from a full one). Legacy ids never match.
    pub(crate) fn runs_with_suffix(
        &self,
        suffix: &str,
        limit: usize,
    ) -> Result<Vec<String>, StoreError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT run_id FROM runs WHERE length(run_id) = 30 AND substr(run_id, 1, 4) = \
                 'run_' AND substr(run_id, -?2) = ?1 ORDER BY run_id DESC LIMIT ?3",
            )
            .map_err(backend)?;
        let rows = stmt
            .query_map(
                rusqlite::params![suffix, suffix.len() as i64, (limit + 1) as i64],
                |row| row.get::<_, String>(0),
            )
            .map_err(backend)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(backend)
    }

    /// An agent's ledger rows committed in `[from_secs, to_secs)`, priced as
    /// stored. `None` when no agent has the name.
    pub(crate) fn instance_usage_between(
        &self,
        name: &InstanceName,
        from_secs: u64,
        to_secs: Option<u64>,
    ) -> Result<Option<Vec<PricedRow>>, StoreError> {
        let Some(id) = self.instance_id(name)? else {
            return Ok(None);
        };
        // The SQL bound has a second of slack below (a fractional time sorts
        // before the whole second); the exact bound is checked per row.
        let lower = crate::time::format_rfc3339(from_secs.saturating_sub(1));
        let mut stmt = self
            .conn()
            .prepare(&format!(
                "SELECT occurred_at, {PRICED_COLUMNS} FROM usage_events \
                 WHERE instance_id = ?1 AND occurred_at >= ?2"
            ))
            .map_err(backend)?;
        let mut rows = stmt.query(rusqlite::params![id, lower]).map_err(backend)?;
        let mut found = Vec::new();
        while let Some(row) = rows.next().map_err(backend)? {
            let at: String = row.get(0).map_err(backend)?;
            let Some((secs, _)) = crate::time::parse_rfc3339(&at) else {
                continue;
            };
            if secs < from_secs || to_secs.is_some_and(|to| secs >= to) {
                continue;
            }
            found.push(priced(row, 1).map_err(backend)?);
        }
        Ok(Some(found))
    }

    /// The proxied calls' ledger cost, by call id: `Some(micros)` for a row
    /// priced when it was metered, `None` for one with no Rate. Only rows
    /// committed at or after `from_secs` (when given) are read.
    pub(crate) fn call_costs(
        &self,
        from_secs: Option<u64>,
    ) -> Result<HashMap<String, Option<Micros>>, StoreError> {
        let lower = from_secs
            .map(|secs| crate::time::format_rfc3339(secs.saturating_sub(1)))
            .unwrap_or_default();
        let mut stmt = self
            .conn()
            .prepare(&format!(
                "SELECT call_id, {PRICED_COLUMNS} FROM usage_events \
                 WHERE call_id IS NOT NULL AND occurred_at >= ?1"
            ))
            .map_err(backend)?;
        let mut rows = stmt.query([lower]).map_err(backend)?;
        let mut costs: HashMap<String, Option<Micros>> = HashMap::new();
        while let Some(row) = rows.next().map_err(backend)? {
            let call_id: String = row.get(0).map_err(backend)?;
            let cost = priced(row, 1).map_err(backend)?.cost();
            // A call meters once; should it carry two rows, the priced sum
            // stands (an unpriced row adds nothing).
            let entry = costs.entry(call_id).or_insert(None);
            *entry = match (*entry, cost) {
                (Some(a), Some(b)) => Some(a.saturating_add(b)),
                (a, b) => a.or(b),
            };
        }
        Ok(costs)
    }
}
