//! Integration tests for story-17-2's engine serve seams (the `metering.listen`
//! fixed port + the child-environment allowlist), driven through the PUBLIC
//! [`EngineOptions`] / `Engine::open_with_options` with the REAL `fake_agent`.
//!
//! * Fixed port: an observed instance's injected `base_url` carries the
//!   HOST-pinned port (the dump proof) and the listener answers connects on
//!   it; a host RESTART re-binds the SAME port.
//! * The AI-46 closure: an ADOPTED observed instance gets a LIVE re-bound
//!   listener on the fixed port (no strand, no stop/start) — and an
//!   ephemeral-port open still keeps the story-11-3 strand diagnostic
//!   byte-for-byte.
//! * Env allowlist: under `child_env_allowlist`, a child's environment is
//!   EXACTLY its declared mappings plus the documented OS-baseline floor
//!   (Unix PATH/HOME — process plumbing, not host leakage); the default
//!   open keeps full inheritance byte-identically.
//!
//! The adoption legs simulate an engine crash with the re-exec helper
//! pattern (`adoption.rs`): the "engine 1" work runs in a child process that
//! exits WITHOUT dropping the engine, so the agent survives re-parented to
//! init. Those legs are skipped on the x86_64 Linux CI runner only
//! (`is_linux_ci`), like their `adoption.rs` templates.

use std::io::Write;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hekma_engine::{AdapterRef, Engine, EngineError, EngineOptions};
use tempfile::TempDir;

/// A `Write` adapter delegating into a shared buffer (the diagnostic_sink.rs
/// shape), so the test can read the sink's captured bytes.
#[derive(Clone)]
struct SharedCapture(Arc<Mutex<Vec<u8>>>);

impl Write for SharedCapture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn make_sink(shared: &Arc<Mutex<Vec<u8>>>) -> hekma_engine::DiagnosticSink {
    Arc::new(Mutex::new(Box::new(SharedCapture(Arc::clone(shared)))))
}

fn sink_text(shared: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8(shared.lock().unwrap().clone()).unwrap()
}

/// Claim an OS-ephemeral loopback port and RELEASE it, so a test can pin a
/// port that is free (the standard fixed-port test pick; the bind race
/// window is the usual accepted test-tradeoff).
fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("probe bind");
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    port
}

/// Whether a fixed port currently answers a TCP connect.
fn port_answer(port: u16) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok()
}

