//! The store writer (story 21-1, spine AD-27): the ONE thread in an engine
//! process that writes state.db.
//!
//! ## Shape
//!
//! The writer owns its own read-write [`SqliteStore`]; the Registry keeps a
//! read-only connection. Every write is a job — a closure run on the
//! writer's connection — sent over a channel:
//!
//! * [`StoreWriter::call`] is the **acked** write: the caller waits for the
//!   job's commit, at most [`ACK_BOUND`] while the job is still queued, then
//!   gets the typed retryable [`StoreError::Busy`] and the job is abandoned
//!   (the writer skips it). Once the writer has taken a job the caller keeps
//!   waiting: from there the work is bounded local SQLite work under a write
//!   lock the batch already holds. So `Busy` always means "not applied".
//! * [`StoreWriter::submit`] is the **unacked** write (no reply): the seam
//!   the shared proxy's per-call records use (story 23.1).
//!
//! ## Batches
//!
//! The writer blocks for one job, then takes whatever is already queued, up
//! to [`BATCH_MAX_EVENTS`]. An acked job never waits for company (it flushes
//! at once, D2); a batch of only unacked jobs waits for more up to
//! [`BATCH_WINDOW`] from its first job. A batch is ONE `BEGIN IMMEDIATE`
//! transaction with a SAVEPOINT per job: a failed job rolls back only its own
//! statements and answers only its own caller. Post-commit hooks registered by
//! a job (the `block` fence raise) run after COMMIT, before the ack. A failed
//! COMMIT rolls the batch back and every taken job gets a typed error.
//!
//! ## Locks
//!
//! The writer takes no engine mutex and sits outside the `Registry →
//! Supervisor` lock order (D2): a caller may wait for an ack while holding
//! both, and the writer never needs either. Until story 21.4 routes every CLI
//! write through one Service Host, each engine process runs its own writer;
//! two processes serialize through SQLite (`BEGIN IMMEDIATE` plus the busy
//! timeout), and guarded writes keep their guards inside the batch.

use std::collections::HashSet;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::sqlite::in_savepoint;
use super::SqliteStore;
use crate::ports::StoreError;

/// Bounded queue capacity for the store writer (Phase 3B / PR 3.4): prevents
/// unbounded memory growth under sustained overload while leaving headroom
/// above the 4096-call proxy permit pool.
pub(crate) const WRITER_QUEUE_CAP: usize = 8192;

/// How long a caller waits for its job to be taken before the typed
/// retryable [`StoreError::Busy`] (D2: "at most 1 s").
pub(crate) const ACK_BOUND: Duration = Duration::from_secs(1);

/// The most events one batch carries (AD-27's "512 events").
pub(crate) const BATCH_MAX_EVENTS: usize = 512;

/// How long a batch of unacked jobs waits for company (AD-27's "250 ms").
pub(crate) const BATCH_WINDOW: Duration = Duration::from_millis(250);

const PENDING: u8 = 0;
const TAKEN: u8 = 1;
const ABANDONED: u8 = 2;

/// What a job sees while it runs: the writer's store, inside the batch
/// transaction, and a place to register post-commit work.
pub(crate) struct WriterCtx<'a> {
    store: &'a SqliteStore,
    hooks: Vec<Hook>,
}

impl<'a> WriterCtx<'a> {
    /// The writer's store (read-write), inside the open batch transaction.
    pub(crate) fn store(&self) -> &'a SqliteStore {
        self.store
    }

    /// Run `hook` after the batch commits (never if this job or the batch
    /// rolls back), before the job's caller is acked.
    pub(crate) fn after_commit(&mut self, hook: impl FnOnce() + Send + 'static) {
        self.hooks.push(Box::new(hook));
    }
}

