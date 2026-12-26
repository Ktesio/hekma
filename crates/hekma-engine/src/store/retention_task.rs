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

/// The running retention task: its loop, and the pass the loop runs now.
#[derive(Clone)]
pub(crate) struct RetentionTask {
    /// The loop.
    outer: tokio::task::AbortHandle,
    /// The latest pass the loop started (stored before the loop awaits it).
    pass: Arc<std::sync::Mutex<Option<tokio::task::AbortHandle>>>,
}

impl RetentionTask {
    /// Stop the loop and the pass it is running (idempotent). The pass is
    /// its own task, and dropping its handle would only detach it: it would
    /// go on queueing writer jobs after a shutdown began. Cancelling the
    /// loop drops its guard, which cancels the pass at its next await; the
    /// pass is also cancelled here directly. A writer job the pass already
    /// queued still runs.
    pub(crate) fn abort(&self) {
        self.outer.abort();
        if let Some(pass) = self.current_pass() {
            pass.abort();
        }
    }

    fn current_pass(&self) -> Option<tokio::task::AbortHandle> {
        self.pass
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Whether neither the loop nor a pass is running.
    #[cfg(test)]
    pub(crate) fn is_finished(&self) -> bool {
        self.outer.is_finished() && self.current_pass().is_none_or(|pass| pass.is_finished())
    }

    /// Stop it and wait (bounded) until neither the loop nor its pass can
    /// queue another writer job: the loop first, since it stores each pass
    /// before awaiting it.
    #[cfg(test)]
    pub(crate) fn stop_and_wait(&self) {
        self.abort();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let wait = |done: &dyn Fn() -> bool| {
            while !done() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "the retention task did not stop"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait(&|| self.outer.is_finished());
        wait(&|| self.current_pass().is_none_or(|pass| pass.is_finished()));
    }
}

/// Cancels a pass when the loop awaiting it is cancelled.
struct AbortOnDrop(tokio::task::AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Run a retention pass at start and then every
/// [`COMPACTION_INTERVAL_SECS`](crate::domain::runs::retention::COMPACTION_INTERVAL_SECS)
/// on `handle`; the task ends with the runtime (or when aborted, which also
/// stops a pass in progress).
pub(crate) fn spawn(
    handle: &tokio::runtime::Handle,
    writer: WriterHandle,
    calls_dir: Option<std::path::PathBuf>,
    calls_cache: Option<Arc<crate::store::calls_read::CallsSegmentCache>>,
    diagnostics: Arc<dyn Fn(String) + Send + Sync>,
) -> RetentionTask {
    let current: Arc<std::sync::Mutex<Option<tokio::task::AbortHandle>>> = Arc::default();
    let slot = Arc::clone(&current);
    let task = handle.spawn(async move {
        let every = Duration::from_secs(crate::domain::runs::retention::COMPACTION_INTERVAL_SECS);
        loop {
            // The pass runs as its own task so a panic in it is caught,
            // reported and survived: the next pass still runs.
            let pass = {
                let (writer, calls_dir, calls_cache, diagnostics) = (
                    writer.clone(),
                    calls_dir.clone(),
                    calls_cache.clone(),
                    Arc::clone(&diagnostics),
                );
                tokio::spawn(async move {
                    retention_pass(
                        &writer,
                        calls_dir.as_deref(),
                        calls_cache.as_deref(),
                        &diagnostics,
                    )
                    .await
                })
            };
            *slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(pass.abort_handle());
            let _cancel_with_the_loop = AbortOnDrop(pass.abort_handle());
            if let Err(err) = pass.await {
                if err.is_panic() {
                    diagnostics(
                        "the retention pass panicked; nothing more was compacted or deleted \
                         this time. The next pass runs in a day, or at the next host start; \
                         report this if it repeats"
                            .to_string(),
                    );
                }
            }
            tokio::time::sleep(every).await;
        }
    });
    RetentionTask {
        outer: task.abort_handle(),
        pass: current,
    }
}

/// One retention pass: compact the ended Runs past the Run
/// window in bounded writer jobs, delete whole the calls files past the
/// calls window, record what was done, and say so in one line when
/// anything was. A store error stops the pass early; the next one resumes.
pub(crate) async fn retention_pass(
    writer: &WriterHandle,
    calls_dir: Option<&std::path::Path>,
    calls_cache: Option<&crate::store::calls_read::CallsSegmentCache>,
    diagnostics: &Arc<dyn Fn(String) + Send + Sync>,
) {
    use crate::domain::runs::retention;
    use crate::store::retention_sqlite::CompactionKey;
    let settings = match writer
        .call_async(|ctx| ctx.store().retention_settings())
        .await
    {
        Ok(settings) => settings,
        Err(err) => {
            diagnostics(format!(
                "the retention pass could not read its windows ({err}); nothing was compacted \
                 or deleted. The next pass tries again; check that the state directory is \
                 readable and not full"
            ));
            return;
        }
    };
    let now = crate::time::now_unix_secs();
    let at = crate::time::format_rfc3339(now);
    let cutoff = retention::cutoff_for(now, settings.run_retention_days);
    let mut key = CompactionKey::default();
    let mut runs = 0u64;
    let mut pricing_unknown: Vec<String> = Vec::new();
    let mut stopped: Option<crate::ports::StoreError> = None;
    let mut busy = 0;
    loop {
        let (cutoff, from, at) = (cutoff.clone(), key.clone(), at.clone());
        let step = writer
            .call_async(move |ctx| {
                // The batch's count joins the total in the same
                // transaction: a pass cut short still counts what it did.
                let step = ctx.store().compact_ended_runs(
                    &cutoff,
                    &from,
                    retention::COMPACTION_BATCH,
                    &at,
                )?;
                ctx.store().add_compacted_runs(step.compacted)?;
                Ok(step)
            })
            .await;
        match step {
            Ok(step) => {
                runs += step.compacted;
                pricing_unknown.extend(step.pricing_unknown);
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
            .await;
        match head {
            Err(err) => diagnostics(format!(
                "the retention pass could not find the current per-call record file ({err}); \
                 no old file was deleted. The next pass tries again"
            )),
            Ok(head) => {
                let cutoff = retention::cutoff_for(now, settings.calls_retention_days);
                let cutoff_date = cutoff.get(..10).unwrap_or("").to_string();
                let dir = dir.to_path_buf();
                let listed = dir.clone();
                if let Some(cache) = calls_cache {
                    cache.clear();
                }
                let dropped = tokio::task::spawn_blocking(move || {
                    crate::store::calls_sqlite::drop_expired_segments(
                        &dir,
                        head.as_deref(),
                        &cutoff_date,
                    )
                })
                .await;
                match dropped {
                    Ok(Ok(dropped)) => files = dropped,
                    Ok(Err(err)) => diagnostics(format!(
                        "the retention pass could not list the per-call record files in {} \
                         ({err}); no old file was deleted. Check the directory's permissions; \
                         the next pass tries again",
                        listed.display()
                    )),
                    Err(err) => diagnostics(format!(
                        "the deletion of old per-call record files did not finish ({err}); \
                         the next pass tries again"
                    )),
                }
            }
        }
    }
    let noted = at.clone();
    if let Err(err) = writer
        // The Runs were counted batch by batch; this notes the files, records
        // the pass's time, and runs a passive WAL checkpoint so `state.db-wal`
        // reclaims pages under the configured `journal_size_limit`.
        .call_async(move |ctx| {
            let out = ctx.store().note_compaction(0, files, &noted);
            ctx.store().checkpoint_wal_passive();
            out
        })
        .await
    {
        diagnostics(format!(
            "the retention pass could not record what it did ({err}); `hekma run retention` \
             may show stale totals until the next pass"
        ));
    }
    if runs > 0 || files > 0 {
        diagnostics(format!(
            "retention: {runs} ended Run(s) past the {}-day window were compacted and {files} \
             per-call record file(s) past the {}-day window were deleted",
            settings.run_retention_days, settings.calls_retention_days
        ));
    }
    if !pricing_unknown.is_empty() {
        diagnostics(format!(
            "retention: {} compacted Run(s) had an unreadable Policy resolution, so whether \
             they were priced is not known; `hekma run show` keeps their cost and says so: {}",
            pricing_unknown.len(),
            pricing_unknown.join(", ")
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
            .block_on(super::retention_pass(&handle, calls, None, &diagnostics));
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
    fn an_unreadable_policy_resolution_is_named_and_the_pass_carries_on() {
        let (_dir, writer) = seeded(
            "INSERT INTO run_policy (run_id, resolution, inputs, updated_at) \
             VALUES ('run_OLD', 'not json', 'not json', 't');",
        );
        let lines = pass(&writer, None);
        assert!(
            lines.iter().any(|line| line.contains("1 ended Run(s)")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.contains("unreadable Policy resolution")
                    && line.contains("run_OLD")),
            "{lines:?}"
        );
        assert!(
            !lines.iter().any(|line| line.contains("stopped early")),
            "{lines:?}"
        );
        let known = writer
            .call(|ctx| {
                Ok(ctx
                    .store()
                    .compacted_run("run_OLD")?
                    .map(|run| run.pricing_known))
            })
            .unwrap();
        assert_eq!(known, Some(false));
    }

    #[test]
    fn a_store_failure_stops_the_pass_with_a_note() {
        let (_dir, writer) = seeded("DROP TABLE compacted_runs;");
        let lines = pass(&writer, None);
        assert!(
            lines.iter().any(|line| line.contains("stopped early")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_pass_that_cannot_read_its_windows_says_so() {
        let (_dir, writer) = seeded("DROP TABLE retention;");
        let lines = pass(&writer, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("could not read its windows") && lines[0].contains("tries again"),
            "{lines:?}"
        );
    }

    #[test]
    fn a_pass_that_cannot_record_or_list_says_so() {
        // The compaction state table is gone: the totals cannot be recorded.
        let (dir, writer) = seeded("DROP TABLE compaction_state;");
        // A calls path that is a file, not a directory: it cannot be listed.
        let calls = dir.path().join("calls-is-a-file");
        std::fs::write(&calls, b"x").unwrap();
        let lines = pass(&writer, Some(&calls));
        assert!(
            lines
                .iter()
                .any(|l| l.contains("could not record what it did")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("could not list the per-call record files")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_changed_window_waits_for_the_next_pass() {
        let (_dir, writer) = seeded("");
        // Move the seeded Run's end to 30 days ago, and open the window to 90.
        let thirty = crate::time::format_rfc3339(crate::time::now_unix_secs() - 30 * 86_400);
        writer
            .call(move |ctx| {
                ctx.store()
                    .conn()
                    .execute("UPDATE runs SET ended_at = ?1", [&thirty])
                    .map_err(|e| crate::ports::StoreError::Backend(e.to_string()))?;
                ctx.store().set_retention(
                    &crate::domain::runs::retention::RetentionChange {
                        run_retention_days: Some(90),
                        calls_retention_days: None,
                    },
                    "t",
                )?;
                Ok(())
            })
            .unwrap();
        assert!(pass(&writer, None).is_empty(), "inside the 90-day window");
        // Narrow it: nothing happens until a pass runs.
        let state = |w: &StoreWriter| {
            w.call(|ctx| ctx.store().compacted_run("run_OLD").map(|r| r.is_some()))
                .unwrap()
        };
        writer
            .call(|ctx| {
                ctx.store()
                    .set_retention(
                        &crate::domain::runs::retention::RetentionChange {
                            run_retention_days: Some(7),
                            calls_retention_days: None,
                        },
                        "t",
                    )
                    .map(|_| ())
            })
            .unwrap();
        assert!(!state(&writer), "a changed window waits for the next pass");
        let lines = pass(&writer, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(state(&writer), "the next pass compacts it");
    }

    #[test]
    fn stopping_the_task_also_stops_a_pass_in_progress() {
        // Cites int-39yf3a#ac1 (and the CHANGELOG entry it backs, int-39yf3a#ac3).
        // A pass waiting on a busy writer: stopping the task must cancel it,
        // not leave it detached to queue more jobs after a shutdown began.
        let (_dir, writer) = seeded("");
        let handle = writer.handle().unwrap();
        let (busy_tx, busy_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        std::thread::scope(|scope| {
            let writer = &writer;
            let blocker = scope.spawn(move || {
                writer
                    .call(move |_| {
                        busy_tx.send(()).unwrap();
                        let _ = release_rx.recv_timeout(std::time::Duration::from_secs(30));
                        Ok(())
                    })
                    .unwrap();
            });
            busy_rx.recv().unwrap();
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap();
            let diagnostics: Arc<dyn Fn(String) + Send + Sync> = Arc::new(|_| {});
            let task = super::spawn(rt.handle(), handle, None, None, diagnostics);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while task.current_pass().is_none() {
                assert!(std::time::Instant::now() < deadline, "no pass started");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            // Let the pass reach the writer, where it waits (up to the
            // writer's one-second ack bound) behind the busy job.
            std::thread::sleep(std::time::Duration::from_millis(100));
            // Still waiting (a runner stalled past the writer's bound would
            // make this test pass without proving anything).
            assert!(
                task.current_pass().is_some_and(|pass| !pass.is_finished()),
                "the pass is still waiting on the writer"
            );
            let stopping = std::time::Instant::now();
            task.stop_and_wait();
            assert!(task.is_finished(), "the loop and its pass both stopped");
            // A detached pass would only end when its wait gives up (the
            // one-second bound); a cancelled one ends at once.
            assert!(
                stopping.elapsed() < std::time::Duration::from_millis(500),
                "the pass in progress was cancelled, not left to run: {:?}",
                stopping.elapsed()
            );
            release_tx.send(()).unwrap();
            blocker.join().unwrap();
        });
    }
}
