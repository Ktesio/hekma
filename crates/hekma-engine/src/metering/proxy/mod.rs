//! The shared Metering Proxy (story 23-1, spine AD-26): one loopback
//! listener per data-path owner that replaces every per-instance listener.
//!
//! * [`identify`] — the pure per-call identification over a snapshot;
//! * [`wire`] — every `proxy-wire v1` response, header and strip rule;
//! * [`forward`] — the call state machine;
//! * [`records`] — call ids, the permit pool and the record pump.
//!
//! The listener binds `127.0.0.1` unless widened: a loopback address binds
//! that address alone, and the proxy's local URL names it; beyond loopback
//! only a wildcard address (`0.0.0.0`, `[::]`) is accepted, over TLS, so
//! the loopback address a supervised agent is given always reaches the one
//! listener (see [`ProxyStartError::LoopbackUnanswered`]). Connections are hyper
//! HTTP/1 with a 30 s header-read timeout and a keep-alive idle timeout;
//! calls are capped at [`MeteringProxyOptions::max_concurrent_calls`] and
//! the buffered bytes at [`MeteringProxyOptions::max_buffered_bytes`].
//! Graceful stop: stop accepting → in-flight calls finish within the grace
//! → the rest are aborted (`shutdown`) → the record pump closes.

#[cfg(test)]
#[path = "custody/tests.rs"]
mod custody_tests;
pub(crate) mod forward;
pub(crate) mod hold;
pub(crate) mod identify;
pub(crate) mod records;
#[cfg(test)]
mod tests;
pub(crate) mod wire;

use std::net::SocketAddr;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use crate::domain::pipeline::EvaluationInbox;
use crate::domain::runs::snapshot::SnapshotPublisher;
use crate::store::writer::WriterHandle;

/// The proxy's open-time options (story 23-1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeteringProxyOptions {
    /// Run the proxy (default `true`). A read-only engine never runs one.
    pub enabled: bool,
    /// The port (`0` = an OS pick).
    pub port: u16,
    /// Story 22-5: the address to bind; `None` is `127.0.0.1`. An address
    /// beyond loopback requires [`MeteringProxyOptions::tls`], and every
    /// call from a non-loopback peer must then carry a credential.
    pub bind: Option<std::net::IpAddr>,
    /// Story 22-5: the TLS server configuration a bind beyond loopback
    /// serves (a loopback peer may still speak plain HTTP, so a supervised
    /// agent's `http://127.0.0.1` base URL keeps working).
    pub tls: Option<ProxyTls>,
    /// Story 22-5: the host name clients on other machines use, shown in
    /// [`ProxyInfo::public_url`] (display only). Without it, a bind beyond
    /// loopback has no public URL: the wildcard bind is not an address a
    /// client can dial, so none is invented.
    pub public_host: Option<String>,
    /// Story 22-5's TEST SEAM: treat every peer as a remote one (as if it
    /// connected from another machine), so the beyond-loopback rules can be
    /// proven over `127.0.0.1` on any host. Never an operator surface.
    #[doc(hidden)]
    pub peers_as_remote: bool,
    /// Record the bound port for the state directory and reuse it (the
    /// host sets this; embedders default to an unrecorded ephemeral port).
    pub sticky: bool,
    /// Story 21-8: this run's override of the stored outbound
    /// identity-header setting (`x-hekma-run-id` and `x-hekma-labels`).
    /// `None` (the default) follows the stored setting, which an Operator
    /// changes live; `Some(on)` forces it for this run only and is never
    /// stored. A binding's own override still wins.
    pub identity_headers: Option<bool>,
    /// The most calls in flight at once.
    pub max_concurrent_calls: usize,
    /// The most request and response bytes buffered at once.
    pub max_buffered_bytes: u64,
    /// Host header values beyond the loopback literals the Host/Origin
    /// guard accepts (story 22-2, `--proxy-allowed-hosts`; empty = the
    /// loopback literals alone).
    pub allowed_hosts: Vec<String>,
    /// `Origin` header values the Host/Origin guard accepts (story 22-2,
    /// `--proxy-allowed-origins`; empty = every `Origin` is refused —
    /// SDKs send none, and a browser page's cross-site request is the
    /// threat).
    pub allowed_origins: Vec<String>,
    /// Story 23-2: the Lease and window knobs (the sweeper runs beside the
    /// proxy, in the engine that owns the data path).
    pub leases: crate::domain::runs::lease::LeaseOptions,
    /// Story 23-4: the most calls one held Run may have parked; past it a
    /// call gets the retryable hold-full refusal.
    pub max_held_per_run: usize,
    /// Story 24-2: a listening socket handed over by the Service Host this
    /// one replaces (an in-place upgrade). When it holds one, the proxy
    /// serves on it instead of binding, so no connection is refused across
    /// the hand-over; `port` and `bind` are then ignored.
    pub inherited_listener: InheritedListener,
    /// cfg(test) seam: one extra trusted root (DER) for the custody tests'
    /// TLS fake upstream.
    #[cfg(test)]
    pub(crate) test_root_der: Option<Vec<u8>>,
}

/// The upstream client's TLS config (the cfg(test) seam adds one root).
fn tls_config(options: &MeteringProxyOptions) -> std::sync::Arc<rustls::ClientConfig> {
    #[cfg(test)]
    if let Some(der) = &options.test_root_der {
        return crate::metering::relay::tls_config_with_root(der);
    }
    let _ = options;
    crate::metering::relay::default_tls_config()
}