type Work = Box<dyn FnOnce(&mut WriterCtx<'_>) -> Result<(), StoreError> + Send>;
type Finish = Box<dyn FnOnce(Result<(), StoreError>) + Send>;
type Hook = Box<dyn FnOnce() + Send>;

/// Coalescing tag for per-call `open_calls` jobs (Phase 3B / PR 3.3): when a
/// fast (<250 ms) proxied call's `Start` and `Close` arrive in the same writer
/// batch (and no `MarkHeld` arrived for it), `commit_batch` skips the `Start`
/// write to eliminate 50% of `open_calls` disk I/O while preserving full crash
/// recovery for in-flight calls that span batches.
#[derive(Clone, Debug)]
pub(crate) enum CallCoalesce {
    Start(String),
    MarkHeld(String),
    Close(String),
}

struct Job {
    acked: bool,
    weight: usize,
    coalesce: Option<CallCoalesce>,
    state: Arc<AtomicU8>,
    work: Work,
    finish: Finish,
}

/// Counters the bench and tests read: batches committed, jobs run, unacked
/// jobs that failed (they have no caller to tell), and the longest time an
/// unacked job waited from submit to commit.
#[derive(Debug, Default)]
#[allow(dead_code)]
pub(crate) struct WriterStats {
    pub batches: AtomicU64,
    pub jobs: AtomicU64,
    pub unacked_failures: AtomicU64,
    pub max_unacked_flush_micros: AtomicU64,
    pub coalesced_open_calls: AtomicU64,
}

/// The handle the Registry holds. Dropping it closes the channel; the writer
/// finishes what is queued and exits, and the drop joins it.
pub(crate) struct StoreWriter {
    tx: Option<SyncSender<Job>>,
    thread: Option<JoinHandle<()>>,
    stats: Arc<WriterStats>,
    /// Where the calls store's notices go (see `set_diagnostics`).
    diagnostics: super::calls_sqlite::DiagnosticSlot,
    /// Story 21-4: a CLOSED writer (the read-only engine's) — no thread, and
    /// every write answers the typed read-only refusal, never a panic.
    read_only: bool,
}

impl StoreWriter {
    /// Start the writer thread over an already-opened, migrated store.
    pub(crate) fn spawn(store: SqliteStore) -> Result<Self, StoreError> {
        let diagnostics = store.calls_diagnostics_slot();
        let (tx, rx) = mpsc::sync_channel::<Job>(WRITER_QUEUE_CAP);
        let stats = Arc::new(WriterStats::default());
        let thread_stats = Arc::clone(&stats);
        let thread = std::thread::Builder::new()
            .name("hekma-store-writer".to_string())
            .spawn(move || run(&store, &rx, &thread_stats))
            .map_err(|e| StoreError::Backend(format!("could not start the store writer: {e}")))?;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
            stats,
            diagnostics,
            read_only: false,
        })
    }

    /// Route the calls store's own notices (a roll that could not remove a
    /// moved row) to the engine's diagnostic sink.
    pub(crate) fn set_diagnostics(&self, sink: Arc<dyn Fn(String) + Send + Sync>) {
        *self.diagnostics.lock().unwrap_or_else(|p| p.into_inner()) = Some(sink);
    }

    /// A closed writer for a read-only engine (story 21-4): no thread, no
    /// connection; every write answers [`read_only_refusal`].
    pub(crate) fn closed() -> Self {
        Self {
            tx: None,
            thread: None,
            stats: Arc::new(WriterStats::default()),
            diagnostics: Default::default(),
            read_only: true,
        }
    }

    /// Run `work` on the writer and wait for its commit (the acked write).
    pub(crate) fn call<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<R, StoreError> + Send + 'static,
    ) -> Result<R, StoreError> {
        self.call_weighted(1, work)
    }

    /// [`Self::call`] for a job that counts `weight` events against the
    /// batch bound.
    pub(crate) fn call_weighted<R: Send + 'static>(
        &self,
        weight: usize,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<R, StoreError> + Send + 'static,
    ) -> Result<R, StoreError> {
        let slot: Arc<Mutex<Option<R>>> = Arc::new(Mutex::new(None));
        let work_slot = Arc::clone(&slot);
        let (reply_tx, reply_rx) = mpsc::sync_channel::<Result<R, StoreError>>(1);
        let state = Arc::new(AtomicU8::new(PENDING));
        let job = Job {
            acked: true,
            weight: weight.max(1),
            coalesce: None,
            state: Arc::clone(&state),
            work: Box::new(move |ctx| {
                let value = work(ctx)?;
                *work_slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(value);
                Ok(())
            }),
            finish: Box::new(move |outcome| {
                let result = outcome.and_then(|()| {
                    slot.lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .take()
                        .ok_or_else(|| {
                            StoreError::Backend("the store writer lost a job's result".to_string())
                        })
                });
                let _ = reply_tx.send(result);
            }),
        };
        self.try_send_acked(job)?;
        match reply_rx.recv_timeout(ACK_BOUND) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                if state
                    .compare_exchange(PENDING, ABANDONED, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    Err(StoreError::Busy {
                        waited_ms: ACK_BOUND.as_millis() as u64,
                    })
                } else {
                    reply_rx.recv().unwrap_or_else(|_| Err(writer_gone()))
                }
            }
            Err(RecvTimeoutError::Disconnected) => Err(writer_gone()),
        }
    }

    /// Queue `work` with no reply (the unacked write). A failure is counted
    /// in [`WriterStats::unacked_failures`]; it has no caller to tell. No
    /// engine path submits unacked yet: the shared proxy's per-call records
    /// (story 23.1) are its first producer; the bench drives it today.
    #[allow(dead_code)]
    pub(crate) fn submit(
        &self,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<(), StoreError> + Send + 'static,
    ) -> Result<(), StoreError> {
        let stats = Arc::clone(&self.stats);
        let submitted = Instant::now();
        self.send(Job {
            acked: false,
            weight: 1,
            coalesce: None,
            state: Arc::new(AtomicU8::new(PENDING)),
            work: Box::new(work),
            finish: Box::new(move |outcome| {
                if outcome.is_err() {
                    stats.unacked_failures.fetch_add(1, Ordering::Relaxed);
                }
                let waited = submitted.elapsed().as_micros() as u64;
                stats
                    .max_unacked_flush_micros
                    .fetch_max(waited, Ordering::Relaxed);
            }),
        })
    }

    /// The writer's counters (the bench reads them).
    #[allow(dead_code)]
    pub(crate) fn stats(&self) -> &WriterStats {
        &self.stats
    }

    /// Non-blocking bounded enqueue for acked writes (`call`/`call_weighted`)
    /// so callers holding engine mutexes never block indefinitely behind a
    /// saturated channel and always honor [`ACK_BOUND`] → [`StoreError::Busy`]
    /// (Phase 3B AI-55 fix M2).
    fn try_send_acked(&self, job: Job) -> Result<(), StoreError> {
        if self.read_only {
            return Err(read_only_refusal());
        }
        match self.tx.as_ref().ok_or_else(writer_gone)?.try_send(job) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(StoreError::Busy {
                waited_ms: ACK_BOUND.as_millis() as u64,
            }),
            Err(TrySendError::Disconnected(_)) => Err(writer_gone()),
        }
    }

    fn send(&self, job: Job) -> Result<(), StoreError> {
        if self.read_only {
            return Err(read_only_refusal());
        }
        // External callers on `StoreWriter` block for backpressure when the
        // bounded channel (`WRITER_QUEUE_CAP = 8192`) is full, whereas
        // `WriterHandle::submit_coalesced` uses `try_send` so async proxy
        // tasks and writer-thread callbacks never stall or deadlock.
        self.tx
            .as_ref()
            .ok_or_else(writer_gone)?
            .send(job)
            .map_err(|_| writer_gone())
    }
}

