//! Where `hekma top` reads from, on a thread of its own (the data thread),
//! handing each read to the screen as a [`Feed`] message.
//!
//! * **No host** (`StateSource`): one [`Engine::open_read_only`] handle,
//!   read every 2 s. It never opens `state.db` itself and never writes.
//! * **A host** (`HostSource`): `GET /v0/runs` (the exceptions in full,
//!   then the healthy Runs paged as the board scrolls), `GET /v0/fleet`,
//!   and the tab's own documents, plus one `GET /v0/events` stream on a
//!   thread. An event marks the board dirty and the board is read again at
//!   most 4 times a second; a full read runs every 2 s whatever happens. A
//!   `lagged` frame reads at once. A dropped stream resumes with
//!   `Last-Event-ID`; a cursor the host no longer holds (or one past its
//!   tail) reads in full and resubscribes without one. A `401` re-reads
//!   `control.json` once (a new host mints a new token). The export cursor
//!   is never acknowledged.
//! * **Never starts a host.** The host is found through `control.json`
//!   ([`HostClient::find`]); `top` switches to it when one appears and back
//!   to the state directory when its `control.json` goes away.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hekma_engine::{
    CallListingDocument, CallView, CallsQuery, Engine, FleetListing, LatchedSince, ListRunsQuery,
    ListingView, RunError, RunListingDocument, RunRate, RunView, Selector,
};
use serde_json::Value;

use super::data::{
    CallsView, Detail, DetailData, EventLine, Feed, HostView, LogPane, OpenDetail, RateSupport,
    Request, RunRow, Snapshot, SourceState, Tab, Want,
};
use crate::cli::host_client::{segment, CallError, HostClient, RemoteHost};
use crate::cli::sse::{SseItem, Timed, TimedReader, SILENCE_LIMIT};

/// How often the whole picture is read again.
pub(crate) const FULL_READ: Duration = Duration::from_secs(2);

/// The least time between two reads an event asks for (at most 4 a
/// second).
pub(crate) const DIRTY_READ: Duration = Duration::from_millis(250);

/// The longest one read of the host may take before the host counts as
/// not answering (a host that accepted the connection and then hung would
/// otherwise freeze the data thread, and no banner would ever say so).
const READ_BOUND: Duration = Duration::from_secs(10);

/// The waits between attempts to reach a host that stopped answering.
const BACKOFF_SECS: [u64; 5] = [1, 2, 4, 8, 15];

/// After this many failed attempts (about 30 s) a host that left its
/// `control.json` behind is treated as gone, and the state directory is
/// read again.
const GIVE_UP_AFTER: u32 = 5;

/// The page size the exceptions are read in (they are read in full).
const EXCEPTIONS_PAGE: usize = 1000;

/// At most this many exception pages (5,000 Runs) per read.
const EXCEPTION_PAGES: usize = 5;

/// How many calls of each kind the Calls tab reads.
const CALLS_PAGE: usize = 50;

/// How many log lines the Run detail keeps.
const LOG_LINES: usize = 200;

/// What the log pane says for a remote host: the log is a file on the
/// host's own disk, which a remote view cannot read.
pub(crate) const REMOTE_LOG: &str = "the agent's log is a file on the host's own disk, and this \
     view is remote (--host), so it is not shown here; on the host, hekma agent logs reads it";

/// Why a remote host could not be read, in the client's own words.
fn remote_failure(err: CallError) -> String {
    match err {
        CallError::Coded { message, .. }
        | CallError::Refused(message)
        | CallError::Unavailable(message)
        | CallError::NotSent(message) => message,
        CallError::Engine(err) => err.to_string(),
        CallError::EngineParked(parked) => parked.0.to_string(),
        CallError::Registry(err) => err.to_string(),
        CallError::Config(err) => err.to_string(),
    }
}

/// The event kinds the board follows.
pub(crate) const TOP_KINDS: [&str; 4] = ["transition", "budget_breach", "usage_update", "run"];

/// A message for the data thread: a request from the screen, or an item
/// from the event stream.
#[derive(Debug)]
pub(crate) enum Inbox {
    /// What the screen asked for.
    Request(Request),
    /// What the event stream read; `generation` names the stream, so items
    /// from one already replaced are dropped.
    Stream { generation: u64, item: StreamItem },
}

/// One item from the event stream thread.
#[derive(Debug)]
pub(crate) enum StreamItem {
    /// An event.
    Event(EventLine),
    /// The host skipped this many events.
    Lagged(u64),
    /// A filter read failed and one event was dropped.
    FilterError(String),
    /// The stream ended, broke or went silent: why.
    Down(String),
}

/// What the data thread knows to read with.
pub(crate) struct Feeder {
    root: PathBuf,
    /// `--read-only`: no log read.
    read_only: bool,
    /// The healthy Runs' page size.
    limit: usize,
    out: Sender<Feed>,
    inbox: Receiver<Inbox>,
    /// For the stream threads.
    inbox_tx: Sender<Inbox>,
    want: Want,
    /// The screen went away: stop.
    closed: bool,
    /// The last source state sent (sent again only when it changes).
    sent: Option<SourceState>,
    /// The generation of the stream being read, `0` for none. A stream
    /// thread whose generation is no longer this one stops at its next
    /// item and closes its connection, so a replaced stream neither leaks
    /// nor holds the host up (D8).
    live_stream: Arc<AtomicU64>,
    /// The last generation handed out (never reused, across hosts too).
    last_stream: u64,
    /// `--host`: the shared remote host to read, instead of the state root's own.
    remote: Option<Arc<std::sync::Mutex<RemoteHost>>>,
}