/// Story 24-2: a listening socket handed over to this engine, taken once by
/// the proxy at start. Clones share the one slot; two options compare equal
/// when they share it (or both hold none).
#[derive(Clone, Default)]
pub struct InheritedListener(Option<Arc<std::sync::Mutex<Option<std::net::TcpListener>>>>);

impl InheritedListener {
    /// Wrap a listening socket for the proxy to serve on.
    pub fn new(listener: std::net::TcpListener) -> Self {
        InheritedListener(Some(Arc::new(std::sync::Mutex::new(Some(listener)))))
    }

    /// The socket, once.
    fn take(&self) -> Option<std::net::TcpListener> {
        self.0
            .as_ref()
            .and_then(|slot| slot.lock().unwrap_or_else(|p| p.into_inner()).take())
    }
}

impl std::fmt::Debug for InheritedListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "InheritedListener(Some)"
        } else {
            "InheritedListener(None)"
        })
    }
}

impl PartialEq for InheritedListener {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl Eq for InheritedListener {}

#[cfg(test)]
mod inherited_tests {
    use super::InheritedListener;

    #[test]
    fn an_inherited_socket_is_taken_once_and_compares_by_its_slot() {
        let none = InheritedListener::default();
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let one = InheritedListener::new(socket);
        let shared = one.clone();
        let other = InheritedListener::new(std::net::TcpListener::bind("127.0.0.1:0").unwrap());
        assert_eq!(format!("{none:?}"), "InheritedListener(None)");
        assert_eq!(format!("{one:?}"), "InheritedListener(Some)");
        assert_eq!(none, InheritedListener::default());
        assert_eq!(one, shared);
        assert_ne!(one, other);
        assert_ne!(one, none);
        assert!(shared.take().is_some());
        assert!(one.take().is_none(), "the one slot is shared");
        assert!(none.take().is_none());
    }
}

impl Default for MeteringProxyOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 0,
            bind: None,
            tls: None,
            public_host: None,
            peers_as_remote: false,
            sticky: false,
            identity_headers: None,
            max_concurrent_calls: 512,
            max_buffered_bytes: 512 * 1024 * 1024,
            allowed_hosts: Vec::new(),
            allowed_origins: Vec::new(),
            leases: crate::domain::runs::lease::LeaseOptions::default(),
            max_held_per_run: hold::DEFAULT_MAX_HELD_PER_RUN,
            inherited_listener: InheritedListener::default(),
            #[cfg(test)]
            test_root_der: None,
        }
    }
}

/// The TLS server configuration of a proxy bound beyond loopback (story
/// 22-5). Compared by identity: two options are equal when they share the
/// one configuration.
#[derive(Clone)]
pub struct ProxyTls(pub Arc<rustls::ServerConfig>);

impl std::fmt::Debug for ProxyTls {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProxyTls(..)")
    }
}

impl PartialEq for ProxyTls {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ProxyTls {}

/// Where the proxy listens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProxyInfo {
    /// The local address (a supervised agent's base URL, and every loopback
    /// client's): `http://127.0.0.1:<port>`, or the loopback address the
    /// proxy is bound to (`http://[::1]:<port>` for an IPv6 loopback bind).
    pub url: String,
    /// The bound port.
    pub port: u16,
    /// Story 22-5: the bound address (`127.0.0.1` unless widened).
    pub bind: std::net::IpAddr,
    /// Story 22-5: whether the listener serves TLS (a bind beyond
    /// loopback); a client beyond loopback uses `https://`.
    pub tls: bool,
    /// Story 22-5: the address clients on other machines use: `https://`
    /// and the public host, when bound beyond loopback and a public host was
    /// given. `None` otherwise (an unspecified bind address is not one a
    /// client can dial).
    pub public_url: Option<String>,
}

impl ProxyInfo {
    /// Whether the listener is bound beyond loopback (story 22-5).
    pub fn beyond_loopback(&self) -> bool {
        !self.bind.is_loopback()
    }
}