/// The observed-instance manifest (the adoption.rs shape): `engine-observed`
/// metering, the `OPENAI_BASE_URL` mapping the engine's injection targets,
/// plus the caller's fake_agent args (the `--dump` vehicle).
fn write_observed_manifest(dir: &Path, kind: &str, args: &[&str]) {
    let bin = hekma_conformance::fake_agent_bin();
    let args_toml = args
        .iter()
        .map(|a| format!("{a:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    let body = format!(
        r#"
contract_version = "1.0.0"

[adapter]
kind = "{kind}"

[lifecycle.start]
exec = {exec:?}
args = [{args_toml}]

[capabilities.pause]
linux = "guaranteed"
macos = "guaranteed"
windows = "best-effort"

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

[metering]
source = "engine-observed"

[config."metering.base_url"]
env = "OPENAI_BASE_URL"
"#,
        exec = bin.to_string_lossy(),
    );
    std::fs::write(dir.join("adapter.toml"), body).unwrap();
}

/// Poll until the dump file exists and contains `needle`; returns its text.
fn poll_dump_for(dump: &Path, needle: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(text) = std::fs::read_to_string(dump) {
            if text.contains(needle) {
                return text;
            }
        }
        assert!(
            Instant::now() < deadline,
            "the agent never wrote its dump at {}: expected {needle:?}; current content: {:?}",
            dump.display(),
            std::fs::read_to_string(dump).unwrap_or_else(|_| "<absent>".to_string())
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether a pid is alive (`kill -0`, zombie-discounted; tasklist on
/// Windows) — NO OS-cfg, the adoption.rs shape.
fn pid_alive(pid: u32) -> bool {
    match hekma_engine::OsId::current() {
        hekma_engine::OsId::Windows => {
            let out = Command::new("tasklist")
                .args(["/FI", &format!("PID eq {pid}"), "/NH"])
                .output();
            match out {
                Ok(o) => String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()),
                Err(_) => false,
            }
        }
        _ => {
            let exists = Command::new("kill")
                .args(["-0", &pid.to_string()])
                .stderr(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            exists && !proc_pid_is_zombie(pid)
        }
    }
}

fn proc_pid_is_zombie(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| {
            stat.rsplit_once(')')
                .map(|(_, rest)| rest.split_whitespace().next() == Some("Z"))
        })
        .unwrap_or(false)
}

fn wait_until_gone(pid: u32, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while pid_alive(pid) {
        assert!(Instant::now() < deadline, "{what} (pid {pid} still alive)");
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Kill a process out-of-band (adoption.rs shape; the agent is a session
/// leader re-parented to init, so init reaps it).
fn kill_pid(pid: u32) {
    match hekma_engine::OsId::current() {
        hekma_engine::OsId::Windows => {
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .status();
        }
        _ => {
            for target in [format!("-{pid}"), pid.to_string()] {
                let _ = Command::new("kill")
                    .args(["-KILL", &target])
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }
    }
}

/// The agent.log path inside an instance's Agent Home.
fn agent_log_path(base: &Path, name: &str) -> PathBuf {
    base.join("agents")
        .join(name)
        .join("logs")
        .join("agent.log")
}

/// Read the pid the fake_agent announced (`ready pid=<n>`) from its log.
fn wait_for_agent_pid(agent_log: &Path) -> u32 {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(contents) = std::fs::read_to_string(agent_log) {
            if let Some(line) = contents.lines().find(|l| l.contains("ready pid=")) {
                if let Some(idx) = line.find("pid=") {
                    if let Ok(pid) = line[idx + 4..].trim().parse::<u32>() {
                        return pid;
                    }
                }
            }
        }
        assert!(Instant::now() < deadline, "agent pid never announced");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Linux AND running under CI (GitHub sets `CI`) — the adoption.rs skip for
/// the re-exec subprocess legs that deadlock on the x86-64 ubuntu runner.
fn is_linux_ci() -> bool {
    hekma_engine::OsId::current() == hekma_engine::OsId::Linux
        && std::env::var_os("CI").is_some()
        && std::env::consts::ARCH == "x86_64"
}

/// Run the "engine 1" re-exec helper (adoption.rs shape): a child process of
/// THIS test binary that opens an engine with the FIXED port, starts the
/// observed instance, and exits WITHOUT dropping the engine (crash
/// semantics — the agent survives).
fn run_engine1_fixed_port(state: &Path, manifest: &Path, port: u16) {
    let exe = std::env::current_exe().expect("test exe");
    let status = Command::new(exe)
        .args(["--exact", "serve_helper_subprocess", "--nocapture"])
        .env("KTESIO_SERVE_HELPER", "observed_fixed_port")
        .env("KTESIO_SERVE_STATE", state)
        .env("KTESIO_SERVE_MANIFEST", manifest)
        .env("KTESIO_SERVE_PORT", port.to_string())
        .env("LLVM_PROFILE_FILE", hekma_conformance::helper_profile_env())
        .status()
        .expect("run serve-1 helper subprocess");
    assert!(
        status.success(),
        "serve-1 helper subprocess failed: {status}"
    );
}

/// The re-exec entry: when `KTESIO_SERVE_HELPER` is unset this is a trivial
/// pass (a normal test in the parent binary). When set: engine 1 opens with
/// the fixed port + the observed instance starts, then the process exits
/// WITHOUT dropping the engine — modelling the crashed host whose observed
/// child survives, pointing at the now-dead fixed port.
#[test]
fn serve_helper_subprocess() {
    let Ok(mode) = std::env::var("KTESIO_SERVE_HELPER") else {
        return; // normal in-process invocation: nothing to do.
    };
    assert!(
        mode == "observed_fixed_port" || mode == "observed_paused",
        "unknown helper mode"
    );
    let state = PathBuf::from(std::env::var("KTESIO_SERVE_STATE").unwrap());
    let manifest = PathBuf::from(std::env::var("KTESIO_SERVE_MANIFEST").unwrap());
    let port: u16 = std::env::var("KTESIO_SERVE_PORT").unwrap().parse().unwrap();
    let engine = Engine::open_with_options(
        Some(state.clone()),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port,
                sticky: true,
                ..Default::default()
            },
            ..EngineOptions::default()
        },
    )
    .expect("engine1 open with the shared proxy on the fixed port");
    let facade = engine.blocking();
    facade
        .register_with_adapter("observed", &AdapterRef::Manifest(manifest))
        .unwrap();
    let upstream = std::env::var("KTESIO_SERVE_UPSTREAM")
        .unwrap_or_else(|_| "http://127.0.0.1:9/".to_string());
    facade
        .set_config("observed", "metering.upstream_base_url", &upstream)
        .unwrap();
    // Story 22-2: an engine-observed agent starts only when Hekma holds its
    // provider key (FR-19); this metering test holds one with custody off.
    std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
    facade
        .set_config(
            "observed",
            "provider.api_key",
            "secret:HEKMA_TEST_PROVIDER_KEY",
        )
        .unwrap();
    facade
        .set_config("observed", "provider.custody", "off")
        .unwrap();
    facade.start("observed").unwrap();
    if mode == "observed_paused" {
        facade.pause("observed").unwrap();
    }
    // Crash: exit without dropping the engine. The child survives (its own
    // session), its injected base_url points at the now-dead port.
    hekma_conformance::exit_helper_subprocess(0);
}

#[test]
fn a_fixed_metering_port_binds_and_injects_that_port() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let dump = state.path().join("observed.dump");
    write_observed_manifest(
        manifest.path(),
        "observedkind",
        &[
            "--linger-ms",
            "600000",
            "--dump",
            &dump.display().to_string(),
        ],
    );
    let port = free_port();
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port,
                sticky: true,
                ..Default::default()
            },
            ..EngineOptions::default()
        },
    )
    .expect("open with the shared proxy on a fixed port");
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            "observed",
            &AdapterRef::Manifest(manifest.path().to_path_buf()),
        )
        .unwrap();
    facade
        .set_config(
            "observed",
            "metering.upstream_base_url",
            "http://127.0.0.1:9/",
        )
        .unwrap();
    // Story 22-2: an engine-observed agent starts only when Hekma holds its
    // provider key (FR-19); this metering test holds one with custody off.
    std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
    facade
        .set_config(
            "observed",
            "provider.api_key",
            "secret:HEKMA_TEST_PROVIDER_KEY",
        )
        .unwrap();
    facade
        .set_config("observed", "provider.custody", "off")
        .unwrap();
    facade.start("observed").unwrap();
    // The proxy answers on the FIXED port, and the engine reports it.
    assert_eq!(engine.metering_proxy().unwrap().port, port);
    // The INJECTED base_url names the fixed port's origin and this Run's
    // route (`<proxy url>/_hekma/runs/<run id>` — the agent-observable seam).
    let text = poll_dump_for(
        &dump,
        &format!("env=OPENAI_BASE_URL=http://127.0.0.1:{port}/_hekma/runs/"),
    );
    assert!(
        text.contains(&format!(
            "env=OPENAI_BASE_URL=http://127.0.0.1:{port}/_hekma/runs/run_"
        )),
        "the injected base_url must carry the pinned port and the Run route: {text}"
    );
    // The proxy ANSWERS on that port (loopback, live accept loop).
    assert!(
        port_answer(port),
        "the fixed-port proxy must accept connects"
    );
    facade
        .stop("observed", Some(Duration::from_secs(5)))
        .unwrap();
}

#[test]
fn a_host_restart_rebinds_the_same_fixed_port() {
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let dump = state.path().join("restart.dump");
    write_observed_manifest(
        manifest.path(),
        "observedkind",
        &[
            "--linger-ms",
            "600000",
            "--dump",
            &dump.display().to_string(),
        ],
    );
    let port = free_port();
    let base = state.path().to_path_buf();
    // Generation 1: start, observe the pinned port, stop, clean exit.
    {
        let engine1 = Engine::open_with_options(
            Some(base.clone()),
            EngineOptions {
                metering_proxy: hekma_engine::MeteringProxyOptions {
                    port,
                    sticky: true,
                    ..Default::default()
                },
                ..EngineOptions::default()
            },
        )
        .unwrap();
        let facade = engine1.blocking();
        facade
            .register_with_adapter(
                "observed",
                &AdapterRef::Manifest(manifest.path().to_path_buf()),
            )
            .unwrap();
        facade
            .set_config(
                "observed",
                "metering.upstream_base_url",
                "http://127.0.0.1:9/",
            )
            .unwrap();
        // Story 22-2: an engine-observed agent starts only when Hekma holds its
        // provider key (FR-19); this metering test holds one with custody off.
        std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
        facade
            .set_config(
                "observed",
                "provider.api_key",
                "secret:HEKMA_TEST_PROVIDER_KEY",
            )
            .unwrap();
        facade
            .set_config("observed", "provider.custody", "off")
            .unwrap();
        facade.start("observed").unwrap();
        poll_dump_for(
            &dump,
            &format!("env=OPENAI_BASE_URL=http://127.0.0.1:{port}/_hekma/runs/"),
        );
        facade
            .stop("observed", Some(Duration::from_secs(5)))
            .unwrap();
        // engine1 dropped here: its proxy released the port.
    }
    assert!(
        !port_answer(port),
        "generation 1's proxy must be gone before the restart"
    );
    // Generation 2 (the host restart): the sticky port re-binds and injects.
    // (The dump is removed so gen 2's own write is what the poll sees.)
    std::fs::remove_file(&dump).ok();
    let engine2 = Engine::open_with_options(
        Some(base),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port,
                sticky: true,
                ..Default::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let facade = engine2.blocking();
    facade.start("observed").unwrap();
    poll_dump_for(
        &dump,
        &format!("env=OPENAI_BASE_URL=http://127.0.0.1:{port}/_hekma/runs/"),
    );
    assert!(
        port_answer(port),
        "the restarted host's proxy must answer the SAME port"
    );
    facade
        .stop("observed", Some(Duration::from_secs(5)))
        .unwrap();
}

#[test]
fn an_adopted_observed_instance_is_rebound_live_on_the_fixed_port() {
    if is_linux_ci() {
        // The re-exec legs deadlock on the x86-64 ubuntu runner only (#109).
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let dump = state.path().join("adopted.dump");
    write_observed_manifest(
        manifest.path(),
        "observedkind",
        &[
            "--linger-ms",
            "600000",
            "--dump",
            &dump.display().to_string(),
        ],
    );
    let port = free_port();
    // Engine 1 (the subprocess): opens with the fixed port, starts the
    // observed agent, exits WITHOUT dropping — the agent survives pointing
    // at the now-dead port.
    run_engine1_fixed_port(state.path(), manifest.path(), port);
    // The agent dumped its base_url BEFORE the crash: the pinned port.
    let text = poll_dump_for(
        &dump,
        &format!("env=OPENAI_BASE_URL=http://127.0.0.1:{port}"),
    );
    assert!(text.contains("env=OPENAI_BASE_URL="));
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "observed"));
    // The NFR-1 crash-survival vehicle is Unix-only: on Windows the engine's
    // Job-Object kill-on-close takes the observed child the moment engine1's
    // process exits (the documented no-orphan guarantee — adoption.rs's
    // Windows-gated NFR-1 proofs and its Windows-positive mirror), so the
    // live-orphan window this test drives cannot exist there. Pin the
    // documented Windows outcome (no leaked child) and stop; the OS-uniform
    // half of the fixed-port re-bind proof is pinned in-process by the
    // restart sibling (`a_host_restart_rebinds_the_same_fixed_port`), and
    // this crash-shaped adoption leg runs where an orphan can survive.
    // Runtime branch per the boundary gate's data-driven OS rule.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        wait_until_gone(
            pid,
            "NFR-1: the crashed engine1 must not leak the observed child on Windows",
        );
        return;
    }
    assert!(pid_alive(pid), "the orphan survived the crash");
    assert!(
        !port_answer(port),
        "between the engines, the fixed port is dead (the strand window)"
    );
    // Engine 2 (the restarting HOST): opens with the SAME fixed port + a
    // sink — the proxy re-binds the port, and the adopted agent's Run route
    // (its base URL survived the crash) answers on it again.
    let shared = Arc::new(Mutex::new(Vec::new()));
    let engine2 = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port,
                sticky: true,
                ..Default::default()
            },
            diagnostics: Some(make_sink(&shared)),
            ..EngineOptions::default()
        },
    )
    .expect("engine2 open (the restarting host)");
    assert_eq!(
        engine2.metering_proxy().unwrap().port,
        port,
        "the restarted host's proxy binds the SAME port"
    );
    let facade = engine2.blocking();
    let notes = sink_text(&shared);
    assert!(
        !notes.contains("this engine runs no metering proxy"),
        "a running proxy must not strand-warn:\n{notes}"
    );
    // The proxy ANSWERS again — the adopted agent's traffic can flow (its
    // base URL names the Run route on this port, which the snapshot still
    // resolves).
    assert!(port_answer(port), "the re-bound proxy must accept connects");
    // Cleanup: stop the adopted agent (the host's drain would).
    facade
        .stop("observed", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "the adopted agent must be gone after the stop");
}

