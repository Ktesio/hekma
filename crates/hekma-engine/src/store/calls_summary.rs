//! The calls summary's walk over the `calls/` segment files (since 0.13.0):
//! every record inside the query's window and filters, grouped by model,
//! Run, binding or day. The same read-only, lock-free discipline as
//! [`super::calls_read`]: one read-only connection per segment, closed on
//! return, nothing sent to the writer. A file that cannot be read is skipped
//! and named; a call id found in two segments counts once. The walk stops
//! at [`CALLS_SUMMARY_SCAN_BUDGET`] records and says so.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::domain::calls::{CallError, CallView, CallsQuery};
use crate::domain::insight::{CallsGroup, CallsSummaryQuery, CALLS_SUMMARY_SCAN_BUDGET};

use super::calls_read::{
    open_segment, residual_matches, resolve_calls_query, row_to_record, segments_newest_first,
    unreadable_segment, CALL_COLUMNS,
};

/// What the walk found: the groups by key, each counted call's group key
/// (for the cost pass over the ledger), and what it could not cover.
pub(crate) struct SummaryScan {
    pub(crate) groups: HashMap<Option<String>, CallsGroup>,
    pub(crate) keys: HashMap<String, Option<String>>,
    pub(crate) scan_limited: bool,
    pub(crate) skipped_files: Vec<String>,
}

/// Walk every segment under `dir` for `query`.
pub(crate) fn scan(dir: &Path, query: &CallsSummaryQuery) -> Result<SummaryScan, CallError> {
    scan_with_budget(dir, query, CALLS_SUMMARY_SCAN_BUDGET)
}