/// Whether a peer address is loopback (story 22-5): `127.0.0.0/8` and
/// `::1`, an IPv4-mapped loopback included. `0.0.0.0`, `::` and every
/// routable address are not.
pub(crate) fn peer_is_loopback(ip: std::net::IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

/// Why the proxy did not start.
#[derive(Debug, thiserror::Error)]
pub enum ProxyStartError {
    /// The address could not be bound (in use, not on this machine, or not
    /// permitted); `kind` is the OS error's kind, so a caller can tell them
    /// apart.
    #[error("the metering proxy could not listen on {addr}: {reason}")]
    Bind {
        addr: SocketAddr,
        kind: std::io::ErrorKind,
        reason: String,
    },
    /// Story 22-5: an address beyond loopback without TLS.
    #[error(
        "the metering proxy cannot bind {} beyond loopback without transport encryption: \
         pass --proxy-tls-cert and --proxy-tls-key (PEM files), or bind 127.0.0.1",
        ip_for_display(*.bind)
    )]
    NonLoopbackWithoutTls { bind: std::net::IpAddr },
    /// A specific address beyond loopback (known before anything binds). A
    /// supervised agent's base URL names `127.0.0.1`, and the proxy is one
    /// listener, so only a wildcard address is accepted; the bind is refused
    /// rather than left to refuse the agent.
    #[error(
        "the metering proxy cannot bind {}: beyond loopback it must be a wildcard address \
         (0.0.0.0, or [::] where it also takes IPv4), because supervised agents reach the \
         one listener on 127.0.0.1; bind 0.0.0.0 and restrict the interface with a firewall, \
         or bind a loopback address",
        ip_for_display(*.bind)
    )]
    BindMissesLoopback { bind: std::net::IpAddr },
    /// A wildcard IPv4 bind whose start check got no answer: nothing accepted
    /// the check's own connection to `127.0.0.1:<port>`, so supervised agents
    /// would not reach the proxy. (`[::]` has its own variant,
    /// [`Self::Ipv6OnlyWildcard`].)
    #[error(
        "the metering proxy cannot bind {} on port {port}: 127.0.0.1:{port} did not answer the \
         start check, so supervised agents could not reach the proxy there; check that this \
         machine's loopback interface is up, or pass another port with --metering-listen",
        ip_for_display(*.bind)
    )]
    LoopbackUnanswered { bind: std::net::IpAddr, port: u16 },
    /// `[::]` on a system whose IPv6 sockets take only IPv6 (Windows by
    /// default; Linux with `bindv6only`): `127.0.0.1` does not reach it.
    #[error(
        "the metering proxy cannot bind [::]: it takes only IPv6 here, so 127.0.0.1, where \
         supervised agents reach the proxy, does not reach it; bind 0.0.0.0 instead"
    )]
    Ipv6OnlyWildcard,
    /// A wildcard bind whose `127.0.0.1:<port>` reaches another process: the
    /// more specific address wins, so the agents' calls (and the keys they
    /// carry) would go there, not to the proxy.
    #[error(
        "the metering proxy cannot bind {} on port {port}: 127.0.0.1:{port} is held by another \
         process, so supervised agents' calls would reach it instead of the proxy; free the \
         port or pass another with --metering-listen",
        ip_for_display(*.bind)
    )]
    LoopbackHeldElsewhere { bind: std::net::IpAddr, port: u16 },
}

/// An IP for a message: an IPv6 literal is bracketed (`[2001:db8::7]`).
fn ip_for_display(ip: std::net::IpAddr) -> String {
    match ip {
        std::net::IpAddr::V6(ip) => format!("[{ip}]"),
        ip => ip.to_string(),
    }
}

/// The open-time note for a proxy that did not start: the error (it names the
/// address it tried) and what that means for agents. Only the bind errors
/// need a remedy added here; every other error already ends with its own, so
/// the note adds none to it.
pub(crate) fn start_failure_note(err: &ProxyStartError) -> String {
    let consequence = match err {
        ProxyStartError::Bind {
            kind: std::io::ErrorKind::AddrNotAvailable,
            ..
        } => "Agents that meter through it cannot start until you bind an address this machine \
              has (--metering-listen)."
            .to_string(),
        ProxyStartError::Bind { .. } => "Agents that meter through it cannot start until the \
              address is free or you pass another port with --metering-listen."
            .to_string(),
        _ => "Agents that meter through it cannot start until that is fixed.".to_string(),
    };
    let described = err.to_string();
    let mut chars = described.chars();
    let sentence: String = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    format!("{sentence}. {consequence}")
}

/// The address a local client (a supervised agent) uses: the bound address
/// when it is loopback, else `127.0.0.1` (a wildcard bind answers there).
fn local_addr(bind: std::net::IpAddr, port: u16) -> SocketAddr {
    let host = if bind.is_loopback() {
        bind
    } else {
        std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)
    };
    SocketAddr::new(host, port)
}

/// A host for a URL's authority: an IPv6 literal is bracketed.
fn url_host(host: &str) -> String {
    match host.parse::<std::net::Ipv6Addr>() {
        Ok(ip) => format!("[{ip}]"),
        Err(_) => host.to_string(),
    }
}

/// What a start-time connection to `127.0.0.1:<port>` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoopbackProbe {
    /// The proxy's own listener accepted it.
    Ours,
    /// Nothing answered.
    Unreachable,
    /// Something answered that is not the proxy's listener.
    Foreign,
}

/// Whether a wildcard bind really serves `127.0.0.1:<port>`: connect there,
/// then accept on the proxy's own listener and require the accepted peer to
/// be the probe's own socket. A connection that merely succeeds proves nothing
/// (another process may hold `127.0.0.1:<port>`: the more specific address wins
/// on some systems). The probe's connection is taken here and dropped, so it
/// never reaches the accept loop and is never a proxied call.
fn probe_loopback(listener: &std::net::TcpListener, port: u16) -> LoopbackProbe {
    let target = SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, port));
    let Ok(stream) = std::net::TcpStream::connect_timeout(&target, Duration::from_millis(500))
    else {
        return LoopbackProbe::Unreachable;
    };
    let Ok(mine) = stream.local_addr() else {
        return LoopbackProbe::Foreign;
    };
    if listener.set_nonblocking(true).is_err() {
        return LoopbackProbe::Foreign;
    }
    let deadline = std::time::Instant::now() + Duration::from_millis(500);
    while std::time::Instant::now() < deadline {
        match listener.accept() {
            Ok((_, peer)) => {
                if peer.ip().to_canonical() == mine.ip().to_canonical()
                    && peer.port() == mine.port()
                {
                    return LoopbackProbe::Ours;
                }
                // Someone else's connection: not ours, keep looking.
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => return LoopbackProbe::Foreign,
        }
    }
    LoopbackProbe::Foreign
}