#[test]
fn a_default_open_runs_the_proxy_on_an_os_picked_port() {
    // Story 23-1: the default open (an embedder's shape) runs the shared
    // proxy on an OS-picked port — the sticky per-state-dir port is the
    // Service Host's posture, and an engine that never recorded one never
    // pretends to (no recorded-port read, no strand text from the old
    // per-instance listener world).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_observed_manifest(manifest.path(), "observedkind", &["--linger-ms", "600000"]);
    let port = free_port();
    run_engine1_fixed_port(state.path(), manifest.path(), port);
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "observed"));
    // The NFR-1 crash-survival vehicle is Unix-only: on Windows the engine's
    // Job-Object kill-on-close takes the observed child the moment engine1's
    // process exits (the documented no-orphan guarantee), so pin the
    // documented Windows outcome (no leaked child) and stop.
    // Runtime branch per the boundary gate's data-driven OS rule.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        wait_until_gone(
            pid,
            "NFR-1: the crashed engine1 must not leak the observed child on Windows",
        );
        return;
    }
    let shared = Arc::new(Mutex::new(Vec::new()));
    // The DEFAULT open: the proxy runs, ephemeral and unrecorded. Held for
    // the test's duration (the host-like shape: the engine stays open).
    let engine2 = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            diagnostics: Some(make_sink(&shared)),
            ..EngineOptions::default()
        },
    )
    .expect("default open");
    let info = engine2
        .metering_proxy()
        .expect("the default open runs the metering proxy");
    assert!(
        info.url.starts_with("http://127.0.0.1:"),
        "the proxy binds loopback: {info:?}"
    );
    assert_ne!(info.port, 0, "the OS picked a real port");
    assert!(
        port_answer(info.port),
        "the default proxy must accept connects"
    );
    let notes = sink_text(&shared);
    assert!(
        !notes.contains("stranded observed listener"),
        "the old per-instance listener strand note is gone:\n{notes}"
    );
    // Cleanup: kill the orphaned agent (this engine adopted it under a
    // proxy on another port; a stop would work too).
    let facade = engine2.blocking();
    let _ = facade.stop("observed", Some(Duration::from_secs(5)));
    kill_pid(pid);
    wait_until_gone(pid, "the orphaned agent must be cleaned up");
}