impl Feeder {
    /// A data thread for the state root `root`.
    pub(crate) fn new(
        root: PathBuf,
        read_only: bool,
        limit: usize,
        selector: Option<String>,
        out: Sender<Feed>,
        inbox: Receiver<Inbox>,
        inbox_tx: Sender<Inbox>,
    ) -> Self {
        Self {
            root,
            read_only,
            limit,
            out,
            inbox,
            inbox_tx,
            want: Want {
                selector,
                pages: 1,
                ..Want::default()
            },
            closed: false,
            sent: None,
            live_stream: Arc::new(AtomicU64::new(0)),
            last_stream: 0,
            remote: None,
        }
    }

    /// The same data thread reading the remote host `remote` (`--host`)
    /// instead of the state root's own.
    pub(crate) fn remote(mut self, remote: Option<Arc<std::sync::Mutex<RemoteHost>>>) -> Self {
        self.remote = remote;
        self
    }

    /// Read until the screen goes away.
    pub(crate) fn run(mut self) {
        if self.remote.is_some() {
            return self.run_remote();
        }
        while !self.closed {
            match self.serve_state() {
                Some(host) => self.serve_host(host),
                None => return,
            }
        }
    }

    /// Read a remote host until the screen goes away, trying again with
    /// backoff whenever it cannot be reached. There is no state directory
    /// to fall back to.
    fn run_remote(&mut self) {
        let mut attempt = 0u32;
        let since = clock_now();
        while !self.closed {
            let Some(spec) = self.remote.clone() else {
                return;
            };
            // The host's own words for why not (a refused bearer says to
            // check --bearer-secret; an unknown issuer names the trust), never
            // a generic line in their place. Re-resolves `--bearer-secret` on
            // 401 so rotated secrets recover seamlessly (Phase 3B AI-55 fix H4).
            let connected = {
                let mut guard = spec.lock().unwrap_or_else(|p| p.into_inner());
                guard.connect_with_refresh()
            };
            let reason = match connected {
                Ok(host) => {
                    attempt = 0;
                    self.serve_host(host.passive().planning(READ_BOUND));
                    continue;
                }
                Err(err) => remote_failure(err),
            };
            attempt += 1;
            let wait = backoff(attempt);
            self.source(SourceState::Lost {
                since: since.clone(),
                data_age_secs: 0,
                attempt,
                retry_in_secs: wait.as_secs(),
                reason,
            });
            let deadline = Instant::now() + wait;
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                if self.wait_for_request(left) || self.closed {
                    break;
                }
            }
        }
    }

    /// The host to read now: the remote one, or the state root's own found
    /// through `control.json` (never started).
    fn locate(&self) -> Option<HostClient> {
        match &self.remote {
            Some(spec) => {
                let mut guard = spec.lock().unwrap_or_else(|p| p.into_inner());
                guard
                    .connect_with_refresh()
                    .ok()
                    .map(|host| host.passive().planning(READ_BOUND))
            }
            None => find_host(&self.root),
        }
    }

    /// Whether the local host's `control.json` went away (a remote host has
    /// none, so it never goes away this way).
    fn host_file_gone(&self) -> bool {
        self.remote.is_none() && !hekma_host::control_file(&self.root).exists()
    }

    fn send(&mut self, feed: Feed) {
        if self.out.send(feed).is_err() {
            self.closed = true;
        }
    }

    fn source(&mut self, state: SourceState) {
        if self.sent.as_ref() != Some(&state) {
            self.sent = Some(state.clone());
            self.send(Feed::Source(state));
        }
    }

    /// Wait up to `wait` for the screen; `true` when a request asks for a
    /// read now. Stream items from a stream that is no longer read are
    /// dropped.
    fn wait_for_request(&mut self, wait: Duration) -> bool {
        match self.inbox.recv_timeout(wait) {
            Ok(Inbox::Request(request)) => self.want.apply(&request),
            Ok(Inbox::Stream { .. }) | Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => {
                self.closed = true;
                false
            }
        }
    }

    // ---- no host ---------------------------------------------------------

    /// Read the state directory every 2 s until a host appears (its client)
    /// or the screen goes away (`None`).
    fn serve_state(&mut self) -> Option<HostClient> {
        let mut engine: Option<(Engine, bool)> = None;
        loop {
            if self.closed {
                return None;
            }
            if hekma_host::control_file(&self.root).exists() {
                if let Some(host) = find_host(&self.root) {
                    // Let go of the read-only handle before the host's
                    // writes (a migration among them).
                    drop(engine);
                    return Some(host);
                }
            }
            let db_now = self.root.join("state.db").exists();
            // A handle opened before the database existed reads an empty
            // Fleet for ever: open again once it appears.
            if engine.as_ref().is_some_and(|(_, db)| *db != db_now) {
                engine = None;
            }
            if engine.is_none() {
                match Engine::open_read_only(Some(self.root.clone())) {
                    Ok(opened) => engine = Some((opened, db_now)),
                    Err(err) => self.source(SourceState::ReadOnly {
                        problem: Some(open_problem(&err)),
                    }),
                }
            }
            if let Some((handle, _)) = &engine {
                let read = state_snapshot(handle, &self.want, self.limit);
                let detail = self
                    .want
                    .detail
                    .clone()
                    .map(|id| state_detail(handle, &self.root, &id, self.read_only));
                match read {
                    Ok(snapshot) => {
                        self.source(SourceState::ReadOnly { problem: None });
                        self.send(Feed::Snapshot(Box::new(snapshot)));
                    }
                    Err(problem) => self.source(SourceState::ReadOnly {
                        problem: Some(problem),
                    }),
                }
                if let Some(detail) = detail {
                    self.send(Feed::Detail(Box::new(detail)));
                }
            }
            let deadline = Instant::now() + FULL_READ;
            while let Some(wait) = deadline.checked_duration_since(Instant::now()) {
                if self.wait_for_request(wait) || self.closed {
                    break;
                }
            }
        }
    }

    // ---- a host ----------------------------------------------------------

    /// Read through `host` until its `control.json` goes away or the screen
    /// does.
    fn serve_host(&mut self, mut host: HostClient) {
        self.source(SourceState::Connecting {
            addr: host.addr().to_string(),
            pid: host.pid,
        });
        let mut session = Session::start(&host, self.want.selector.as_deref());
        let mut stream = self.open_stream(&host, &mut session, None);
        let mut next_read = Instant::now();
        let mut dirty_since: Option<Instant> = None;
        let mut last_read = Instant::now() - FULL_READ;
        let mut reauthed = false;
        let mut lost: Option<Lost> = None;
        let mut log_engine: Option<Engine> = None;
        let mut stream_retry: Option<Instant> = None;
        loop {
            if self.closed {
                return;
            }
            let now = Instant::now();
            // A host that stopped answering: try again when its wait is up.
            if let Some(state) = &mut lost {
                if now >= state.retry_at {
                    if self.host_file_gone() {
                        return;
                    }
                    match self.locate() {
                        Some(found) => {
                            host = found;
                            session = Session::start(&host, self.want.selector.as_deref());
                            stream = self.open_stream(&host, &mut session, None);
                            lost = None;
                            next_read = now;
                        }
                        // A host that stays gone with its control.json
                        // left behind (it crashed): read the state
                        // directory again, still watching for a host.
                        None if state.attempt >= GIVE_UP_AFTER && self.remote.is_none() => return,
                        None => {
                            state.attempt += 1;
                            state.retry_at = now + backoff(state.attempt);
                            let shown = state.shown();
                            self.source(shown);
                        }
                    }
                }
            }
            // A stream that dropped while the host still answers.
            if lost.is_none() && stream_retry.is_some_and(|at| now >= at) {
                stream_retry = None;
                let resume = session.last_seq;
                stream = self.open_stream(&host, &mut session, resume);
            }
            let due =
                now >= next_read || dirty_since.is_some_and(|_| now >= last_read + DIRTY_READ);
            if lost.is_none() && due {
                match host_snapshot(&host, &self.want, &session, self.limit) {
                    Ok(snapshot) => {
                        reauthed = false;
                        session.data_at = Instant::now();
                        last_read = Instant::now();
                        next_read = last_read + FULL_READ;
                        dirty_since = None;
                        self.source(SourceState::Live {
                            addr: host.addr().to_string(),
                            version: host.hekma_version().to_string(),
                            streaming: stream.is_some(),
                        });
                        self.send(Feed::Snapshot(Box::new(snapshot)));
                        if let Some(id) = self.want.detail.clone() {
                            let detail = host_detail(
                                &host,
                                &session,
                                &self.root,
                                &id,
                                self.read_only,
                                &mut log_engine,
                            );
                            self.send(Feed::Detail(Box::new(detail)));
                        }
                    }
                    Err(Pull::Unauthorized) if !reauthed => {
                        // Local host: re-read control.json once; remote host:
                        // re-resolve `--bearer-secret` from env / secrets.toml
                        // so live server-side bearer rotation works seamlessly
                        // (Phase 3B / PR 3.5).
                        reauthed = true;
                        if let Some(spec) = &self.remote {
                            let mut guard = spec.lock().unwrap_or_else(|p| p.into_inner());
                            let _ = guard.refresh_token();
                        }
                        match self.locate() {
                            Some(found) => {
                                host = found;
                                session = Session::start(&host, self.want.selector.as_deref());
                                stream = self.open_stream(&host, &mut session, None);
                            }
                            None => {
                                lost = Some(Lost::new(
                                    &session,
                                    "the host refused this view's token (401)",
                                ))
                            }
                        }
                        continue;
                    }
                    Err(Pull::Unauthorized) => {
                        lost = Some(Lost::new(
                            &session,
                            "the host refused this view's token (401) after control.json was read again",
                        ));
                    }
                    Err(Pull::Gone(reason)) => {
                        if self.host_file_gone() {
                            return;
                        }
                        lost = Some(Lost::new(&session, &reason));
                    }
                    Err(Pull::Refused(message)) => {
                        self.send(Feed::Notice(message));
                        next_read = Instant::now() + FULL_READ;
                        dirty_since = None;
                    }
                }
                if let Some(state) = &lost {
                    stream = None;
                    self.live_stream.store(0, Ordering::Release);
                    // Let go of the log read's handle: the host that comes
                    // back may be a newer build that migrates the schema.
                    log_engine = None;
                    let shown = state.shown();
                    self.source(shown);
                }
            }
            // Wait for the next request, stream item or deadline.
            let now = Instant::now();
            let mut deadline = match &lost {
                Some(state) => state.retry_at,
                None => next_read,
            };
            if let (None, Some(since)) = (&lost, dirty_since) {
                deadline = deadline.min((last_read + DIRTY_READ).max(since));
            }
            if let Some(at) = stream_retry {
                deadline = deadline.min(at);
            }
            let wait = deadline.saturating_duration_since(now);
            match self.inbox.recv_timeout(wait) {
                Ok(Inbox::Request(request)) => {
                    let selector_changed =
                        matches!(&request, Request::Selector(s) if *s != self.want.selector);
                    let retry = request == Request::Retry;
                    if self.want.apply(&request) {
                        next_read = Instant::now();
                    }
                    if selector_changed && lost.is_none() {
                        session.selector.clone_from(&self.want.selector);
                        session.last_seq = None;
                        stream = self.open_stream(&host, &mut session, None);
                    }
                    if retry {
                        if let Some(state) = &mut lost {
                            state.retry_at = Instant::now();
                        } else if stream.is_none() {
                            stream_retry = Some(Instant::now());
                        }
                    }
                }
                Ok(Inbox::Stream { generation, item }) if Some(generation) == stream => {
                    match item {
                        StreamItem::Event(line) => {
                            if line.seq.is_some() {
                                session.last_seq = line.seq;
                            }
                            if TOP_KINDS.contains(&line.kind.as_str()) {
                                self.send(Feed::Event(line));
                                dirty_since.get_or_insert_with(Instant::now);
                            }
                        }
                        StreamItem::Lagged(skipped) => {
                            self.send(Feed::Lagged(skipped));
                            next_read = Instant::now();
                        }
                        StreamItem::FilterError(detail) => self.send(Feed::Notice(format!(
                            "one event was dropped because its Run's labels could not be read: \
                             {detail}"
                        ))),
                        StreamItem::Down(why) => {
                            stream = None;
                            if lost.is_none() {
                                self.send(Feed::Notice(format!("{why}; reconnecting")));
                                self.source(SourceState::Live {
                                    addr: host.addr().to_string(),
                                    version: host.hekma_version().to_string(),
                                    streaming: false,
                                });
                                // The next read says whether the host is
                                // gone; the stream resumes after a second.
                                next_read = Instant::now();
                                stream_retry = Some(Instant::now() + Duration::from_secs(1));
                            }
                        }
                    }
                }
                Ok(Inbox::Stream { .. }) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.closed = true;
                }
            }
        }
    }

    /// Open the event stream (resuming after `resume` when given) on a
    /// thread; its generation, or `None` when it could not be opened.
    fn open_stream(
        &mut self,
        host: &HostClient,
        session: &mut Session,
        resume: Option<u64>,
    ) -> Option<u64> {
        self.last_stream += 1;
        let generation = self.last_stream;
        // Whatever happens below, the stream read until now is done.
        self.live_stream.store(0, Ordering::Release);
        let path = stream_path(session.selector.as_deref(), session.has("events-kinds"));
        let body = match host.open_stream(&path, resume) {
            Ok(body) => body,
            Err(CallError::Coded { code, .. })
                if code == "cursor-below-retention" || code == "cursor-past-tail" =>
            {
                // The host no longer holds the events after the cursor (or
                // never had them): read in full and follow from now.
                session.last_seq = None;
                match host.open_stream(&path, None) {
                    Ok(body) => body,
                    Err(_) => return None,
                }
            }
            Err(CallError::Coded { message, .. }) => {
                self.send(Feed::Notice(format!(
                    "the event stream was refused: {message}"
                )));
                return None;
            }
            Err(_) => return None,
        };
        let tx = self.inbox_tx.clone();
        let live = Arc::clone(&self.live_stream);
        live.store(generation, Ordering::Release);
        let spawned = std::thread::Builder::new()
            .name("hekma-top-stream".into())
            .spawn(move || forward(body, generation, &live, tx));
        match spawned {
            Ok(_) => Some(generation),
            Err(_) => {
                self.live_stream.store(0, Ordering::Release);
                None
            }
        }
    }
}