/// Whether a bind keeps `127.0.0.1` reachable: a loopback bind always does; a
/// wildcard bind does where `probe` (run only then) finds its own listener
/// there; any other address does not.
fn covers_loopback(
    bind: std::net::IpAddr,
    port: u16,
    probe: impl FnOnce() -> LoopbackProbe,
) -> Result<(), ProxyStartError> {
    if bind.is_loopback() {
        return Ok(());
    }
    if !bind.is_unspecified() {
        return Err(ProxyStartError::BindMissesLoopback { bind });
    }
    match probe() {
        LoopbackProbe::Ours => Ok(()),
        LoopbackProbe::Unreachable if bind.is_ipv6() => Err(ProxyStartError::Ipv6OnlyWildcard),
        LoopbackProbe::Unreachable => Err(ProxyStartError::LoopbackUnanswered { bind, port }),
        LoopbackProbe::Foreign => Err(ProxyStartError::LoopbackHeldElsewhere { bind, port }),
    }
}

/// The header-read timeout (slowloris).
pub(crate) const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(30);

/// A running proxy. Dropping it stops it at once (no grace).
pub(crate) struct MeteringProxy {
    info: ProxyInfo,
    shared: Arc<forward::ProxyShared>,
    /// The stop signal: the grace, and whether to keep the listening
    /// socket open for a successor (story 24-2) instead of closing it.
    stop: Option<tokio::sync::watch::Sender<Option<(Duration, bool)>>>,
    /// The accept loop; it hands the listener back when asked to keep it.
    task: Option<tokio::task::JoinHandle<Option<TcpListener>>>,
    /// Story 23-2: the Lease sweeper (aborted before the record pump
    /// closes, so the store writer can close).
    sweeper: Option<tokio::task::JoinHandle<()>>,
}

/// What the proxy needs from its engine.
pub(crate) struct ProxyDeps {
    pub snapshot: Arc<SnapshotPublisher>,
    pub writer: WriterHandle,
    pub inbox: Arc<EvaluationInbox>,
    pub diagnostics: Arc<dyn Fn(String) + Send + Sync>,
    /// Story 22-2: the custody cache — the swap's value source (in-memory
    /// only, refreshed off the hot path).
    pub custody: Arc<crate::domain::custody::CustodyCache>,
    /// Story 24-4: the calls directory, whose files past the calls
    /// retention window the daily pass deletes whole (`None`: no files).
    pub calls_dir: Option<std::path::PathBuf>,
}

impl MeteringProxy {
    /// Bind `127.0.0.1:<port>` and start serving on `handle`.
    pub(crate) fn start(
        handle: &tokio::runtime::Handle,
        options: &MeteringProxyOptions,
        deps: ProxyDeps,
    ) -> Result<Self, ProxyStartError> {
        let port = options.port;
        let bind = options
            .bind
            .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
        let beyond_loopback = !bind.is_loopback();
        if beyond_loopback && options.tls.is_none() {
            return Err(ProxyStartError::NonLoopbackWithoutTls { bind });
        }
        // Only a specific address is refused up front; whether `[::]` takes
        // IPv4 is probed once the socket is bound (below).
        if beyond_loopback && !bind.is_unspecified() {
            return Err(ProxyStartError::BindMissesLoopback { bind });
        }
        let wanted = SocketAddr::new(bind, port);
        let bind_error = |err: std::io::Error| ProxyStartError::Bind {
            addr: wanted,
            kind: err.kind(),
            reason: err.to_string(),
        };
        // Story 24-2: a handed-over socket is served as is.
        let inherited = options.inherited_listener.take();
        let handed_over = inherited.is_some();
        let std_listener = match inherited {
            Some(listener) => listener,
            None => std::net::TcpListener::bind(wanted).map_err(bind_error)?,
        };
        let addr: SocketAddr = std_listener.local_addr().map_err(bind_error)?;
        if !handed_over {
            // A wildcard bind serves 127.0.0.1 only if this listener is what
            // answers there: ask the socket itself, before the accept loop
            // exists (see `probe_loopback`). A handed-over socket was probed
            // when its first owner started.
            covers_loopback(bind, addr.port(), || {
                probe_loopback(&std_listener, addr.port())
            })?;
        }
        std_listener.set_nonblocking(true).map_err(bind_error)?;
        let listener = {
            let _guard = handle.enter();
            TcpListener::from_std(std_listener).map_err(bind_error)?
        };
        let local = local_addr(bind, addr.port());
        let pump = Arc::new(records::RecordPump {
            permits: Arc::new(Semaphore::new(records::RECORD_PERMITS)),
            writer: std::sync::Mutex::new(Some(deps.writer.clone())),
            runs: Arc::clone(&deps.snapshot),
            inbox: deps.inbox,
            stats: Arc::default(),
            diagnostics: Arc::clone(&deps.diagnostics),
            leases: options.leases,
            #[cfg(test)]
            fail_closes: Arc::default(),
            #[cfg(test)]
            prerecord_closes: Arc::default(),
        });
        let kib = (options.max_buffered_bytes / 1024).clamp(1, u64::from(u32::MAX >> 3));
        let shared = Arc::new(forward::ProxyShared {
            snapshot: deps.snapshot,
            pump,
            client: crate::metering::relay::proxy_client(tls_config(options)),
            identity_headers_flag: options.identity_headers,
            inflight: Arc::new(Semaphore::new(options.max_concurrent_calls.max(1))),
            max_calls: options.max_concurrent_calls.max(1),
            buffered_kib: Arc::new(Semaphore::new(kib as usize)),
            counters: forward::RefusalCounters::default(),
            authority: local.to_string(),
            owner: crate::ports::ProcessBackend::self_fingerprint(&crate::backends::current()),
            stopping: Arc::new(AtomicBool::new(false)),
            pending: std::sync::Mutex::default(),
            diagnostics: deps.diagnostics,
            last_note_minute: std::sync::atomic::AtomicU64::new(0),
            custody: deps.custody,
            allowed_hosts: options.allowed_hosts.clone().into(),
            allowed_origins: options.allowed_origins.clone().into(),
            holds: Arc::new(hold::HoldQueues::new(options.max_held_per_run)),
            beyond_loopback,
            #[cfg(test)]
            ensure_delay: std::sync::Mutex::new(None),
        });
        let (stop, stop_rx) = tokio::sync::watch::channel(None);
        let acceptor = options
            .tls
            .as_ref()
            .map(|tls| tokio_rustls::TlsAcceptor::from(Arc::clone(&tls.0)));
        let task = handle.spawn(accept_loop(
            listener,
            Arc::clone(&shared),
            stop_rx,
            acceptor,
            options.peers_as_remote,
        ));
        let sweeper = spawn_sweeper(
            handle,
            deps.calls_dir,
            deps.writer,
            Arc::clone(&shared.pump.runs),
            Arc::clone(&shared.pump.inbox),
            options.leases,
            Arc::clone(&shared.pump.diagnostics),
            Arc::clone(&shared.holds),
        );
        Ok(Self {
            info: ProxyInfo {
                url: format!("http://{local}"),
                port: addr.port(),
                bind,
                tls: options.tls.is_some(),
                // A wildcard bind is not an address a client can dial, so
                // without the operator's public host there is none to show.
                public_url: options
                    .public_host
                    .as_deref()
                    .filter(|_| beyond_loopback)
                    .map(|host| format!("https://{}:{}", url_host(host), addr.port())),
            },
            shared,
            stop: Some(stop),
            task: Some(task),
            sweeper: Some(sweeper),
        })
    }