#[test]
fn serve_mode_children_inherit_only_their_declared_environment() {
    // The Host allowlist: the child's env is EXACTLY the declared mappings
    // PLUS the documented OS-baseline FLOOR (review finding 7 — Unix:
    // PATH/HOME, the minimal plumbing a child needs to start and resolve
    // programs; see docs/commands.md). Everything ELSE ambient — CI
    // variables, shell exports — still never passes.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let dump = state.path().join("allowlist.dump");
    write_observed_manifest(
        manifest.path(),
        "allowlistkind",
        &[
            "--linger-ms",
            "600000",
            "--dump",
            &dump.display().to_string(),
        ],
    );
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            child_env_allowlist: true,
            ..EngineOptions::default()
        },
    )
    .unwrap();
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            "allowlist",
            &AdapterRef::Manifest(manifest.path().to_path_buf()),
        )
        .unwrap();
    facade
        .set_config(
            "allowlist",
            "metering.upstream_base_url",
            "http://127.0.0.1:9/",
        )
        .unwrap();
    // Story 22-2: an engine-observed agent starts only when Hekma holds its
    // provider key (FR-19); this metering test holds one with custody off.
    std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
    facade
        .set_config(
            "allowlist",
            "provider.api_key",
            "secret:HEKMA_TEST_PROVIDER_KEY",
        )
        .unwrap();
    facade
        .set_config("allowlist", "provider.custody", "off")
        .unwrap();
    facade.start("allowlist").unwrap();
    // The DECLARED mapping arrived (the engine's injection survived the
    // clear — the value's PORT is the ephemeral pick here, so needle on the
    // prefix).
    let text = poll_dump_for(&dump, "env=OPENAI_BASE_URL=http://127.0.0.1:");
    // The FLOOR arrived: the child can resolve programs and find its home.
    // The floor is the OS-documented baseline (docs/commands.md): Unix keeps
    // PATH+HOME (both set in every dev/CI shell this leg runs in); Windows
    // keeps the CRT plumbing set (SystemRoot/SystemDrive/ComSpec/TEMP/TMP/
    // PATH), where env NAMES are case-insensitive and arrive in the ambient
    // spelling — so the keys are matched case-insensitively against the
    // dump's env lines rather than by exact substring.
    if std::env::consts::OS == "windows" {
        let dumped_keys: Vec<String> = text
            .lines()
            .filter_map(|line| line.strip_prefix("env="))
            .map(|rest| rest.split('=').next().unwrap_or("").to_ascii_uppercase())
            .collect();
        for floor in [
            "SYSTEMROOT",
            "SYSTEMDRIVE",
            "COMSPEC",
            "TEMP",
            "TMP",
            "PATH",
        ] {
            assert!(
                dumped_keys.iter().any(|k| k == floor),
                "the Windows floor must keep {floor} for the child (review finding 7); full dump:\n{text}"
            );
        }
    } else {
        for floor in ["env=PATH=", "env=HOME="] {
            assert!(
                text.contains(floor),
                "the floor must keep {floor} for the child (review finding 7); full dump:\n{text}"
            );
        }
    }
    // And NOTHING ELSE ambient did: no common CI/shell variables.
    for ambient in ["env=CI=", "env=CARGO=", "env=RUSTUP_HOME="] {
        assert!(
            !text.contains(ambient),
            "the allowlisted child must NOT see {ambient}; full dump:\n{text}"
        );
    }
    facade
        .stop("allowlist", Some(Duration::from_secs(5)))
        .unwrap();
}