/// Read one stream until it ends, handing each item to the data thread;
/// stop (dropping the connection) once `live` names another stream.
fn forward<R: Read + Send + 'static>(
    body: R,
    generation: u64,
    live: &AtomicU64,
    tx: Sender<Inbox>,
) {
    let mut reader = TimedReader::spawn(std::io::BufReader::new(body), SILENCE_LIMIT);
    loop {
        let item = match reader.next() {
            Timed::Item(SseItem::Comment(_)) => continue,
            Timed::Item(SseItem::Frame(frame)) => {
                let event = serde_json::from_str::<Value>(&frame.data).unwrap_or(Value::Null);
                match event["kind"].as_str() {
                    Some("lagged") => StreamItem::Lagged(event["skipped"].as_u64().unwrap_or(0)),
                    Some("filter-error") => {
                        StreamItem::FilterError(event["detail"].as_str().unwrap_or("").to_string())
                    }
                    Some("replay-error") => {
                        StreamItem::Down("the replay could not continue".into())
                    }
                    _ => StreamItem::Event(EventLine::parse(
                        frame.id.as_deref().and_then(|id| id.trim().parse().ok()),
                        &event,
                    )),
                }
            }
            Timed::End => StreamItem::Down("the host closed the event stream".into()),
            Timed::Broken(err) => StreamItem::Down(format!("the event stream broke off: {err}")),
            Timed::Silent(limit) => StreamItem::Down(format!(
                "the event stream sent nothing for {} s, not even a keep-alive",
                limit.as_secs()
            )),
        };
        if live.load(Ordering::Acquire) != generation {
            return;
        }
        let last = matches!(item, StreamItem::Down(_));
        if tx.send(Inbox::Stream { generation, item }).is_err() || last {
            return;
        }
    }
}