    /// Where it listens.
    pub(crate) fn info(&self) -> &ProxyInfo {
        &self.info
    }

    /// Story 24-5: the unscented calls served (`shadow`) and refused
    /// (`enforce`) since start — the exporter samples them at each flush.
    pub(crate) fn unscented_counts(&self) -> (u64, u64) {
        let counters = &self.shared.counters;
        (
            counters
                .unscented_served
                .load(std::sync::atomic::Ordering::Relaxed),
            counters
                .unscented_refused
                .load(std::sync::atomic::Ordering::Relaxed),
        )
    }

    /// The shared call state (the seam tests drive its test hooks).
    #[cfg(test)]
    pub(crate) fn shared(&self) -> &Arc<forward::ProxyShared> {
        &self.shared
    }

    /// Stop gracefully: stop accepting, let in-flight calls finish within
    /// `grace`, abort the rest (recorded `shutdown`), then close the record
    /// pump so the store writer can close.
    pub(crate) async fn shutdown(&mut self, grace: Duration) {
        let _ = self.stop_with(grace, false).await;
    }

    /// Story 24-2: [`Self::shutdown`], keeping the listening socket open
    /// and handing it back (blocking mode off, as bound) for a successor.
    pub(crate) async fn shutdown_keeping_listener(
        &mut self,
        grace: Duration,
    ) -> Option<std::net::TcpListener> {
        let kept = self.stop_with(grace, true).await?;
        kept.into_std().ok()
    }

    async fn stop_with(&mut self, grace: Duration, keep: bool) -> Option<TcpListener> {
        if let Some(sweeper) = self.sweeper.take() {
            sweeper.abort();
            let _ = sweeper.await;
        }
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(Some((grace, keep)));
        }
        let kept = match self.task.take() {
            Some(task) => task.await.ok().flatten(),
            None => None,
        };
        self.shared.pump.close();
        kept
    }
}