/// [`scan`] with the budget given (the tests lower it).
pub(crate) fn scan_with_budget(
    dir: &Path,
    query: &CallsSummaryQuery,
    budget: usize,
) -> Result<SummaryScan, CallError> {
    // One validation site: the listing's own resolver checks the window,
    // the Run id and the binding.
    let mut listing = CallsQuery::all();
    listing.run = query.run.clone();
    listing.binding = query.binding.clone();
    listing.from = query.from.clone();
    listing.to = query.to.clone();
    listing.view = CallView::All;
    let resolved = resolve_calls_query(&listing)?;
    let mut scan = SummaryScan {
        groups: HashMap::new(),
        keys: HashMap::new(),
        scan_limited: false,
        skipped_files: Vec::new(),
    };
    if let Err(err) = std::fs::read_dir(dir) {
        return match err.kind() {
            std::io::ErrorKind::NotFound => Ok(scan),
            _ => Err(CallError::Unavailable {
                detail: format!(
                    "the calls directory {} could not be read ({err})",
                    dir.display()
                ),
            }),
        };
    }
    let mut params: Vec<String> = Vec::new();
    let mut clauses: Vec<String> = Vec::new();
    if let Some(lower) = &resolved.id_lower {
        params.push(lower.clone());
        clauses.push(format!("call_id >= ?{}", params.len()));
    }
    if let Some(upper) = &resolved.id_upper {
        params.push(upper.clone());
        clauses.push(format!("call_id < ?{}", params.len()));
    }
    if let Some(run_id) = &resolved.run_id {
        params.push(run_id.clone());
        clauses.push(format!("run_id = ?{}", params.len()));
    }
    let sql = format!(
        "SELECT {CALL_COLUMNS} FROM calls{} ORDER BY call_id DESC",
        if clauses.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", clauses.join(" AND "))
        }
    );
    let mut seen: HashSet<String> = HashSet::new();
    let mut examined = 0usize;
    'segments: for segment in segments_newest_first(dir) {
        let conn = match open_segment(&segment) {
            Ok(conn) => conn,
            Err(reason) => {
                scan.skipped_files.push(reason);
                continue;
            }
        };
        let mut stmt = match conn.prepare(&sql) {
            Ok(stmt) => stmt,
            Err(err) => {
                scan.skipped_files.push(unreadable_segment(&segment, &err));
                continue;
            }
        };
        let mut rows = match stmt.query(rusqlite::params_from_iter(params.iter())) {
            Ok(rows) => rows,
            Err(err) => {
                scan.skipped_files.push(unreadable_segment(&segment, &err));
                continue;
            }
        };
        loop {
            let record = match rows.next() {
                Ok(Some(row)) => match row_to_record(row) {
                    Ok(record) => record,
                    Err(err) => {
                        scan.skipped_files.push(unreadable_segment(&segment, &err));
                        continue 'segments;
                    }
                },
                Ok(None) => break,
                Err(err) => {
                    scan.skipped_files.push(unreadable_segment(&segment, &err));
                    continue 'segments;
                }
            };
            if seen.contains(&record.call_id) {
                continue;
            }
            if examined >= budget {
                scan.scan_limited = true;
                break 'segments;
            }
            examined += 1;
            seen.insert(record.call_id.clone());
            if !residual_matches(&resolved, &record) {
                continue;
            }
            let key = query.by.key_of(&record);
            let group = scan
                .groups
                .entry(key.clone())
                .or_insert_with(|| CallsGroup {
                    key: key.clone(),
                    ..CallsGroup::default()
                });
            group.add_record(&record);
            scan.keys.insert(record.call_id, key);
        }
    }
    Ok(scan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::insight::CallsSummaryBy;

    /// One test row: call id tail, run id, model, binding, outcome, input
    /// tokens, output tokens, start time.
    type Row<'a> = (
        u8,
        &'a str,
        Option<&'a str>,
        Option<&'a str>,
        &'a str,
        Option<i64>,
        i64,
        &'a str,
    );

    /// The call id for a row: the ULID floor of its start time, so the
    /// window's id bounds and its start agree (as the proxy mints them).
    fn call_id(tail: u8, started: &str) -> String {
        let (secs, _) = crate::time::parse_rfc3339(started).unwrap();
        let floor = crate::domain::ulid_floor(secs * 1000);
        let mut chars: Vec<char> = floor.chars().collect();
        let last = chars.len() - 1;
        chars[last] = crate::domain::CROCKFORD[(tail as usize) % 32] as char;
        format!("call_{}", chars.into_iter().collect::<String>())
    }

    /// Write one schema-1 segment holding `rows`.
    fn segment(dir: &Path, name: &str, rows: &[Row<'_>]) {
        let path = dir.join(name);
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(&format!(
            "ATTACH DATABASE '{}' AS calls;\nBEGIN IMMEDIATE;\n{}\nPRAGMA calls.user_version = 1;\nCOMMIT;",
            path.to_string_lossy(),
            super::super::calls_sqlite::CALLS_V1
        ))
        .unwrap();
        for (tail, run_id, model, binding, outcome, input, output, started) in rows {
            conn.execute(
                "INSERT INTO calls (call_id, run_id, token_id, control_depth, binding, \
                 disposition, hold_end, outcome, status, status_class, model, input_tokens, \
                 output_tokens, cached_tokens, started_at, ended_at, latency_us, upstream_us) \
                 VALUES (?1, ?2, NULL, 'wire', ?3, 'pass', NULL, ?4, 200, '2xx', ?5, ?6, ?7, 0, \
                 ?8, ?8, 10, NULL)",
                rusqlite::params![
                    call_id(*tail, started),
                    run_id,
                    binding,
                    outcome,
                    model,
                    input,
                    output,
                    started
                ],
            )
            .unwrap();
        }
    }

    const RUN_A: &str = "run_01KC0000000000000000000001";
    const RUN_B: &str = "run_01KC0000000000000000000002";

    #[test]
    fn a_summary_groups_dedups_and_names_unreadable_files() {
        let dir = tempfile::TempDir::new().unwrap();
        segment(
            dir.path(),
            "2026-12-11.db",
            &[
                (
                    1,
                    RUN_A,
                    Some("gpt-a"),
                    None,
                    "completed",
                    Some(10),
                    5,
                    "2026-12-11T10:00:00.000000Z",
                ),
                (
                    2,
                    RUN_A,
                    Some("gpt-a"),
                    Some("edge"),
                    "refused",
                    None,
                    0,
                    "2026-12-11T11:00:00.000000Z",
                ),
            ],
        );
        // The same call again in a later file counts once.
        segment(
            dir.path(),
            "2026-12-12.db",
            &[
                (
                    2,
                    RUN_A,
                    Some("gpt-a"),
                    Some("edge"),
                    "refused",
                    None,
                    0,
                    "2026-12-11T11:00:00.000000Z",
                ),
                (
                    3,
                    RUN_B,
                    None,
                    Some("edge"),
                    "completed",
                    Some(1),
                    1,
                    "2026-12-12T09:00:00.000000Z",
                ),
            ],
        );
        std::fs::write(dir.path().join("broken.db"), b"not sqlite").unwrap();
        let by_model = scan(dir.path(), &CallsSummaryQuery::new(CallsSummaryBy::Model)).unwrap();
        assert_eq!(by_model.groups.len(), 2);
        let gpt = &by_model.groups[&Some("gpt-a".to_string())];
        assert_eq!(
            (gpt.calls, gpt.problems, gpt.unknown_token_calls),
            (2, 1, 1)
        );
        assert_eq!((gpt.tokens.input, gpt.tokens.output), (10, 5));
        assert_eq!(by_model.groups[&None].calls, 1);
        assert_eq!(by_model.keys.len(), 3);
        assert_eq!(
            by_model.skipped_files.len(),
            1,
            "{:?}",
            by_model.skipped_files
        );
        let by_day = scan(dir.path(), &CallsSummaryQuery::new(CallsSummaryBy::Day)).unwrap();
        assert_eq!(by_day.groups[&Some("2026-12-11".to_string())].calls, 2);
        let by_binding =
            scan(dir.path(), &CallsSummaryQuery::new(CallsSummaryBy::Binding)).unwrap();
        assert_eq!(by_binding.groups[&Some("edge".to_string())].calls, 2);
        // Filters: one Run, one binding, a window.
        let run_b =
            CallsSummaryQuery::new(CallsSummaryBy::Run).filtered(Some(RUN_B.to_string()), None);
        assert_eq!(scan(dir.path(), &run_b).unwrap().groups.len(), 1);
        let edge =
            CallsSummaryQuery::new(CallsSummaryBy::Run).filtered(None, Some("edge".to_string()));
        assert_eq!(scan(dir.path(), &edge).unwrap().keys.len(), 2);
        let window = CallsSummaryQuery::new(CallsSummaryBy::Run).window(
            Some("2026-12-12T00:00:00Z".to_string()),
            Some("2026-12-13T00:00:00Z".to_string()),
        );
        assert_eq!(scan(dir.path(), &window).unwrap().keys.len(), 1);
        // The budget stops the walk and says so.
        let limited =
            scan_with_budget(dir.path(), &CallsSummaryQuery::new(CallsSummaryBy::Run), 1).unwrap();
        assert!(limited.scan_limited);
        assert_eq!(limited.keys.len(), 1);
    }

    #[test]
    fn a_missing_directory_is_an_empty_summary_and_a_bad_query_is_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let missing = dir.path().join("calls");
        let empty = scan(&missing, &CallsSummaryQuery::new(CallsSummaryBy::Model)).unwrap();
        assert!(empty.groups.is_empty() && !empty.scan_limited);
        let bad = CallsSummaryQuery::new(CallsSummaryBy::Model).filtered(Some("nope".into()), None);
        assert!(matches!(
            scan(&missing, &bad),
            Err(CallError::InvalidRun { .. })
        ));
        // A path that is a file, not a directory, is a surfaced failure.
        let file = dir.path().join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(matches!(
            scan(&file, &CallsSummaryQuery::new(CallsSummaryBy::Model)),
            Err(CallError::Unavailable { .. })
        ));
    }
}