#[test]
fn plain_open_children_inherit_the_environment_unchanged() {
    // The DEFAULT open (allowlist off) is byte-identical to every pre-17-2
    // release: the child sees the full inherited environment PLUS the
    // declared mapping.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let dump = state.path().join("inherit.dump");
    write_observed_manifest(
        manifest.path(),
        "inheritkind",
        &[
            "--linger-ms",
            "600000",
            "--dump",
            &dump.display().to_string(),
        ],
    );
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            "inherit",
            &AdapterRef::Manifest(manifest.path().to_path_buf()),
        )
        .unwrap();
    facade
        .set_config(
            "inherit",
            "metering.upstream_base_url",
            "http://127.0.0.1:9/",
        )
        .unwrap();
    // Story 22-2: an engine-observed agent starts only when Hekma holds its
    // provider key (FR-19); this metering test holds one with custody off.
    std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
    facade
        .set_config(
            "inherit",
            "provider.api_key",
            "secret:HEKMA_TEST_PROVIDER_KEY",
        )
        .unwrap();
    facade
        .set_config("inherit", "provider.custody", "off")
        .unwrap();
    facade.start("inherit").unwrap();
    let text = poll_dump_for(&dump, "env=OPENAI_BASE_URL=http://127.0.0.1:");
    assert!(
        text.contains("env=PATH="),
        "the default (inherit) child must still see PATH:\n{text}"
    );
    facade
        .stop("inherit", Some(Duration::from_secs(5)))
        .unwrap();
}