impl Drop for MeteringProxy {
    fn drop(&mut self) {
        self.shared
            .stopping
            .store(true, std::sync::atomic::Ordering::Release);
        if let Some(sweeper) = self.sweeper.take() {
            sweeper.abort();
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.shared.pump.close();
    }
}

/// The Lease sweeper (story 23-2): one writer job per tick marks expired
/// or idle Runs `silent` and ends Runs silent past the window, publishing
/// before return; the Run events reach the bus through the evaluation
/// inbox (drained on the reaper tick).
#[allow(clippy::too_many_arguments)]
fn spawn_sweeper(
    handle: &tokio::runtime::Handle,
    calls_dir: Option<std::path::PathBuf>,
    writer: WriterHandle,
    runs: Arc<SnapshotPublisher>,
    inbox: Arc<EvaluationInbox>,
    leases: crate::domain::runs::lease::LeaseOptions,
    diagnostics: Arc<dyn Fn(String) + Send + Sync>,
    holds: Arc<hold::HoldQueues>,
) -> tokio::task::JoinHandle<()> {
    handle.spawn(async move {
        // Story 23-4: the task also reports each held Run's parked count
        // and oldest start, coalesced to once a second; at start nothing is
        // parked (parked calls are connections, not rows).
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let sweep_every = Duration::from_secs(leases.sweep_interval_secs.max(1));
        let mut last_sweep: Option<std::time::Instant> = None;
        let mut last_note: Option<std::time::Instant> = None;
        // Story 24-4: the retention pass runs at start and then daily.
        let mut last_retention: Option<std::time::Instant> = None;
        let retention_every =
            Duration::from_secs(crate::domain::runs::retention::COMPACTION_INTERVAL_SECS);
        let _ = writer
            .call_async(|ctx| ctx.store().reset_held_stats())
            .await;
        loop {
            tick.tick().await;
            if last_retention.is_none_or(|at| at.elapsed() >= retention_every) {
                last_retention = Some(std::time::Instant::now());
                retention_pass(&writer, calls_dir.as_deref(), &diagnostics).await;
            }
            let reports = holds.take_reports();
            if !reports.is_empty() {
                let _ = writer
                    .call_async(move |ctx| {
                        for (run_id, count, oldest) in &reports {
                            ctx.store()
                                .set_held_stats(run_id, *count as u64, oldest.as_deref())?;
                        }
                        Ok(())
                    })
                    .await;
            }
            if last_sweep.is_some_and(|at| at.elapsed() < sweep_every) {
                continue;
            }
            last_sweep = Some(std::time::Instant::now());
            let runs = Arc::clone(&runs);
            let inbox = Arc::clone(&inbox);
            let swept = writer
                .call_async(move |ctx| {
                    // The Operator's stored settings are read every tick, so
                    // a change takes effect at the next one.
                    let stored = ctx.store().stored_lease_settings()?;
                    let (effective, scope) =
                        crate::domain::runs::lease::effective(&leases, stored.as_ref());
                    let changes = crate::domain::runs::lease::sweep(
                        ctx.store(),
                        &effective,
                        scope,
                        crate::time::now_unix_secs(),
                    )?;
                    if changes.events.is_empty() && changes.entries.is_empty() {
                        return Ok(());
                    }
                    let events = crate::domain::runs::ops::commit(ctx, &runs, changes)?;
                    ctx.after_commit(move || inbox.push_run_events(events));
                    Ok(())
                })
                .await;
            if let Err(err) = swept {
                let quiet = last_note.is_some_and(|at| at.elapsed() < Duration::from_secs(60));
                if !quiet && !matches!(err, crate::ports::StoreError::Busy { .. }) {
                    last_note = Some(std::time::Instant::now());
                    diagnostics(format!("the Lease sweeper could not run this pass ({err})"));
                }
            }
        }
    })
}

/// One retention pass (story 24-4): compact the ended Runs past the Run
/// window in bounded writer jobs, delete whole the calls files past the
/// calls window, record what was done, and say so in one line when
/// anything was. A store error stops the pass early; the next one resumes.
async fn retention_pass(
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

/// How long a client beyond loopback may take to complete its TLS
/// handshake (story 22-5; the Control API listener's bound).
const HANDSHAKE_BOUND: Duration = Duration::from_secs(10);

/// The first byte of a TLS record carrying a handshake (a ClientHello).
const TLS_HANDSHAKE_RECORD: u8 = 0x16;

/// Serve one connection's HTTP/1.1 calls.
async fn serve_connection<I>(io: I, shared: Arc<forward::ProxyShared>, peer_loopback: bool)
where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let service = service_fn(move |req| {
        let shared = Arc::clone(&shared);
        async move {
            Ok::<_, std::convert::Infallible>(forward::serve(shared, req, peer_loopback).await)
        }
    });
    let _ = hyper::server::conn::http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_READ_TIMEOUT)
        .keep_alive(true)
        .serve_connection(TokioIo::new(io), service)
        .await;
}

/// One accepted connection (story 22-5): without TLS, served as is. With
/// TLS, a loopback peer that opens with plain HTTP is served as today (a
/// supervised agent's `http://127.0.0.1` base URL); every other connection
/// must complete a TLS handshake within the bound, and a failed or
/// overrunning one closes that connection — a non-loopback peer is never
/// served in plaintext.
async fn accept_connection(
    stream: tokio::net::TcpStream,
    peer_loopback: bool,
    shared: Arc<forward::ProxyShared>,
    acceptor: Option<tokio_rustls::TlsAcceptor>,
) {
    let Some(acceptor) = acceptor else {
        return serve_connection(stream, shared, peer_loopback).await;
    };
    if peer_loopback {
        let mut first = [0u8; 1];
        let peeked = tokio::time::timeout(HANDSHAKE_BOUND, stream.peek(&mut first)).await;
        match peeked {
            Ok(Ok(1)) if first[0] != TLS_HANDSHAKE_RECORD => {
                return serve_connection(stream, shared, peer_loopback).await;
            }
            Ok(Ok(1)) => {}
            _ => return,
        }
    }
    if let Ok(Ok(tls)) = tokio::time::timeout(HANDSHAKE_BOUND, acceptor.accept(stream)).await {
        serve_connection(tls, shared, peer_loopback).await;
    }
}

