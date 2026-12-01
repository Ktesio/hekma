//! The retention pass and the task that runs it (story 24-4, spine AD-27).
//!
//! The pass belongs to the ENGINE, not to the metering proxy: any engine
//! that owns the writer runs it once at start and then daily, whether or
//! not a proxy is serving (the proxy can be off, or fail to bind), so the
//! windows `hekma run retention` sets are enforced wherever Hekma runs. A
//! window changed while the engine runs waits for the next pass.

use std::sync::Arc;
use std::time::Duration;

use crate::store::writer::WriterHandle;

/// Run a retention pass at start and then every
/// [`COMPACTION_INTERVAL_SECS`](crate::domain::runs::retention::COMPACTION_INTERVAL_SECS)
/// on `handle`; the task ends with the runtime (or when aborted).
pub(crate) fn spawn(
    handle: &tokio::runtime::Handle,
    writer: WriterHandle,
    calls_dir: Option<std::path::PathBuf>,
    diagnostics: Arc<dyn Fn(String) + Send + Sync>,
) -> tokio::task::AbortHandle {
    let task = handle.spawn(async move {
        let every = Duration::from_secs(crate::domain::runs::retention::COMPACTION_INTERVAL_SECS);
        loop {
            retention_pass(&writer, calls_dir.as_deref(), &diagnostics).await;
            tokio::time::sleep(every).await;
        }
    });
    task.abort_handle()
}

/// One retention pass: compact the ended Runs past the Run
/// window in bounded writer jobs, delete whole the calls files past the
/// calls window, record what was done, and say so in one line when
/// anything was. A store error stops the pass early; the next one resumes.
pub(crate) async fn retention_pass(
    writer: &WriterHandle,
    calls_dir: Option<&std::path::Path>,
    diagnostics: &Arc<dyn Fn(String) + Send + Sync>,
) {
    use crate::domain::runs::retention;
    use crate::store::retention_sqlite::CompactionKey;
    let Ok(settings) = writer
        .call_async(|ctx| ctx.store().retention_settings())
        .await
    else {
        return;
    };
    let now = crate::time::now_unix_secs();
    let at = crate::time::format_rfc3339(now);
    let cutoff = retention::cutoff_for(now, settings.run_retention_days);
    let mut key = CompactionKey::default();
    let mut runs = 0u64;
    let mut stopped: Option<crate::ports::StoreError> = None;
    let mut busy = 0;
    loop {
        let (cutoff, from, at) = (cutoff.clone(), key.clone(), at.clone());
        let step = writer
            .call_async(move |ctx| {
                ctx.store()
                    .compact_ended_runs(&cutoff, &from, retention::COMPACTION_BATCH, &at)
            })
            .await;
        match step {
            Ok(step) => {
                runs += step.compacted;
                match step.next {
                    Some(next) => key = next,
                    None => break,
                }
            }
            // A busy writer applied nothing: wait a moment and retry, a few
            // times at most.
            Err(crate::ports::StoreError::Busy { .. }) if busy < 5 => {
                busy += 1;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            Err(err) => {
                stopped = Some(err);
                break;
            }
        }
    }
    let mut files = 0;
    if let Some(dir) = calls_dir {
        let head = writer
            .call_async(|ctx| Ok(ctx.store().calls_head_path()))
            .await
            .ok()
            .flatten();
        let cutoff = retention::cutoff_for(now, settings.calls_retention_days);
        let cutoff_date = cutoff.get(..10).unwrap_or("").to_string();
        let dir = dir.to_path_buf();
        files = tokio::task::spawn_blocking(move || {
            crate::store::calls_sqlite::drop_expired_segments(&dir, head.as_deref(), &cutoff_date)
        })
        .await
        .unwrap_or(0);
    }
    let noted = at.clone();
    let _ = writer
        .call_async(move |ctx| ctx.store().note_compaction(runs, files, &noted))
        .await;
    if runs > 0 || files > 0 {
        diagnostics(format!(
            "retention: {runs} ended Run(s) past the {}-day window were compacted and {files} \
             per-call record file(s) past the {}-day window were deleted",
            settings.run_retention_days, settings.calls_retention_days
        ));
    }
    if let Some(err) = stopped {
        diagnostics(format!(
            "the retention pass stopped early ({err}); the next pass carries on"
        ));
    }
}

#[cfg(test)]
mod tests {
    /// Story 24-4: one retention pass over a real writer — what it compacts,
    /// which calls files it deletes, the one line it says, and that a store
    /// failure mid-pass stops it with a note instead of looping.
    use std::sync::{Arc, Mutex};

    use crate::store::{SqliteStore, StoreWriter};

    fn seeded(sql: &str) -> (tempfile::TempDir, StoreWriter) {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("state.db");
        drop(SqliteStore::open(&db).unwrap());
        rusqlite::Connection::open(&db)
            .unwrap()
            .execute_batch(
                "INSERT INTO runs (run_id, control_depth, wire_path, status, anomalies, \
                 process_owner, end_cause, created_at, updated_at, ended_at) VALUES \
                 ('run_OLD', 'announced', 0, 'ended', '', 0, 'closed', '2020-01-01T00:00:00Z', \
                 '2020-01-01T00:00:00Z', '2020-01-01T00:00:00Z');",
            )
            .unwrap();
        rusqlite::Connection::open(&db)
            .unwrap()
            .execute_batch(sql)
            .unwrap();
        let store = SqliteStore::open(&db).unwrap();
        store.attach_calls(None).unwrap();
        (dir, StoreWriter::spawn(store).unwrap())
    }

    fn pass(writer: &StoreWriter, calls: Option<&std::path::Path>) -> Vec<String> {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&lines);
        let diagnostics: Arc<dyn Fn(String) + Send + Sync> =
            Arc::new(move |line| sink.lock().unwrap().push(line));
        let handle = writer.handle().unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(super::retention_pass(&handle, calls, &diagnostics));
        let lines = lines.lock().unwrap().clone();
        lines
    }

    #[test]
    fn a_pass_compacts_deletes_old_calls_files_and_records_both() {
        let (dir, writer) = seeded("");
        let calls = dir.path().join("calls");
        std::fs::create_dir_all(&calls).unwrap();
        drop(rusqlite::Connection::open(calls.join("2020-01-01.db")).unwrap());
        let lines = pass(&writer, Some(&calls));
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("1 ended Run(s)") && lines[0].contains("1 per-call record file(s)"),
            "{lines:?}"
        );
        assert!(!calls.join("2020-01-01.db").exists());
        let (compacted, dropped) = writer
            .call(|ctx| {
                let state = ctx.store().compaction_state()?;
                Ok((state.runs_compacted, state.segments_dropped))
            })
            .unwrap();
        assert_eq!((compacted, dropped), (1, 1));
        // Nothing left: the next pass says nothing.
        assert!(pass(&writer, Some(&calls)).is_empty());
    }

    #[test]
    fn a_store_failure_stops_the_pass_with_a_note() {
        let (_dir, writer) = seeded("DROP TABLE compacted_runs;");
        let lines = pass(&writer, None);
        assert!(
            lines.iter().any(|line| line.contains("stopped early")),
            "{lines:?}"
        );
        // Without the retention table the pass cannot read its windows and
        // does nothing.
        let (_dir, writer) = seeded("DROP TABLE retention;");
        assert!(pass(&writer, None).is_empty());
    }
}