/// The stream's path: the board's kinds (when the host filters by kind)
/// and the Selector.
pub(crate) fn stream_path(selector: Option<&str>, host_filters_kinds: bool) -> String {
    let mut query = Vec::new();
    if host_filters_kinds {
        query.push(format!("kinds={}", segment(&TOP_KINDS.join(","))));
    }
    if let Some(selector) = selector {
        query.push(format!("selector={}", segment(selector)));
    }
    if query.is_empty() {
        "/v0/events".to_string()
    } else {
        format!("/v0/events?{}", query.join("&"))
    }
}

/// What one connection to a host knows.
pub(crate) struct Session {
    /// The host's `features` (`None`: the host lists none, a 0.12 host).
    features: Option<Vec<String>>,
    /// The Selector the stream follows.
    selector: Option<String>,
    /// The last event's outbox position, to resume after.
    last_seq: Option<u64>,
    /// When the shown data was read.
    data_at: Instant,
}

impl Session {
    fn start(host: &HostClient, selector: Option<&str>) -> Self {
        let features = host
            .call("GET", "/v0/version", None)
            .ok()
            .flatten()
            .and_then(|version| features_of(&version));
        Self {
            features,
            selector: selector.map(str::to_string),
            last_seq: None,
            data_at: Instant::now(),
        }
    }