impl StoreWriter {
    /// A cloneable send handle for an async producer outside the Registry
    /// mutex (story 23-1: the shared Metering Proxy). `None` on a closed
    /// (read-only) writer. The writer thread exits only once every handle
    /// is dropped, so the holder drops it before the Registry closes.
    pub(crate) fn handle(&self) -> Option<WriterHandle> {
        self.tx.as_ref().map(|tx| WriterHandle {
            tx: tx.clone(),
            stats: Arc::clone(&self.stats),
        })
    }
}

/// A cloneable send handle on the store writer (story 23-1).
#[derive(Clone)]
pub(crate) struct WriterHandle {
    tx: SyncSender<Job>,
    stats: Arc<WriterStats>,
}

impl std::fmt::Debug for WriterHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WriterHandle").finish_non_exhaustive()
    }
}

impl WriterHandle {
    /// Queue `work` unacked, with `finish` told its outcome on the writer
    /// thread after the batch commits or fails (the proxy's record pump
    /// re-queues a failed record from there).
    pub(crate) fn submit_then(
        &self,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<(), StoreError> + Send + 'static,
        finish: impl FnOnce(Result<(), StoreError>) + Send + 'static,
    ) -> Result<(), StoreError> {
        self.submit_coalesced(None, work, finish)
    }