#[test]
fn a_pinned_port_already_held_refuses_the_start_naming_the_port() {
    // Review finding 12's supervisor-path pin: an engine-observed START
    // whose fixed port is ALREADY HELD by another process refuses with the
    // typed `ObservedMetering` error NAMING the port — never a silent hop
    // to an ephemeral substitute. (The raw `start_on_port` seam has its own
    // listener-level test; THIS one drives the full supervisor start path,
    // so a plausible ephemeral-fallback mutation ships red here.) The
    // refusal fires BEFORE any side effect — no spawn, no transition.
    let held = free_port();
    let _holder = std::net::TcpListener::bind(("127.0.0.1", held)).unwrap();
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_observed_manifest(manifest.path(), "collisionkind", &["--linger-ms", "600000"]);
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port: held,
                sticky: true,
                ..Default::default()
            },
            ..EngineOptions::default()
        },
    )
    .unwrap();
    // The engine OPENS (the Control API keeps serving) and says WHY the
    // proxy is not running — never a silent port hop.
    assert!(
        engine.metering_proxy().is_none(),
        "the port is held; no proxy"
    );
    let why = engine
        .metering_proxy_error()
        .expect("the bind failure is surfaced");
    assert!(
        why.contains(&held.to_string()),
        "the surfaced reason must NAME the held port {held}: {why}"
    );
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            "collision",
            &AdapterRef::Manifest(manifest.path().to_path_buf()),
        )
        .unwrap();
    facade
        .set_config(
            "collision",
            "metering.upstream_base_url",
            "http://127.0.0.1:9/",
        )
        .unwrap();
    // Story 22-2: an engine-observed agent starts only when Hekma holds its
    // provider key (FR-19); this metering test holds one with custody off.
    std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
    facade
        .set_config(
            "collision",
            "provider.api_key",
            "secret:HEKMA_TEST_PROVIDER_KEY",
        )
        .unwrap();
    facade
        .set_config("collision", "provider.custody", "off")
        .unwrap();
    let err = facade.start("collision").unwrap_err();
    match &err {
        EngineError::ObservedMetering { name, detail } => {
            assert_eq!(name, "collision");
            assert!(
                detail.contains("metering proxy is not running"),
                "the start refusal names the proxy and the remediation: {detail}"
            );
        }
        other => panic!("the collision must be the typed ObservedMetering error, got: {other:?}"),
    }
    // No silent hop: the held port still answers only for the HOLDER (the
    // engine never bound anything new there), and no child was spawned for
    // the refused start (the instance never left its pre-start state's
    // process-less posture — nothing to clean up).
    drop(_holder);
}