    /// Whether the host lists `feature`.
    pub(crate) fn has(&self, feature: &str) -> bool {
        self.features
            .as_ref()
            .is_some_and(|features| features.iter().any(|f| f == feature))
    }
}

/// A version document's `features`, or `None` when it has none.
pub(crate) fn features_of(version: &Value) -> Option<Vec<String>> {
    version["features"].as_array().map(|features| {
        features
            .iter()
            .filter_map(|f| f.as_str().map(str::to_string))
            .collect()
    })
}

/// A host that stopped answering.
struct Lost {
    since: String,
    data_at: Instant,
    attempt: u32,
    retry_at: Instant,
    reason: String,
}

impl Lost {
    fn new(session: &Session, reason: &str) -> Self {
        Self {
            since: clock_now(),
            data_at: session.data_at,
            attempt: 1,
            retry_at: Instant::now() + backoff(1),
            reason: reason.to_string(),
        }
    }

    fn shown(&self) -> SourceState {
        SourceState::Lost {
            since: self.since.clone(),
            data_age_secs: self.data_at.elapsed().as_secs(),
            attempt: self.attempt,
            retry_in_secs: self
                .retry_at
                .saturating_duration_since(Instant::now())
                .as_secs()
                .max(1),
            reason: self.reason.clone(),
        }
    }
}

/// The live host serving `root`, never started, as `top` reads it: each
/// read bounded by [`READ_BOUND`] and marked passive, so `top`'s polling
/// does not keep an auto-started host up (only its event stream does,
/// inside the stream's 8-hour cap, D8).
fn find_host(root: &Path) -> Option<HostClient> {
    HostClient::find(root).map(|host| host.passive().planning(READ_BOUND))
}

/// The wait before attempt `attempt` (1, 2, 4, 8, then 15 s).
pub(crate) fn backoff(attempt: u32) -> Duration {
    let index = (attempt.max(1) as usize - 1).min(BACKOFF_SECS.len() - 1);
    Duration::from_secs(BACKOFF_SECS[index])
}

/// The time of day now, in UTC (`14:02:07Z`).
pub(crate) fn clock_now() -> String {
    clock_of(&hekma_engine::format_rfc3339(hekma_engine::now_unix_secs()))
}

/// An RFC 3339 instant's time of day (`14:02:07Z`), or `--:--:--Z`.
pub(crate) fn clock_of(at: &str) -> String {
    match at.get(11..19) {
        Some(time) if at.as_bytes().get(10) == Some(&b'T') => format!("{time}Z"),
        _ => "--:--:--Z".to_string(),
    }
}

/// What a read-only open's failure means for the screen.
fn open_problem(err: &hekma_engine::RegistryError) -> String {
    match err {
        hekma_engine::RegistryError::Store(hekma_engine::ports::StoreError::NeedsMigration {
            found,
            current,
        }) => format!(
            "the state database is at schema v{found} and this build reads v{current}; a \
             Service Host migrates it (hekma serve, or any agent command), and top never starts \
             one"
        ),
        other => format!("the state directory could not be read: {other}"),
    }
}