async fn accept_loop(
    listener: TcpListener,
    shared: Arc<forward::ProxyShared>,
    mut stop: tokio::sync::watch::Receiver<Option<(Duration, bool)>>,
    acceptor: Option<tokio_rustls::TlsAcceptor>,
    peers_as_remote: bool,
) -> Option<TcpListener> {
    let mut connections = tokio::task::JoinSet::new();
    let (grace, keep) = loop {
        tokio::select! {
            changed = stop.changed() => {
                let asked = if changed.is_ok() { *stop.borrow() } else { None };
                break asked.unwrap_or((Duration::ZERO, false));
            }
            accepted = listener.accept() => {
                let Ok((stream, peer)) = accepted else { continue };
                let _ = stream.set_nodelay(true);
                // Story 22-5: each connection's peer scope, stamped once.
                let peer_loopback = peer_is_loopback(peer.ip()) && !peers_as_remote;
                connections.spawn(accept_connection(
                    stream,
                    peer_loopback,
                    Arc::clone(&shared),
                    acceptor.clone(),
                ));
                // Reap finished connections so the set stays small.
                while connections.try_join_next().is_some() {}
            }
        }
    };
    // Story 24-2: a successor takes the socket over — it stays open, so a
    // connection that arrives meanwhile waits in the kernel's backlog
    // instead of being refused. Otherwise it closes now.
    let kept = if keep {
        Some(listener)
    } else {
        drop(listener);
        None
    };
    // Story 23-4: stopping from now on — a parked call answers the
    // retryable `hekma_hold_interrupted` within its re-check tick instead
    // of waiting out the grace to be aborted unanswered.
    shared
        .stopping
        .store(true, std::sync::atomic::Ordering::Release);
    // In-flight calls finish within the grace; the rest are aborted (their
    // drop guards record `shutdown`).
    let deadline = tokio::time::Instant::now() + grace;
    while !connections.is_empty() {
        // An idle keep-alive connection has no call in flight: once every
        // admission slot is free, nothing is left to wait for.
        if shared.inflight.available_permits() >= shared.max_calls {
            break;
        }
        if tokio::time::timeout_at(deadline, connections.join_next())
            .await
            .is_err()
        {
            break;
        }
    }
    shared
        .stopping
        .store(true, std::sync::atomic::Ordering::Release);
    connections.abort_all();
    while connections.join_next().await.is_some() {}
    kept
}

#[cfg(test)]
mod address_tests {
    use super::{
        covers_loopback, local_addr, probe_loopback, start_failure_note, url_host, LoopbackProbe,
        ProxyStartError,
    };
    use std::net::IpAddr;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_local_url_names_the_loopback_bind_and_otherwise_127_0_0_1() {
        for (bind, local) in [
            ("127.0.0.1", "127.0.0.1:4693"),
            ("127.0.0.2", "127.0.0.2:4693"),
            ("::1", "[::1]:4693"),
            ("0.0.0.0", "127.0.0.1:4693"),
            ("::", "127.0.0.1:4693"),
        ] {
            assert_eq!(local_addr(ip(bind), 4693).to_string(), local, "{bind}");
        }
    }

    #[test]
    fn an_ipv6_host_is_bracketed_in_a_url_and_a_name_is_not() {
        assert_eq!(url_host("::1"), "[::1]");
        assert_eq!(url_host("2001:db8::1"), "[2001:db8::1]");
        assert_eq!(url_host("proxy.example"), "proxy.example");
        assert_eq!(url_host("192.0.2.1"), "192.0.2.1");
        // An already bracketed literal is not an `Ipv6Addr`: left as given.
        assert_eq!(url_host("[2001:db8::1]"), "[2001:db8::1]");
    }

    #[test]
    fn only_a_bind_whose_own_listener_answers_on_ipv4_loopback_is_accepted_beyond_loopback() {
        let never = || -> LoopbackProbe { panic!("no probe is needed") };
        assert!(covers_loopback(ip("127.0.0.1"), 1, never).is_ok());
        assert!(covers_loopback(ip("::1"), 1, never).is_ok());
        // A wildcard is accepted only when the probe finds the proxy's own
        // listener on 127.0.0.1, whichever family.
        for wildcard in ["0.0.0.0", "::"] {
            assert!(covers_loopback(ip(wildcard), 9, || LoopbackProbe::Ours).is_ok());
            let held = covers_loopback(ip(wildcard), 9, || LoopbackProbe::Foreign).unwrap_err();
            assert!(matches!(
                held,
                ProxyStartError::LoopbackHeldElsewhere { port: 9, .. }
            ));
            assert!(
                held.to_string()
                    .contains("127.0.0.1:9 is held by another process"),
                "{held}"
            );
        }
        // Nothing answering: `[::]` is IPv6-only here, with its own words.
        let v6 = covers_loopback(ip("::"), 9, || LoopbackProbe::Unreachable).unwrap_err();
        assert!(matches!(v6, ProxyStartError::Ipv6OnlyWildcard));
        let text = v6.to_string();
        assert!(
            text.contains("[::] takes only") || text.contains("cannot bind [::]: it takes only"),
            "{text}"
        );
        assert!(text.contains("bind 0.0.0.0 instead"), "{text}");
        assert!(!text.contains("must be a wildcard"), "{text}");
        let v4 = covers_loopback(ip("0.0.0.0"), 9, || LoopbackProbe::Unreachable).unwrap_err();
        assert!(matches!(
            v4,
            ProxyStartError::LoopbackUnanswered { port: 9, .. }
        ));
        let text = v4.to_string();
        assert!(
            text.contains("127.0.0.1:9 did not answer the start check"),
            "{text}"
        );
        assert!(!text.contains("must be a wildcard"), "{text}");
        // A specific address never is, whatever a probe would say.
        for specific in ["192.0.2.7", "10.0.0.5", "2001:db8::7", "::ffff:127.0.0.1"] {
            let refused = covers_loopback(ip(specific), 9, || LoopbackProbe::Ours).unwrap_err();
            let text = refused.to_string();
            let shown = match specific.contains(':') {
                true => format!("[{specific}]"),
                false => specific.to_string(),
            };
            assert!(
                text.contains(&format!("cannot bind {shown}:"))
                    && text.contains("wildcard")
                    && text.contains("0.0.0.0"),
                "{text}"
            );
        }
    }