#[test]
fn both_backend_sources_carry_the_env_clear_guard() {
    // The Windows-leg compile pin, per the 11-5 pattern: BOTH backend spawn
    // implementations branch on `inherit_env` with `env_clear` (the
    // clear-then-apply contract) and keep the OS-baseline FLOOR (review
    // finding 7) between the clear and the apply; a pure source scan — no
    // OS-cfg, no Windows build needed in this suite.
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    // The floor-loop predicate differs per backend: Unix env names are
    // case-SENSITIVE (exact `contains`), Windows names are case-INSENSITIVE
    // and arrive in the ambient spelling (the CI runner may re-case the
    // system variables), so that backend matches its floor keys with
    // `eq_ignore_ascii_case` — observed live on windows-latest where an
    // exact-match floor silently dropped SystemRoot/SystemDrive/ComSpec.
    let floors: [(&str, &[&str], &str); 2] = [
        (
            "backends/unix/mod.rs",
            &["\"PATH\"", "\"HOME\""],
            "ENV_FLOOR.contains(&k)",
        ),
        (
            "backends/windows/mod.rs",
            &[
                "\"SystemRoot\"",
                "\"SystemDrive\"",
                "\"ComSpec\"",
                "\"TEMP\"",
                "\"TMP\"",
                "\"PATH\"",
            ],
            "ENV_FLOOR.iter().any(|f| k.eq_ignore_ascii_case(f))",
        ),
    ];
    for (backend_rel, floor_keys, floor_predicate) in floors {
        let backend = src.join(backend_rel);
        let source = std::fs::read_to_string(&backend)
            .unwrap_or_else(|err| panic!("read {}: {err}", backend.display()));
        assert!(
            source.contains("if !spec.inherit_env {"),
            "{} must branch on inherit_env",
            backend.display()
        );
        assert!(
            source.contains("command.env_clear();"),
            "{} must clear the environment when inheritance is off",
            backend.display()
        );
        // The FLOOR (review finding 7): every documented OS-baseline key is
        // named in THIS backend's floor const — the minimal plumbing a
        // child keeps beyond its declared mappings. Pinned per source so a
        // backend silently dropping a floor key (e.g. a Windows cleanup
        // removing ComSpec) ships red here, on every OS.
        for key in floor_keys {
            assert!(
                source.contains(key),
                "{} must name its floor key {key} (review finding 7)",
                backend.display()
            );
        }
        // The floor loop sits between the clear and the declared-apply loop
        // (clear → floor → apply, never apply-then-clear which would drop
        // the declared mappings or lose the floor).
        let clear = source.find("command.env_clear();").expect("clear position");
        let floor = source.find(floor_predicate).expect("floor position");
        let apply = source
            .find("for (key, value) in &spec.env {")
            .expect("apply position");
        assert!(
            clear < floor && floor < apply,
            "{} must order clear → floor → apply",
            backend.display()
        );
    }
}