// ---- reads -----------------------------------------------------------------

/// Why a host read failed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Pull {
    /// The host did not answer (or broke the connection): why.
    Gone(String),
    /// The host refused the token.
    Unauthorized,
    /// The host refused the read itself: its message (the data is kept).
    Refused(String),
}

impl From<CallError> for Pull {
    fn from(err: CallError) -> Self {
        match err {
            CallError::Unavailable(message) | CallError::NotSent(message) => Pull::Gone(message),
            CallError::Coded { code, .. }
                if code == "unauthorized" || code == "credential-revoked" =>
            {
                Pull::Unauthorized
            }
            CallError::Coded { message, .. } | CallError::Refused(message) => {
                Pull::Refused(message)
            }
            CallError::Engine(err) => Pull::Refused(err.to_string()),
            CallError::EngineParked(parked) => Pull::Refused(parked.0.to_string()),
            CallError::Registry(err) => Pull::Refused(err.to_string()),
            CallError::Config(err) => Pull::Refused(err.to_string()),
        }
    }
}

fn get(host: &HostClient, path: &str) -> Result<Value, Pull> {
    host.call("GET", path, None)?
        .ok_or_else(|| Pull::Refused(format!("the host answered {path} with no body")))
}

fn decode<T: serde::de::DeserializeOwned>(value: Value, what: &str) -> Result<T, Pull> {
    serde_json::from_value(value)
        .map_err(|err| Pull::Refused(format!("the host's {what} could not be read: {err}")))
}

/// The listing's items as board rows: each item's `rate` (when it carries
/// one) beside the item.
fn rows_of(document: &Value) -> Result<Vec<RunRow>, Pull> {
    let items = document["items"].as_array().cloned().unwrap_or_default();
    items
        .into_iter()
        .map(|item| {
            let rate = serde_json::from_value::<RunRate>(item["rate"].clone()).ok();
            Ok(RunRow {
                summary: decode(item, "Run listing")?,
                rate,
            })
        })
        .collect()
}

/// Add `rows` to `into`, skipping Runs already there (`O(N)` via `HashSet`).
fn merge(into: &mut Vec<RunRow>, seen: &mut std::collections::HashSet<String>, rows: Vec<RunRow>) {
    for row in rows {
        if seen.insert(row.run_id().to_string()) {
            into.push(row);
        }
    }
}

/// One read through a host.
fn host_snapshot(
    host: &HostClient,
    want: &Want,
    session: &Session,
    limit: usize,
) -> Result<Snapshot, Pull> {
    let mut query = String::new();
    if let Some(selector) = &want.selector {
        query.push_str(&format!("&selector={}", segment(selector)));
    }
    if session.has("include-rate") {
        query.push_str("&include=rate");
    }
    let mut runs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut cursor: Option<String> = None;
    let mut need_you = 0;
    for _ in 0..EXCEPTION_PAGES {
        let after = cursor
            .as_ref()
            .map(|c| format!("&cursor={}", segment(c)))
            .unwrap_or_default();
        let page = get(
            host,
            &format!("/v0/runs?view=exceptions&limit={EXCEPTIONS_PAGE}{query}{after}"),
        )?;
        need_you = page["counts"]["listed"].as_u64().unwrap_or(0);
        merge(&mut runs, &mut seen, rows_of(&page)?);
        cursor = page["next_cursor"].as_str().map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    let (mut listed, mut healthy_open, mut more) = (0, 0, false);
    let mut cursor: Option<String> = None;
    for _ in 0..want.pages.max(1) {
        let after = cursor
            .as_ref()
            .map(|c| format!("&cursor={}", segment(c)))
            .unwrap_or_default();
        let page = get(
            host,
            &format!("/v0/runs?view=all&limit={limit}{query}{after}"),
        )?;
        // Validate top-level document structure without cloning/re-parsing
        // every item twice.
        let rates: Vec<Option<RunRate>> = page["items"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|item| serde_json::from_value::<RunRate>(item["rate"].clone()).ok())
                    .collect()
            })
            .unwrap_or_default();
        let doc: RunListingDocument = decode(page, "Run listing")?;
        listed = doc.counts.listed;
        healthy_open = doc.counts.healthy_open;
        let rows: Vec<RunRow> = doc
            .items
            .into_iter()
            .zip(rates.into_iter().chain(std::iter::repeat(None)))
            .map(|(summary, rate)| RunRow { summary, rate })
            .collect();
        merge(&mut runs, &mut seen, rows);
        cursor = doc.next_cursor;
        more = cursor.is_some();
        if !more {
            break;
        }
    }
    let fleet: FleetListing = decode(get(host, "/v0/fleet")?, "Fleet")?;
    let policies = match want.tab {
        Tab::Policies => Some(decode(
            get(host, "/v0/policies")?["policies"].clone(),
            "Policies",
        )?),
        _ => None,
    };
    let calls = match want.tab {
        Tab::Calls => Some(host_calls(host)?),
        _ => None,
    };
    let host_view = match want.tab {
        Tab::Host => Some(HostView {
            host: get(host, "/v0/host")?,
            version: get(host, "/v0/version")?,
            proxy: get(host, "/v0/proxy")?,
        }),
        _ => None,
    };
    Ok(Snapshot {
        runs,
        need_you,
        listed,
        healthy_open,
        more,
        fleet: fleet.instances,
        policies,
        calls,
        host: host_view,
        rate: if session.has("include-rate") {
            RateSupport::Available
        } else {
            RateSupport::Unavailable(host.hekma_version().to_string())
        },
        taken_at: clock_now(),
    })
}