    /// [`Self::submit_then`] carrying an optional [`CallCoalesce`] tag for
    /// same-batch `open_calls` coalescing. Uses non-blocking `try_send` so a
    /// saturated bounded queue returns retryable [`StoreError::Busy`] instead
    /// of deadlocking the writer thread or stalling Tokio workers.
    pub(crate) fn submit_coalesced(
        &self,
        coalesce: Option<CallCoalesce>,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<(), StoreError> + Send + 'static,
        finish: impl FnOnce(Result<(), StoreError>) + Send + 'static,
    ) -> Result<(), StoreError> {
        let stats = Arc::clone(&self.stats);
        let submitted = Instant::now();
        match self.tx.try_send(Job {
            acked: false,
            weight: 1,
            coalesce,
            state: Arc::new(AtomicU8::new(PENDING)),
            work: Box::new(work),
            finish: Box::new(move |outcome| {
                if outcome.is_err() {
                    stats.unacked_failures.fetch_add(1, Ordering::Relaxed);
                }
                let waited = submitted.elapsed().as_micros() as u64;
                stats
                    .max_unacked_flush_micros
                    .fetch_max(waited, Ordering::Relaxed);
                finish(outcome);
            }),
        }) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(StoreError::Busy {
                waited_ms: ACK_BOUND.as_millis() as u64,
            }),
            Err(TrySendError::Disconnected(_)) => Err(writer_gone()),
        }
    }

    /// The acked write for an async caller: wait for the job's commit, at
    /// most [`ACK_BOUND`] while it is still queued (then `Busy`, and the job
    /// is abandoned — never applied); once taken, wait for its commit.
    pub(crate) async fn call_async<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<R, StoreError> + Send + 'static,
    ) -> Result<R, StoreError> {
        self.call_async_bounded(ACK_BOUND, work).await
    }

    /// [`Self::call_async`] with an explicit queue bound (tests).
    pub(crate) async fn call_async_bounded<R: Send + 'static>(
        &self,
        bound: Duration,
        work: impl FnOnce(&mut WriterCtx<'_>) -> Result<R, StoreError> + Send + 'static,
    ) -> Result<R, StoreError> {
        let slot: Arc<Mutex<Option<R>>> = Arc::new(Mutex::new(None));
        let work_slot = Arc::clone(&slot);
        let (reply_tx, mut reply_rx) = tokio::sync::oneshot::channel::<Result<R, StoreError>>();
        let state = Arc::new(AtomicU8::new(PENDING));
        let job = Job {
            acked: true,
            weight: 1,
            coalesce: None,
            state: Arc::clone(&state),
            work: Box::new(move |ctx| {
                let value = work(ctx)?;
                *work_slot.lock().unwrap_or_else(|p| p.into_inner()) = Some(value);
                Ok(())
            }),
            finish: Box::new(move |outcome| {
                let result = outcome.and_then(|()| {
                    slot.lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .take()
                        .ok_or_else(|| {
                            StoreError::Backend("the store writer lost a job's result".to_string())
                        })
                });
                let _ = reply_tx.send(result);
            }),
        };
        match self.tx.try_send(job) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                return Err(StoreError::Busy {
                    waited_ms: bound.as_millis() as u64,
                });
            }
            Err(TrySendError::Disconnected(_)) => return Err(writer_gone()),
        }
        match tokio::time::timeout(bound, &mut reply_rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(writer_gone()),
            Err(_elapsed) => {
                if state
                    .compare_exchange(PENDING, ABANDONED, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    Err(StoreError::Busy {
                        waited_ms: bound.as_millis() as u64,
                    })
                } else {
                    reply_rx.await.unwrap_or_else(|_| Err(writer_gone()))
                }
            }
        }
    }
}