/// A paused agent's calls are parked from the first one the next host
/// serves: its pause is stored with its Run.
// Cites int-n2jn9c#ac2
#[test]
fn an_adopted_paused_agents_calls_are_parked_from_the_first_request() {
    // The crash-shaped adoption runs where an orphan survives (see
    // `an_adopted_observed_instance_is_rebound_live_on_the_fixed_port`).
    if is_linux_ci() || hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_observed_manifest(manifest.path(), "observedkind", &["--linger-ms", "600000"]);
    // A best-effort pause: the process keeps running, so only the proxy
    // stands between it and the provider.
    let path = manifest.path().join("adapter.toml");
    let body = std::fs::read_to_string(&path)
        .unwrap()
        .replace("= \"guaranteed\"\nmacos", "= \"best-effort\"\nmacos")
        .replace(
            "macos = \"guaranteed\"\nwindows = \"best-effort\"",
            "macos = \"best-effort\"\nwindows = \"best-effort\"",
        );
    std::fs::write(&path, body).unwrap();

    // The upstream: it counts what reaches it.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let upstream = format!("http://{}/", listener.local_addr().unwrap());
    let reached = Arc::new(Mutex::new(0usize));
    let count = Arc::clone(&reached);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            *count.lock().unwrap() += 1;
            let mut chunk = [0u8; 4096];
            let _ = std::io::Read::read(&mut stream, &mut chunk);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                  content-length: 2\r\nconnection: close\r\n\r\n{}",
            );
        }
    });

    let port = free_port();
    let exe = std::env::current_exe().expect("test exe");
    let status = Command::new(exe)
        .args(["--exact", "serve_helper_subprocess", "--nocapture"])
        .env("KTESIO_SERVE_HELPER", "observed_paused")
        .env("KTESIO_SERVE_STATE", state.path())
        .env("KTESIO_SERVE_MANIFEST", manifest.path())
        .env("KTESIO_SERVE_PORT", port.to_string())
        .env("KTESIO_SERVE_UPSTREAM", &upstream)
        .env("LLVM_PROFILE_FILE", hekma_conformance::helper_profile_env())
        .status()
        .expect("run serve-1 helper subprocess");
    assert!(status.success(), "{status}");
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "observed"));
    assert!(pid_alive(pid), "the orphan survived the crash");

    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port,
                sticky: true,
                ..Default::default()
            },
            ..EngineOptions::default()
        },
    )
    .expect("engine2 open (the restarting host)");
    let facade = engine.blocking();
    let owner = || {
        facade
            .list_runs(hekma_engine::ListRunsQuery {
                view: hekma_engine::ListingView::All,
                limit: 0,
                ..Default::default()
            })
            .unwrap()
            .items
            .into_iter()
            .find(|run| run.record.process_owner && run.record.status.as_str() != "ended")
            .expect("the adopted agent's Run")
    };
    let run_id = owner().record.run_id.as_str().to_string();
    assert_eq!(owner().record.status.as_str(), "held");
    // The very first call this host serves.
    let mut call = TcpStream::connect(("127.0.0.1", port)).unwrap();
    call.write_all(
        format!(
            "POST /_hekma/runs/{run_id}/chat HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\n\
             content-type: application/json\r\ncontent-length: 2\r\n\
             connection: close\r\n\r\n{{}}"
        )
        .as_bytes(),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while owner().held_calls != 1 {
        assert!(Instant::now() < deadline, "the call was never parked");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(*reached.lock().unwrap(), 0, "nothing reached the upstream");
    facade.resume("observed").unwrap();
    call.set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut answer = String::new();
    let _ = std::io::Read::read_to_string(&mut call, &mut answer);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert_eq!(*reached.lock().unwrap(), 1);
    facade
        .stop("observed", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "the adopted agent must be gone after the stop");
}

/// A running agent adopted with a `pause` latched on its Run says its calls
/// are parked, and the way out.
// Cites int-n2jn9c#ac6
#[test]
fn adopting_a_running_agent_whose_calls_a_budget_pause_parks_says_so() {
    if is_linux_ci() || hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_observed_manifest(manifest.path(), "observedkind", &["--linger-ms", "600000"]);
    let port = free_port();
    run_engine1_fixed_port(state.path(), manifest.path(), port);
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "observed"));
    // The host died between recording the breach and pausing the agent.
    rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .execute_batch(
            "INSERT INTO run_latches (run_id, dimension, scope, action, latched_at) \
             SELECT run_id, 'tokens', 'per-run', 'pause', 't' FROM runs WHERE process_owner = 1;",
        )
        .unwrap();
    let shared = Arc::new(Mutex::new(Vec::new()));
    let engine = Engine::open_with_options(
        Some(state.path().to_path_buf()),
        EngineOptions {
            metering_proxy: hekma_engine::MeteringProxyOptions {
                port,
                sticky: true,
                ..Default::default()
            },
            diagnostics: Some(make_sink(&shared)),
            ..EngineOptions::default()
        },
    )
    .expect("engine2 open");
    let notes = sink_text(&shared);
    assert!(
        notes.contains("calls are parked")
            && notes.contains("hekma budget set observed")
            && notes.contains("pause it and resume it"),
        "{notes}"
    );
    engine
        .blocking()
        .stop("observed", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "the adopted agent must be gone after the stop");
}