/// The Calls tab through a host: problems, then the newest calls.
fn host_calls(host: &HostClient) -> Result<CallsView, Pull> {
    let read = |view: &str| -> Result<Vec<hekma_engine::CallRecord>, Pull> {
        let page = get(host, &format!("/v0/calls?view={view}&limit={CALLS_PAGE}"))?;
        let document: CallListingDocument = decode(page, "calls")?;
        Ok(document.items)
    };
    let (problems, recent) = match (read("problems"), read("all")) {
        (Ok(problems), Ok(recent)) => (problems, recent),
        (Err(Pull::Refused(message)), _) | (_, Err(Pull::Refused(message))) => {
            return Ok(CallsView {
                error: Some(message),
                ..CallsView::default()
            })
        }
        (Err(err), _) | (_, Err(err)) => return Err(err),
    };
    Ok(calls_view(problems, recent))
}

/// Problems first, then the newest calls that are not among them.
fn calls_view(
    problems: Vec<hekma_engine::CallRecord>,
    recent: Vec<hekma_engine::CallRecord>,
) -> CallsView {
    let recent = recent
        .into_iter()
        .filter(|call| !problems.iter().any(|p| p.call_id == call.call_id))
        .collect();
    CallsView {
        problems,
        recent,
        error: None,
    }
}

/// The Run detail through a host.
fn host_detail(
    host: &HostClient,
    session: &Session,
    root: &Path,
    run_id: &str,
    read_only: bool,
    log_engine: &mut Option<Engine>,
) -> Detail {
    let mut include = Vec::new();
    if session.has("include-rate") {
        include.push("rate");
    }
    if session.has("include-latched") {
        include.push("latched");
    }
    if session.has("include-verbs") {
        include.push("verbs");
    }
    let query = if include.is_empty() {
        String::new()
    } else {
        format!("?include={}", include.join(","))
    };
    let data = match host.get_document(&format!("/v0/runs/{}{query}", segment(run_id))) {
        Err(err) => DetailData::Failed(match Pull::from(err) {
            Pull::Gone(message) | Pull::Refused(message) => message,
            Pull::Unauthorized => "the host refused this view's token (401)".to_string(),
        }),
        Ok((200, Some(document))) => {
            match serde_json::from_value::<RunView>(document["run"].clone()) {
                Ok(view) => {
                    let log = if host.is_remote() {
                        if !read_only && view.record.process_owner {
                            view.record.instance.as_deref().map(|inst| {
                                match host.get_document(&format!(
                                    "/v0/instances/{}/logs?tail={LOG_LINES}",
                                    segment(inst)
                                )) {
                                    Ok((200, Some(doc))) => {
                                        match serde_json::from_value::<Vec<hekma_engine::LogLine>>(
                                            doc["lines"].clone(),
                                        ) {
                                            Ok(lines) => LogPane::Lines(lines),
                                            Err(_) => LogPane::Unreadable(REMOTE_LOG.to_string()),
                                        }
                                    }
                                    Ok((409, Some(doc))) => LogPane::Unreadable(
                                        doc["error"]["message"]
                                            .as_str()
                                            .unwrap_or(REMOTE_LOG)
                                            .to_string(),
                                    ),
                                    _ => LogPane::Unreadable(REMOTE_LOG.to_string()),
                                }
                            })
                        } else {
                            None
                        }
                    } else {
                        log_for(&view, read_only, || {
                            if log_engine.is_none() {
                                *log_engine = Engine::open_read_only(Some(root.to_path_buf())).ok();
                            }
                            log_engine.as_ref()
                        })
                    };
                    DetailData::Open(Box::new(OpenDetail {
                        verbs: serde_json::from_value::<hekma_engine::RunVerbs>(
                            document["verbs"].clone(),
                        )
                        .ok(),
                        rate: serde_json::from_value::<RunRate>(document["rate"].clone()).ok(),
                        latched_since: serde_json::from_value::<Vec<LatchedSince>>(
                            document["latched_since"].clone(),
                        )
                        .ok(),
                        view,
                        log,
                    }))
                }
                Err(err) => {
                    DetailData::Failed(format!("the host's Run document could not be read: {err}"))
                }
            }
        }
        Ok((410, Some(document))) => {
            match serde_json::from_value(document["compacted_run"].clone()) {
                Ok(compacted) => DetailData::Compacted(Box::new(compacted)),
                Err(_) => DetailData::Gone,
            }
        }
        Ok((404, _)) => DetailData::Gone,
        Ok((status, body)) => {
            DetailData::Failed(match Pull::from(HostClient::refusal(status, body)) {
                Pull::Gone(message) | Pull::Refused(message) => message,
                Pull::Unauthorized => "the host refused this view's token (401)".to_string(),
            })
        }
    };
    Detail {
        run_id: run_id.to_string(),
        data,
    }
}