impl Drop for StoreWriter {
    fn drop(&mut self) {
        // Close the channel, then wait for the queued jobs to commit.
        self.tx.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The typed refusal every write on a read-only engine answers (story 21-4).
pub(crate) fn read_only_refusal() -> StoreError {
    StoreError::Backend(
        "this engine was opened read-only (no store writer); the write was not applied".to_string(),
    )
}

fn writer_gone() -> StoreError {
    StoreError::Backend("the store writer has stopped; the write was not applied".to_string())
}

/// A fresh copy of a batch-level failure for each job in the batch: `Busy`
/// stays `Busy` (retryable), anything else becomes a backend error naming it.
fn batch_failure(err: &StoreError) -> StoreError {
    match err {
        StoreError::Busy { waited_ms } => StoreError::Busy {
            waited_ms: *waited_ms,
        },
        other => StoreError::Backend(format!(
            "the store writer's batch did not commit, so this write was not applied: {other}"
        )),
    }
}

/// The writer loop: one batch at a time until every handle is dropped.
fn run(store: &SqliteStore, rx: &Receiver<Job>, stats: &WriterStats) {
    while let Some(batch) = next_batch(rx) {
        // Story 24-4: the calls store rolls to a new daily segment between
        // batches, never inside one.
        store.rotate_calls_if_due();
        commit_batch(store, batch, stats);
    }
}

/// Collect the next batch (see the module docs); `None` once the channel
/// closed and drained.
fn next_batch(rx: &Receiver<Job>) -> Option<Vec<Job>> {
    let first = rx.recv().ok()?;
    let started = Instant::now();
    let mut weight = first.weight;
    let mut any_acked = first.acked;
    let mut batch = vec![first];
    while weight < BATCH_MAX_EVENTS {
        let next = if any_acked {
            match rx.try_recv() {
                Ok(job) => job,
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        } else {
            let Some(left) = BATCH_WINDOW.checked_sub(started.elapsed()) else {
                break;
            };
            match rx.recv_timeout(left) {
                Ok(job) => job,
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        };
        weight += next.weight;
        any_acked |= next.acked;
        batch.push(next);
    }
    Some(batch)
}

/// Run one batch in one transaction and answer every job in it.
fn commit_batch(store: &SqliteStore, batch: Vec<Job>, stats: &WriterStats) {
    // Phase 3B (PR 3.3): coalesce `CallStart(id)` when the matching
    // `CallClose(id)` landed in the SAME batch (and no `MarkHeld(id)` landed
    // for it), skipping the redundant `open_calls` INSERT for sub-250ms calls.
    let mut closed_ids: HashSet<String> = HashSet::new();
    let mut held_ids: HashSet<String> = HashSet::new();
    for job in &batch {
        match &job.coalesce {
            Some(CallCoalesce::Close(id)) => {
                closed_ids.insert(id.clone());
            }
            Some(CallCoalesce::MarkHeld(id)) => {
                held_ids.insert(id.clone());
            }
            _ => {}
        }
    }
    let conn = store.conn();
    if let Err(err) = conn.execute_batch("BEGIN IMMEDIATE") {
        let err = super::sqlite::backend(err);
        for job in batch {
            if take(&job) {
                (job.finish)(Err(batch_failure(&err)));
            }
        }
        return;
    }
    let mut ran: Vec<(Finish, Result<(), StoreError>, Vec<Hook>)> = Vec::with_capacity(batch.len());
    let mut deferred_starts: std::collections::HashMap<String, Job> =
        std::collections::HashMap::new();
    let mut lost: Option<String> = None;
    for job in batch {
        if !take(&job) {
            // Abandoned: the caller already returned `Busy`; never apply it.
            continue;
        }
        // Phase 3B AI-55 fix (H2): hold a coalescable `Start(id)` until its
        // matching `Close(id)` commits its SAVEPOINT cleanly; if `Close(id)`
        // fails and rolls back, run the deferred `Start(id)` so the `open_calls`
        // crash-recovery row is NEVER lost.
        if let Some(CallCoalesce::Start(ref call_id)) = job.coalesce {
            if closed_ids.contains(call_id) && !held_ids.contains(call_id) {
                deferred_starts.insert(call_id.clone(), job);
                continue;
            }
        }
        if let Some(reason) = &lost {
            // The batch transaction is gone (below): never run a job outside
            // it, where its SAVEPOINT would autocommit on its own.
            (job.finish)(Err(StoreError::Backend(reason.clone())));
            continue;
        }
        let close_call_id = match &job.coalesce {
            Some(CallCoalesce::Close(id)) => Some(id.clone()),
            _ => None,
        };
        let mut ctx = WriterCtx {
            store,
            hooks: Vec::new(),
        };
        let work = job.work;
        let result = in_savepoint(conn, "job", || {
            std::panic::catch_unwind(AssertUnwindSafe(|| work(&mut ctx))).unwrap_or_else(|_| {
                Err(StoreError::Backend(
                    "a store writer job panicked; its write was rolled back".to_string(),
                ))
            })
        });
        let close_ok = result.is_ok();
        let hooks = if close_ok { ctx.hooks } else { Vec::new() };
        ran.push((job.finish, result, hooks));
        if conn.is_autocommit() {
            // SQLite rolled the whole transaction back on its own (a full
            // disk, an I/O error): every job that ran in it is undone, and
            // nothing may run until the next batch opens a new one.
            lost = Some(
                "the store writer's batch transaction was rolled back by SQLite (a full disk \
                 or an I/O error), so this write was not applied"
                    .to_string(),
            );
        }
        if let Some(id) = close_call_id {
            if let Some(start_job) = deferred_starts.remove(&id) {
                if close_ok && lost.is_none() {
                    stats.coalesced_open_calls.fetch_add(1, Ordering::Relaxed);
                    ran.push((start_job.finish, Ok(()), Vec::new()));
                } else if let Some(reason) = &lost {
                    (start_job.finish)(Err(StoreError::Backend(reason.clone())));
                } else {
                    let mut start_ctx = WriterCtx {
                        store,
                        hooks: Vec::new(),
                    };
                    let start_work = start_job.work;
                    let start_res = in_savepoint(conn, "job", || {
                        std::panic::catch_unwind(AssertUnwindSafe(|| start_work(&mut start_ctx)))
                            .unwrap_or_else(|_| {
                                Err(StoreError::Backend(
                                    "a store writer job panicked; its write was rolled back"
                                        .to_string(),
                                ))
                            })
                    });
                    let start_hooks = if start_res.is_ok() {
                        start_ctx.hooks
                    } else {
                        Vec::new()
                    };
                    ran.push((start_job.finish, start_res, start_hooks));
                    if conn.is_autocommit() {
                        lost = Some(
                            "the store writer's batch transaction was rolled back by SQLite (a full disk \
                             or an I/O error), so this write was not applied"
                                .to_string(),
                        );
                    }
                }
            }
        }
    }
    // Any deferred `Start` whose matching `Close` was abandoned or missing still runs.
    for (_id, start_job) in deferred_starts {
        if let Some(reason) = &lost {
            (start_job.finish)(Err(StoreError::Backend(reason.clone())));
            continue;
        }
        let mut start_ctx = WriterCtx {
            store,
            hooks: Vec::new(),
        };
        let start_work = start_job.work;
        let start_res = in_savepoint(conn, "job", || {
            std::panic::catch_unwind(AssertUnwindSafe(|| start_work(&mut start_ctx)))
                .unwrap_or_else(|_| {
                    Err(StoreError::Backend(
                        "a store writer job panicked; its write was rolled back".to_string(),
                    ))
                })
        });
        let start_hooks = if start_res.is_ok() {
            start_ctx.hooks
        } else {
            Vec::new()
        };
        ran.push((start_job.finish, start_res, start_hooks));
        if conn.is_autocommit() {
            lost = Some(
                "the store writer's batch transaction was rolled back by SQLite (a full disk \
                 or an I/O error), so this write was not applied"
                    .to_string(),
            );
        }
    }
    if let Some(reason) = lost {
        for (finish, _result, _hooks) in ran {
            finish(Err(StoreError::Backend(reason.clone())));
        }
        return;
    }
    match conn.execute_batch("COMMIT") {
        Ok(()) => {
            stats.batches.fetch_add(1, Ordering::Relaxed);
            stats.jobs.fetch_add(ran.len() as u64, Ordering::Relaxed);
            for (finish, result, hooks) in ran {
                for hook in hooks {
                    // A panicking hook must not take the writer thread down
                    // (every later write in the process would fail); the
                    // commit stands either way.
                    let _ = std::panic::catch_unwind(AssertUnwindSafe(hook));
                }
                finish(result);
            }
        }
        Err(err) => {
            let _ = conn.execute_batch("ROLLBACK");
            let err = super::sqlite::backend(err);
            for (finish, _result, _hooks) in ran {
                finish(Err(batch_failure(&err)));
            }
        }
    }
}

/// Claim a job for this batch; `false` if its caller already abandoned it.
fn take(job: &Job) -> bool {
    job.state
        .compare_exchange(PENDING, TAKEN, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
}

#[cfg(test)]
mod tests;
