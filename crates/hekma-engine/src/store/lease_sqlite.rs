//! Schema v30: the Operator's sweep settings (`hekma run sweep`) — one row
//! holding the idle-to-silent window, the silent-to-end window and the
//! sweep scope. Additive; no row means the engine's own windows and the
//! `wire` scope, so an upgrade changes nothing by itself.

use rusqlite::OptionalExtension;

use super::sqlite::backend;
use super::SqliteStore;
use crate::domain::runs::lease::{StoredLeaseSettings, SweepScope};
use crate::ports::StoreError;

/// The v30 step.
pub(super) const V30_DDL: &str = "CREATE TABLE lease_settings (\n\
     id INTEGER PRIMARY KEY CHECK (id = 1),\n\
     wire_inactivity_secs INTEGER NOT NULL CHECK (wire_inactivity_secs > 0),\n\
     silent_window_secs INTEGER NOT NULL CHECK (silent_window_secs > 0),\n\
     sweep_scope TEXT NOT NULL CHECK (sweep_scope IN ('wire', 'wire-and-children')),\n\
     updated_at TEXT NOT NULL\n\
     );";

/// Test-only: undo v30.
#[cfg(test)]
pub(crate) const UNDO_V30_FOR_TEST: &str = "DROP TABLE lease_settings;";

impl SqliteStore {
    /// The stored settings, when an Operator set any.
    pub(crate) fn stored_lease_settings(&self) -> Result<Option<StoredLeaseSettings>, StoreError> {
        let row = self
            .conn()
            .query_row(
                "SELECT wire_inactivity_secs, silent_window_secs, sweep_scope, updated_at \
                 FROM lease_settings WHERE id = 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(backend)?;
        row.map(|(inactivity, silent, scope, updated_at)| {
            let corrupt = |detail: String| StoreError::CorruptRow {
                name: "lease_settings".to_string(),
                detail,
            };
            Ok(StoredLeaseSettings {
                wire_inactivity_secs: u64::try_from(inactivity)
                    .map_err(|_| corrupt(format!("window {inactivity} is negative")))?,
                silent_window_secs: u64::try_from(silent)
                    .map_err(|_| corrupt(format!("window {silent} is negative")))?,
                sweep_scope: SweepScope::from_wire(&scope)
                    .ok_or_else(|| corrupt(format!("unknown sweep scope `{scope}`")))?,
                updated_at,
            })
        })
        .transpose()
    }

    /// Record the settings (a writer job), replacing the previous row.
    pub(crate) fn put_lease_settings(
        &self,
        settings: &StoredLeaseSettings,
    ) -> Result<(), StoreError> {
        self.conn()
            .execute(
                "INSERT INTO lease_settings (id, wire_inactivity_secs, silent_window_secs, \
                 sweep_scope, updated_at) VALUES (1, ?1, ?2, ?3, ?4) \
                 ON CONFLICT (id) DO UPDATE SET \
                 wire_inactivity_secs = excluded.wire_inactivity_secs, \
                 silent_window_secs = excluded.silent_window_secs, \
                 sweep_scope = excluded.sweep_scope, updated_at = excluded.updated_at",
                rusqlite::params![
                    settings.wire_inactivity_secs.min(i64::MAX as u64) as i64,
                    settings.silent_window_secs.min(i64::MAX as u64) as i64,
                    settings.sweep_scope.as_str(),
                    settings.updated_at,
                ],
            )
            .map_err(backend)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_row_round_trips_and_a_corrupt_one_is_refused_not_defaulted() {
        let store = SqliteStore::open_in_memory().unwrap();
        assert_eq!(store.stored_lease_settings().unwrap(), None);
        let row = StoredLeaseSettings {
            wire_inactivity_secs: 1_800,
            silent_window_secs: 7_200,
            sweep_scope: SweepScope::WireAndChildren,
            updated_at: "2026-12-01T00:00:00Z".to_string(),
        };
        store.put_lease_settings(&row).unwrap();
        assert_eq!(store.stored_lease_settings().unwrap(), Some(row.clone()));
        let next = StoredLeaseSettings {
            sweep_scope: SweepScope::Wire,
            ..row
        };
        store.put_lease_settings(&next).unwrap();
        assert_eq!(store.stored_lease_settings().unwrap(), Some(next));
        // The CHECKs keep a zero window and an unknown scope out.
        for bad in [
            "UPDATE lease_settings SET wire_inactivity_secs = 0",
            "UPDATE lease_settings SET sweep_scope = 'everything'",
        ] {
            assert!(store.conn().execute(bad, []).is_err(), "{bad}");
        }
    }
}