/// The log pane for a Run's detail: its agent's log from this machine's
/// disk (the same read as `hekma agent logs`), unless `--read-only` hides
/// it or the Run owns no agent process.
fn log_for<'a>(
    view: &RunView,
    read_only: bool,
    engine: impl FnOnce() -> Option<&'a Engine>,
) -> Option<LogPane> {
    if read_only || !view.record.process_owner {
        return None;
    }
    let instance = view.record.instance.as_deref()?;
    let Some(engine) = engine() else {
        return Some(LogPane::Unreadable(
            "the state directory could not be opened to read it".to_string(),
        ));
    };
    Some(match engine.blocking().read_agent_log(instance) {
        Ok((lines, _)) => {
            let skip = lines.len().saturating_sub(LOG_LINES);
            LogPane::Lines(lines.into_iter().skip(skip).collect())
        }
        Err(err) => LogPane::Unreadable(err.to_string()),
    })
}

/// One read of the state directory.
pub(crate) fn state_snapshot(
    engine: &Engine,
    want: &Want,
    limit: usize,
) -> Result<Snapshot, String> {
    let facade = engine.blocking();
    let selector = want
        .selector
        .as_deref()
        .map(|raw| {
            raw.parse::<Selector>()
                .map_err(|err| format!("selector: {err}"))
        })
        .transpose()?;
    let list = |view: ListingView, after: Option<String>, page: usize| {
        facade
            .list_runs(ListRunsQuery {
                view,
                selector: selector.clone(),
                after,
                limit: page,
            })
            .map_err(|err| err.to_string())
    };
    let mut items = Vec::new();
    let mut cursor = None;
    let mut need_you = 0;
    for _ in 0..EXCEPTION_PAGES {
        let page = list(ListingView::Exceptions, cursor.take(), EXCEPTIONS_PAGE)?;
        need_you = page.counts.listed;
        items.extend(page.items);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    let (mut listed, mut healthy_open, mut more) = (0, 0, false);
    let mut cursor = None;
    for _ in 0..want.pages.max(1) {
        let page = list(ListingView::All, cursor.take(), limit)?;
        listed = page.counts.listed;
        healthy_open = page.counts.healthy_open;
        items.extend(page.items);
        cursor = page.next_cursor;
        more = cursor.is_some();
        if !more {
            break;
        }
    }
    let ids: Vec<String> = items
        .iter()
        .map(|item| item.record.run_id.as_str().to_string())
        .collect();
    // The burn rate is the engine's own read here too; a failed read shows
    // `—`, never a made-up figure.
    let rates = facade.run_rates(&ids).unwrap_or_default();
    let mut runs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    merge(
        &mut runs,
        &mut seen,
        items
            .into_iter()
            .map(|summary| RunRow {
                rate: rates.get(summary.record.run_id.as_str()).cloned().flatten(),
                summary,
            })
            .collect(),
    );
    let fleet = facade.fleet().map_err(|err| err.to_string())?;
    let policies = match want.tab {
        Tab::Policies => Some(facade.policies().map_err(|err| err.to_string())?),
        _ => None,
    };
    let calls = match want.tab {
        Tab::Calls => {
            let read = |view: CallView| {
                facade
                    .list_calls(CallsQuery {
                        view,
                        limit: CALLS_PAGE,
                        ..CallsQuery::default()
                    })
                    .map(|listing| listing.items)
            };
            Some(match (read(CallView::Problems), read(CallView::All)) {
                (Ok(problems), Ok(recent)) => calls_view(problems, recent),
                (Err(err), _) | (_, Err(err)) => CallsView {
                    error: Some(err.to_string()),
                    ..CallsView::default()
                },
            })
        }
        _ => None,
    };
    Ok(Snapshot {
        runs,
        need_you,
        listed,
        healthy_open,
        more,
        fleet,
        policies,
        calls,
        host: None,
        rate: RateSupport::Available,
        taken_at: clock_now(),
    })
}

/// The Run detail from the state directory.
pub(crate) fn state_detail(engine: &Engine, root: &Path, run_id: &str, read_only: bool) -> Detail {
    let _ = root;
    let facade = engine.blocking();
    let data = match facade.run(run_id) {
        Ok(view) => {
            let rate = facade
                .run_rates(&[run_id.to_string()])
                .ok()
                .and_then(|mut rates| rates.remove(run_id).flatten());
            let latched_since = facade.latched_since(run_id).ok();
            let log = log_for(&view, read_only, || Some(engine));
            DetailData::Open(Box::new(OpenDetail {
                verbs: facade.run_verbs(run_id).ok(),
                view,
                rate,
                latched_since,
                log,
            }))
        }
        Err(RunError::NotFound { .. }) => match facade.compacted_run(run_id) {
            Ok(Some(compacted)) => DetailData::Compacted(Box::new(compacted)),
            Ok(None) => DetailData::Gone,
            Err(err) => DetailData::Failed(err.to_string()),
        },
        Err(err) => DetailData::Failed(err.to_string()),
    };
    Detail {
        run_id: run_id.to_string(),
        data,
    }
}

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;