    #[test]
    fn the_probe_accepts_only_its_own_connection_on_the_listener_it_asks() {
        // Our own listener on an IPv4 wildcard: the probe connects through
        // 127.0.0.1 and finds itself.
        let ours = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let port = ours.local_addr().unwrap().port();
        assert_eq!(probe_loopback(&ours, port), LoopbackProbe::Ours);
        // The probe took its own connection off the listener: nothing is left
        // queued for the accept loop, so the check is never a proxied call.
        // (The probe leaves the listener non-blocking.)
        assert_eq!(
            ours.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        // A different listener than the one answering on 127.0.0.1:<port>:
        // the connection lands elsewhere, so ours accepts nothing.
        let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let other = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let held_port = held.local_addr().unwrap().port();
        assert_eq!(probe_loopback(&other, held_port), LoopbackProbe::Foreign);
        // Nothing listening there at all.
        let closed = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        assert_eq!(probe_loopback(&other, closed), LoopbackProbe::Unreachable);
    }

    #[test]
    fn an_ipv6_address_is_bracketed_in_every_message() {
        let text = ProxyStartError::NonLoopbackWithoutTls {
            bind: ip("2001:db8::7"),
        }
        .to_string();
        assert!(
            text.contains("cannot bind [2001:db8::7] beyond loopback"),
            "{text}"
        );
        let text = ProxyStartError::LoopbackHeldElsewhere {
            bind: ip("::"),
            port: 4,
        }
        .to_string();
        assert!(text.contains("cannot bind [::] on port 4"), "{text}");
        assert!(ProxyStartError::NonLoopbackWithoutTls {
            bind: ip("0.0.0.0")
        }
        .to_string()
        .contains("cannot bind 0.0.0.0 beyond"));
    }

    #[test]
    fn the_open_note_says_what_to_do_about_what_failed() {
        let bind = |kind, reason: &str| ProxyStartError::Bind {
            addr: "[::1]:4693".parse().unwrap(),
            kind,
            reason: reason.to_string(),
        };
        let in_use = start_failure_note(&bind(
            std::io::ErrorKind::AddrInUse,
            "Address already in use",
        ));
        assert!(
            in_use.starts_with("The metering proxy could not listen on [::1]:4693: Address"),
            "{in_use}"
        );
        assert!(
            !in_use.contains("not running: the metering proxy"),
            "{in_use}"
        );
        assert_eq!(
            in_use,
            "The metering proxy could not listen on [::1]:4693: Address already in use. \
             Agents that meter through it cannot start until the address is free or you pass \
             another port with --metering-listen."
        );
        // An address this machine does not have is not "in use".
        let missing = start_failure_note(&bind(
            std::io::ErrorKind::AddrNotAvailable,
            "Cannot assign requested address",
        ));
        assert_eq!(
            missing,
            "The metering proxy could not listen on [::1]:4693: Cannot assign requested \
             address. Agents that meter through it cannot start until you bind an address this \
             machine has (--metering-listen)."
        );
        // Every other error already ends with its own remedy; the note adds
        // only what it means for agents, never a second (or wrong) remedy.
        let held = start_failure_note(&ProxyStartError::LoopbackHeldElsewhere {
            bind: ip("0.0.0.0"),
            port: 9,
        });
        assert_eq!(
            held,
            "The metering proxy cannot bind 0.0.0.0 on port 9: 127.0.0.1:9 is held by another \
             process, so supervised agents' calls would reach it instead of the proxy; free the \
             port or pass another with --metering-listen. Agents that meter through it cannot \
             start until that is fixed."
        );
        let unanswered = start_failure_note(&ProxyStartError::LoopbackUnanswered {
            bind: ip("0.0.0.0"),
            port: 9,
        });
        assert_eq!(
            unanswered,
            "The metering proxy cannot bind 0.0.0.0 on port 9: 127.0.0.1:9 did not answer the \
             start check, so supervised agents could not reach the proxy there; check that this \
             machine's loopback interface is up, or pass another port with --metering-listen. \
             Agents that meter through it cannot start until that is fixed."
        );
        let v6 = start_failure_note(&ProxyStartError::Ipv6OnlyWildcard);
        assert_eq!(
            v6,
            "The metering proxy cannot bind [::]: it takes only IPv6 here, so 127.0.0.1, where \
             supervised agents reach the proxy, does not reach it; bind 0.0.0.0 instead. Agents \
             that meter through it cannot start until that is fixed."
        );
        assert!(!v6.contains("TLS"), "{v6}");
        let tls = start_failure_note(&ProxyStartError::NonLoopbackWithoutTls {
            bind: ip("0.0.0.0"),
        });
        assert_eq!(
            tls,
            "The metering proxy cannot bind 0.0.0.0 beyond loopback without transport \
             encryption: pass --proxy-tls-cert and --proxy-tls-key (PEM files), or bind \
             127.0.0.1. Agents that meter through it cannot start until that is fixed."
        );
        let specific = start_failure_note(&ProxyStartError::BindMissesLoopback {
            bind: ip("192.0.2.7"),
        });
        assert!(!specific.contains("TLS"), "{specific}");
        assert!(
            specific.ends_with("Agents that meter through it cannot start until that is fixed."),
            "{specific}"
        );
    }
}
