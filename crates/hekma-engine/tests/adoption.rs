//! Integration tests for story-1.6 orphan adoption + the engine-kill guarantee
//! (AC-B / AC7 / AC8, NFR-1), plus the folded-in AI-7 (resume-from-paused
//! survives restart) and AI-8 (honest adoption) action items, driven through the
//! PUBLIC async [`Engine`] (spine AD-2/AD-13) with the REAL `fake_agent`.
//!
//! ## Faithfully simulating an ENGINE CRASH
//!
//! The load-bearing NFR-1 proof requires an agent process that OUTLIVES a crashed
//! engine. A `kill -9` of the engine runs no destructors, so its supervised
//! handles never fire their kill-on-drop and the agent (spawned into its own
//! session via the backend's `setsid`) keeps running. We model this precisely by
//! doing the "engine 1" work in a SEPARATE child process (a re-exec of this test
//! binary via the `adoption_helper_subprocess` entry) that starts the agent and
//! then `std::process::exit`s WITHOUT dropping the engine — so (a) no handle Drop
//! runs (the agent survives) and (b) the agent RE-PARENTS to init, which reaps it
//! when it eventually dies (no lingering zombie in the test process, so liveness
//! probes are accurate). The parent test then opens a NEW engine over the SAME
//! state dir and asserts adoption / honest reconcile.

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hekma_engine::{
    AdapterRef, DiagnosticSink, Engine, FleetEntry, LifecycleState, RemoveDisposition,
    RestartPolicy, Supervision,
};
use rusqlite::OptionalExtension;
use tempfile::TempDir;

/// Write a manifest whose `[lifecycle.start]` exec is `fake_agent` + `args`.
fn write_fake_manifest(dir: &Path, kind: &str, args: &[&str]) {
    // Shared fixture builder (test-support consolidation, 2026-09-22): the
    // exact pre-consolidation local shape (pause + interaction guaranteed).
    hekma_conformance::test_support::ManifestFixture::new(kind, args)
        .guaranteed_on_all_oses("pause")
        .guaranteed_on_all_oses("interaction")
        .write(dir);
}

/// The engine-observed variant of [`write_fake_manifest`] (the
/// `observed_metering.rs` shape, copied here as this file's ONE additional
/// manifest writer — the deferred-work-noted duplication is not grown further):
/// `[metering] source = "engine-observed"` plus the `[config."metering.base_url"]
/// env = "OPENAI_BASE_URL"` mapping the engine's loopback injection targets.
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

/// Whether a pid is alive. NO OS-cfg here (the gate allowlists only `backends/`);
/// branch on the runtime OS id and shell out (`kill -0` / `tasklist`).
///
/// A ZOMBIE (defunct) child still answers `kill -0` — it holds its pid until
/// reaped — so without a reaping PID1 (e.g. a bare CI container) a just-killed
/// process reads as alive and the "process gone" assertions false-fail. After
/// `kill -0` succeeds, discount a process whose `/proc/<pid>/stat` state is `Z`.
/// Reading /proc needs no OS-cfg: the path is absent off Linux, so the check
/// no-ops there (those callers run under a reaping init/launchd), preserving the
/// plain `kill -0` semantics.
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
                // Silence the "No such process" stderr once the pid is gone — the
                // exit status is what we read.
                .stderr(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            exists && !proc_pid_is_zombie(pid)
        }
    }
}

/// Whether `/proc/<pid>/stat` reports process state `Z` (zombie). No OS-cfg (the
/// gate allowlists only `backends/`): the read simply fails on non-Linux, so
/// this returns `false` there and [`pid_alive`] keeps its `kill -0` semantics.
fn proc_pid_is_zombie(pid: u32) -> bool {
    // /proc/<pid>/stat is "pid (comm) state ...". `comm` may contain spaces or
    // ')', so the state code is the first token AFTER the final ')'.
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

/// Kill a process (and its session group) out-of-band, to fabricate a
/// "process gone" orphan. The agent is a session leader (setsid → pgid == pid),
/// and after the engine-1 subprocess exits it has re-parented to init, so a kill
/// → init reaps it (no lingering zombie). NO OS-cfg here (the gate allowlists
/// only `backends/`); branch on the runtime OS id and shell out.
fn kill_pid(pid: u32) {
    match hekma_engine::OsId::current() {
        hekma_engine::OsId::Windows => {
            let _ = Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .status();
        }
        _ => {
            // Kill the whole process group, then the bare pid as a fallback.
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

/// Read the pid the fake_agent announced (`ready pid=<n>`) from its agent.log.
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

/// Run "engine 1" in a SEPARATE child process (a re-exec of this test binary via
/// the `adoption_helper_subprocess` entry) with the given mode + state/manifest
/// dirs. The child starts the agent(s) and `exit`s WITHOUT dropping the engine
/// (crash semantics). Blocks until the child exits, then returns.
fn run_engine1(mode: &str, state: &Path, manifest: &Path) {
    let exe = std::env::current_exe().expect("test exe");
    let status = Command::new(exe)
        .args(["--exact", "adoption_helper_subprocess", "--nocapture"])
        .env("KTESIO_ADOPTION_HELPER", mode)
        .env("KTESIO_ADOPTION_STATE", state)
        .env("KTESIO_ADOPTION_MANIFEST", manifest)
        .env("LLVM_PROFILE_FILE", hekma_conformance::helper_profile_env())
        .status()
        .expect("run engine-1 helper subprocess");
    assert!(
        status.success(),
        "engine-1 helper subprocess failed: {status}"
    );
}

/// Linux AND running under CI (GitHub sets `CI`). Used to skip the heavy
/// process-spawning adoption tests that deadlock on the x86-64 ubuntu runner
/// only (#109 — arm64 Linux was never affected), while still running them
/// locally (Linux dev), on macOS/Windows, and on any arm64 Linux CI leg.
fn is_linux_ci() -> bool {
    hekma_engine::OsId::current() == hekma_engine::OsId::Linux
        && std::env::var_os("CI").is_some()
        && std::env::consts::ARCH == "x86_64"
}

/// The re-exec entry for the "engine 1" work (see module docs). When
/// `KTESIO_ADOPTION_HELPER` is unset this is a trivial pass (it runs as a normal
/// test in the parent binary too). When set, it performs the mode's engine-1 work
/// and `std::process::exit`s WITHOUT dropping the engine — modelling a crash.
#[test]
fn adoption_helper_subprocess() {
    let Ok(mode) = std::env::var("KTESIO_ADOPTION_HELPER") else {
        return; // normal in-process invocation: nothing to do.
    };
    let state = PathBuf::from(std::env::var("KTESIO_ADOPTION_STATE").unwrap());
    let manifest = PathBuf::from(std::env::var("KTESIO_ADOPTION_MANIFEST").unwrap());

    let engine = Engine::open(Some(state.clone())).expect("engine1 open");
    let facade = engine.blocking();

    match mode.as_str() {
        // Start `survivor` (stays alive) + `ghost` (we make it exit). The engine
        // then "crashes" (exit without drop): survivor's process survives &
        // re-parents to init; ghost's process is made to exit so the new engine
        // sees a `running` row whose process is GONE.
        "survivor_and_ghost" => {
            facade
                .register_with_adapter("survivor", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start("survivor").unwrap();
            // `ghost`: an instance whose process exits shortly, leaving a stale
            // `running` row. It lingers LONG (like the survivor) so it reliably
            // survives start's readiness window + the crash; the PARENT test then
            // KILLS it (after it re-parents to init, so init reaps it — no
            // zombie), fabricating the "process gone, record present" orphan.
            let ghost_manifest = manifest.join("ghost");
            std::fs::create_dir_all(&ghost_manifest).unwrap();
            write_fake_manifest(&ghost_manifest, "ghostkind", &["--linger-ms", "600000"]);
            facade
                .register_with_adapter("ghost", &AdapterRef::Manifest(ghost_manifest))
                .unwrap();
            facade.start("ghost").unwrap();
            // Crash: exit without dropping the engine. Both survive; the parent
            // test kills `ghost` explicitly to make it a gone-process orphan.
            hekma_conformance::exit_helper_subprocess(0);
        }
        // Start `phantom` (long linger, reliably alive); after the crash the
        // PARENT test kills it, so the new engine finds a `running` row whose
        // process is gone (AI-8).
        "phantom" => {
            facade
                .register_with_adapter("phantom", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start("phantom").unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // Start `nap`, pause it, then crash (exit without drop). The paused
        // process survives (on Unix it is SIGSTOP'd — still a live, stopped
        // process; the new engine must adopt it and a resume must wake it).
        "paused_survivor" => {
            facade
                .register_with_adapter("nap", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start("nap").unwrap();
            facade.pause("nap").unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // 18-4 review round 1 (B1): start `coop`, pause it COOPERATIVELY (the
        // declared pause command runs to a zero exit — NO OS suspension
        // exists), then crash. The next engine adopts a live, UNSUSPENDED
        // process with a `paused` row; its stop ladder must SKIP the OS
        // resume signal (there is no suspension to undo) and say so.
        "coop_paused_survivor" => {
            facade
                .register_with_adapter("coop", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start("coop").unwrap();
            facade.pause("coop").unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // AI-13: start `mortal` under a `never` Restart Policy, then crash. The
        // parent adopts the live process and later kills it — the reaper's crash
        // cause must record the UNAVAILABLE exit code (an adopted process is not
        // the engine's child), and `never` keeps the `failed` state from being
        // auto-restarted mid-assertion.
        "never_survivor" => {
            facade
                .register_with_adapter("mortal", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade
                .set_restart_policy("mortal", RestartPolicy::Never)
                .unwrap();
            facade.start("mortal").unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // AI-44: start `budgeted` under a cumulative token ceiling the emitted
        // usage ALREADY crosses, wait until at least one event is durably
        // committed, then crash. The next engine must re-evaluate budgets right
        // after ADOPTION (the crash-gap): the breach fires at startup and the
        // breach action lands — the instance does not keep running unconstrained
        // just because no NEW usage event arrives.
        // AI-44 (loop 1): the PAUSED-row variant — same budget + usage setup,
        // then PAUSE the agent before the crash, so the next engine adopts a
        // live SUSPENDED process whose row is already `paused` and whose
        // committed usage already crosses the ceiling. The adoption-time
        // re-evaluation must record the breach while the row STAYS `paused`
        // (no strand, no fake transition, no further usage from a suspended
        // agent).
        "budgeted_paused_survivor" => {
            facade
                .register_with_adapter("napbud", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            // One emitted event is 10 in + 20 out = 30 tokens; a cumulative
            // ceiling of 15 is crossed by the very first event.
            facade
                .set_config("napbud", "budget.tokens.cumulative", "15")
                .unwrap();
            facade
                .set_config("napbud", "budget.breach_action", "pause")
                .unwrap();
            facade.start("napbud").unwrap();
            let db = state.join("state.db");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let count: i64 = rusqlite::Connection::open(&db)
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT COUNT(*) FROM usage_events e \
                             JOIN agent_instances i ON i.id = e.instance_id \
                             WHERE i.name = 'napbud'",
                            [],
                            |r| r.get(0),
                        )
                    })
                    .unwrap_or(0);
                if count >= 1 {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "usage never committed before the crash"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            // The FIRST committed event already crosses the ceiling, so the
            // breach action (default pause) lands by itself — wait for the
            // committed paused state (deterministic, not a sleep), then crash.
            loop {
                let st = facade.instance_status("napbud").unwrap().instance.state;
                if st == LifecycleState::Paused {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "the breach pause never landed before the crash (state: {st})"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            hekma_conformance::exit_helper_subprocess(0);
        }
        "budgeted_survivor" => {
            facade
                .register_with_adapter("budgeted", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            // One emitted event is 10 input + 20 output = 30 tokens, so a
            // cumulative ceiling of 15 is crossed by the very first event.
            facade
                .set_config("budgeted", "budget.tokens.cumulative", "15")
                .unwrap();
            facade
                .set_config("budgeted", "budget.breach_action", "pause")
                .unwrap();
            facade.start("budgeted").unwrap();
            // Deterministic (committed state, not a sleep): wait for ≥1 ledger
            // row BEFORE the "crash", so the ledger the next engine reads
            // provably carries over-ceiling usage.
            let db = state.join("state.db");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let count: i64 = rusqlite::Connection::open(&db)
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT COUNT(*) FROM usage_events e \
                             JOIN agent_instances i ON i.id = e.instance_id \
                             WHERE i.name = 'budgeted'",
                            [],
                            |r| r.get(0),
                        )
                    })
                    .unwrap_or(0);
                if count >= 1 {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "usage never committed before the crash"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            // Deterministic premise for the parent's two-run breach assertion:
            // engine 1's OWN breach (record + pause) must land BEFORE the crash
            // — otherwise a fast exit could race the pause and the parent would
            // see only the adoption-run breach.
            loop {
                let st = facade.instance_status("budgeted").unwrap().instance.state;
                if st == LifecycleState::Paused {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "engine-1's breach pause never landed before the crash (state: {st})"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            hekma_conformance::exit_helper_subprocess(0);
        }
        // AI-44 (loop 2): the WARN breach-action variant — the same budget +
        // usage setup as `budgeted_survivor`, but `budget.breach_action = "warn"`,
        // so engine 1's OWN enforcement records the breach WITHOUT transitioning
        // (the row stays `running`). The crash leaves a live RUNNING over-budget
        // agent; the next engine's adoption-time re-evaluation must ALSO
        // warn-and-record — the action comes from the CONFIG, not from the
        // breach — never a pause.
        "budgeted_warn_survivor" => {
            facade
                .register_with_adapter("budgeted", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            // One emitted event is 10 input + 20 output = 30 tokens, so a
            // cumulative ceiling of 15 is crossed by the very first event.
            facade
                .set_config("budgeted", "budget.tokens.cumulative", "15")
                .unwrap();
            facade
                .set_config("budgeted", "budget.breach_action", "warn")
                .unwrap();
            facade.start("budgeted").unwrap();
            // Deterministic (committed state, not a sleep): wait for ≥1 ledger
            // row AND engine-1's OWN warn breach BEFORE the "crash", so the
            // parent's two-run breach assertion provably spans both engines.
            let db = state.join("state.db");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let count: i64 = rusqlite::Connection::open(&db)
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT COUNT(*) FROM usage_events e \
                             JOIN agent_instances i ON i.id = e.instance_id \
                             WHERE i.name = 'budgeted'",
                            [],
                            |r| r.get(0),
                        )
                    })
                    .unwrap_or(0);
                if count >= 1 {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "usage never committed before the crash"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            loop {
                let breaches = facade.budget_breach_events("budgeted").unwrap();
                if !breaches.is_empty() {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "engine-1's warn breach never landed before the crash"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            hekma_conformance::exit_helper_subprocess(0);
        }
        // AI-46: start `obssurv` as an ENGINE-OBSERVED instance (its
        // injected `base_url` is the shared proxy's Run route), then crash.
        // The agent survives; the next engine's adoption must strand nothing.
        "observed_survivor" => {
            facade
                .register_with_adapter("obssurv", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            // A valid-shaped (dead) upstream: the Run records it; the agent
            // makes no calls (no `--observed-calls`), so nothing ever
            // forwards to it.
            let dead_upstream = {
                let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
                let addr = l.local_addr().unwrap();
                format!("http://{addr}")
            };
            facade
                .set_config("obssurv", "metering.upstream_base_url", &dead_upstream)
                .unwrap();
            // Story 22-2: an engine-observed agent starts only when Hekma holds its
            // provider key (FR-19); this metering test holds one with custody off.
            std::env::set_var("HEKMA_TEST_PROVIDER_KEY", "sk-test-held-provider-key");
            facade
                .set_config(
                    "obssurv",
                    "provider.api_key",
                    "secret:HEKMA_TEST_PROVIDER_KEY",
                )
                .unwrap();
            facade
                .set_config("obssurv", "provider.custody", "off")
                .unwrap();
            facade.start("obssurv").unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // Story 15-2: start `awaybud` DETACHED under a cumulative ceiling the
        // emitted usage crosses, wait until the breach pause lands, then let
        // the helper return NORMALLY — the engine's CLEAN drop runs the
        // paused-detached RELEASE pass. Review round 1: a BREACH pause (the
        // only pause this helper fabricates) is NOT resumed at release — the
        // enforcement freeze holds into the enforcement-free between-commands
        // window, surfaced by the releasing engine's note, and the row keeps
        // reading `paused` for the parent's adoption assertions.
        "detached_budgeted_survivor" => {
            facade
                .register_with_adapter("awaybud", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade
                .set_config("awaybud", "budget.tokens.cumulative", "15")
                .unwrap();
            facade
                .set_config("awaybud", "budget.breach_action", "pause")
                .unwrap();
            facade.start_detached("awaybud").unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let paused = facade
                    .instance_status("awaybud")
                    .map(|s| s.instance.state == LifecycleState::Paused)
                    .unwrap_or(false);
                if paused {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "the breach pause never landed before the clean exit"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            // CLEAN exit: the match arm ends, `engine` drops, the release
            // pass classifies the breach pause and LEAVES the child
            // SIGSTOPped (the surfaced freeze note) — no
            // exit_helper_subprocess here.
        }
        // Story 15-2: start `away` DETACHED with ONE usage event and NO
        // budget, then exit cleanly. The parent arms the budget AFTERWARD —
        // fabricating the crash-gap (over-ceiling usage, breach NEVER
        // recorded) the next adoption must enforce (AI-44, durable leg).
        "detached_plain_survivor" => {
            facade
                .register_with_adapter("away", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start_detached("away").unwrap();
            let db = state.join("state.db");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            loop {
                let count: i64 = rusqlite::Connection::open(&db)
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT COUNT(*) FROM usage_events e \
                             JOIN agent_instances i ON i.id = e.instance_id \
                             WHERE i.name = 'away'",
                            [],
                            |r| r.get(0),
                        )
                    })
                    .unwrap_or(0);
                if count >= 1 {
                    break;
                }
                assert!(
                    Instant::now() < deadline,
                    "usage never committed before the exit"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        // Story 15-2: start `strand` DETACHED, PAUSE it, then CRASH (exit
        // without drop) — the paused child stays SIGSTOPped with a `paused`
        // row and NO supervising engine: the Fibery 178 stranded condition
        // the next adoption must NAME (not auto-resume).
        "detached_paused_crash" => {
            facade
                .register_with_adapter("strand", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start_detached("strand").unwrap();
            facade.pause("strand").unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // Story 12-1: start `detachee` DETACHED, then let the engine drop
        // CLEANLY (no crash simulation — the disarm makes clean-exit survival
        // possible on ALL THREE OSes for the first time: on Unix the Drop
        // skips the killpg; on Windows the spawn-time Job Object carries no
        // kill-on-close, so closing the engine's handles kills nothing). The
        // next engine open must re-adopt the surviving child through the
        // unchanged fingerprint path — and (12-1 AMENDMENT) the record's
        // detach flag makes EVERY later adoption re-hold it disarmed too.
        "detached_survivor" => {
            facade
                .register_with_adapter("detachee", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start_detached("detachee").unwrap();
            // Return NORMALLY from the helper test: `engine` then drops (the
            // clean CLI-exit shape). `std::process::exit` would skip every
            // destructor and model a crash instead — NOT what this mode
            // proves. A returning test exits 0, so the parent's status check
            // still holds. (The `#[allow]` keeps clippy's needless-return
            // lint off the load-bearing early return.)
            #[allow(clippy::needless_return)]
            return;
        }
        // Start `clean`, then STOP it cleanly (clears the record), then exit
        // normally — a later open must NOT resurrect it.
        "clean_stop" => {
            facade
                .register_with_adapter("clean", &AdapterRef::Manifest(manifest.clone()))
                .unwrap();
            facade.start("clean").unwrap();
            facade.stop("clean", Some(Duration::from_secs(5))).unwrap();
            hekma_conformance::exit_helper_subprocess(0);
        }
        // WHOLE-FLEET REBOOT setup (story 1-7, AC-B). Register several instances
        // in DIFFERENT states, then crash (exit without drop):
        //   * `keeper`  — registered, never started (no process, no record).
        //   * `napper`  — registered, policy set to `never` (proves policy +
        //                 count survive the reopen unchanged).
        //   * `worker`  — started + LEFT RUNNING (survives the crash; the PARENT
        //                 test then kills it to fabricate "every process gone").
        //   * `finished`— started then cleanly STOPPED (record cleared; must stay
        //                 `stopped`, not be resurrected as an orphan).
        "whole_fleet_reboot" => {
            facade.register("keeper", "mock").unwrap();
            facade.register("napper", "mock").unwrap();
            facade
                .set_restart_policy("napper", RestartPolicy::Never)
                .unwrap();

            let worker_manifest = manifest.join("worker");
            std::fs::create_dir_all(&worker_manifest).unwrap();
            write_fake_manifest(&worker_manifest, "workerkind", &["--linger-ms", "600000"]);
            facade
                .register_with_adapter("worker", &AdapterRef::Manifest(worker_manifest))
                .unwrap();
            facade.start("worker").unwrap();

            let finished_manifest = manifest.join("finished");
            std::fs::create_dir_all(&finished_manifest).unwrap();
            write_fake_manifest(&finished_manifest, "finkind", &["--linger-ms", "600000"]);
            facade
                .register_with_adapter("finished", &AdapterRef::Manifest(finished_manifest))
                .unwrap();
            facade.start("finished").unwrap();
            facade
                .stop("finished", Some(Duration::from_secs(5)))
                .unwrap();

            // Crash: exit WITHOUT dropping the engine. `worker` survives (the
            // parent kills it to model the reboot); `finished` already stopped.
            hekma_conformance::exit_helper_subprocess(0);
        }
        other => panic!("unknown adoption helper mode: {other}"),
    }
}

#[test]
fn engine_kill_adopts_live_child_and_fails_gone_record() {
    // THE NFR-1 proof (AC8 / AC-B). Engine 1 (a subprocess) starts `survivor`
    // (survives) + `ghost` (self-exits at crash), then crashes. Engine 2 (this
    // process) opens the SAME state dir and must: ADOPT `survivor` (row `running`,
    // and a subsequent `stop` truly kills it — no orphan), and reconcile `ghost`
    // to `failed` (AI-8: no phantom `running`).
    //
    // Runtime-skip on Windows (AI-29, story 11-5): this asserts a child
    // SURVIVES its parent engine's death, which needs Unix re-parenting to
    // init; on Windows KILL_ON_JOB_CLOSE kills the child when the `run_engine1`
    // helper exits. The Windows-correct counterpart semantics — engine death
    // kills the child, the record reconciles to `failed` — are asserted
    // affirmatively ON the Windows leg by
    // `windows_engine_death_kills_the_child_and_reconciles_its_record_to_failed`
    // below. NO `#[cfg]` (this file is outside the backends allowlist).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Temporary CI mitigation (#109): this test deadlocks uninterruptibly (D-state)
    // on the x86-64 ubuntu GitHub runner ONLY — it passes on macOS, Windows, arm64
    // Linux, and local Linux. Skip it on Linux-in-CI so #106's wins land + coverage
    // (#101) can run; #109 tracks the root-cause + un-skip. (See module docs: heavy
    // re-exec + surviving-orphan harness.)
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1 in a subprocess (crash semantics): start survivor + ghost, exit.
    run_engine1("survivor_and_ghost", state.path(), manifest.path());

    // The survivor process is alive (re-parented to init); note its pid.
    let survivor_pid = wait_for_agent_pid(&agent_log_path(state.path(), "survivor"));
    assert!(
        pid_alive(survivor_pid),
        "survivor must survive the engine crash"
    );
    // Make `ghost`'s process GONE (as if it had died around the crash), while
    // `survivor` keeps running. It re-parented to init after the subprocess
    // exited, so the kill is reaped by init (no zombie).
    let ghost_pid = wait_for_agent_pid(&agent_log_path(state.path(), "ghost"));
    kill_pid(ghost_pid);
    wait_until_gone(ghost_pid, "ghost should be killable after the crash");

    // Engine 2: open over the SAME state dir → adopt_orphans runs.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();

    // `survivor` is ADOPTED: row still `running`, process alive.
    let survivor = facade.instance_status("survivor").unwrap();
    assert_eq!(
        survivor.instance.state,
        LifecycleState::Running,
        "a live orphan must be adopted as running"
    );
    assert!(pid_alive(survivor_pid), "adopted process alive after open");

    // `ghost` reconciled to `failed` (AI-8), not left a phantom `running`.
    let ghost = facade.instance_status("ghost").unwrap();
    assert_eq!(
        ghost.instance.state,
        LifecycleState::Failed,
        "a gone-process record must reconcile to failed"
    );

    // A subsequent `stop` on the ADOPTED instance TRULY terminates its process —
    // no orphan remains (the NFR-1 guarantee across an engine restart).
    let stopped = facade
        .stop("survivor", Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(stopped.state, LifecycleState::Stopped);
    wait_until_gone(
        survivor_pid,
        "stop on the adopted instance must terminate its process (no orphan left)",
    );
}

#[test]
fn detached_start_survives_a_clean_engine_exit_and_the_next_engine_adopts() {
    // Story 12-1, THE acceptance criterion, end to end: a self-reported agent
    // started with `start_detached` survives the spawning engine's CLEAN exit
    // (the CLI drop — NOT a crash), the write-ahead record remains, and the
    // next engine open re-adopts the live child with usage continuity — after
    // which a stop truly terminates it (no orphan).
    //
    // 12-1 AMENDMENT (review loop 1): detached-ness RIDES THE RECORD, so the
    // adopted handle is re-held DISARMED. The test now proves the FULL
    // durable-detach promise across N commands: a BENIGN intervening command
    // (engine 2 adopts via its `Engine::open`, reads the status — the `kt
    // agent list` shape — then drops) must leave the agent ALIVE at its exit;
    // only the explicit stop (engine 3) terminates it. The pre-amendment
    // hardcoded disarmed=false killed the agent on engine 2's drop.
    //
    // CROSS-OS BY DESIGN (why there is deliberately NO `_unix` suffix): the
    // old cross-lifetime harness needed crash semantics that Windows cannot
    // simulate (JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE); detach removes exactly
    // that limitation — a detached Windows spawn keeps its Job Object WITHOUT
    // kill-on-close, so a clean engine drop leaves the child alive there too.
    // This test therefore runs affirmatively on all three OS legs.
    //
    // Temporary CI mitigation (#109): the re-exec + surviving-orphan harness
    // deadlocks on the x86-64 ubuntu GitHub runner ONLY (see the sibling tests).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1: register, start DETACHED, drop the engine cleanly, exit 0 —
    // precisely what `kt agent start --detach` does.
    run_engine1("detached_survivor", state.path(), manifest.path());

    // The child is ALIVE after the clean exit (the disarm held), and the
    // record it left is the re-adoption input.
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "detachee"));
    assert!(
        pid_alive(pid),
        "the detached child must survive the spawning engine's clean exit"
    );

    // "The next command" (BENIGN): open a NEW engine over the SAME state dir —
    // `Engine::open` runs adopt_orphans, which must re-acquire the live child
    // via the unchanged {pid, start-time} fingerprint — read the status (the
    // `kt agent list`/`show` shape), and EXIT. The adopted handle is DISARMED
    // (the record's detach flag), so this engine's drop must NOT kill the
    // agent.
    {
        let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
        let facade = engine.blocking();
        let adopted = facade.instance_status("detachee").unwrap();
        assert_eq!(
            adopted.instance.state,
            LifecycleState::Running,
            "the re-adopted detached instance stays running (usage continuity)"
        );
        // `facade` borrows `engine`; both drop here — the benign command's
        // clean engine exit.
    }
    assert!(
        pid_alive(pid),
        "the benign intervening command's engine exit must NOT kill the \
         adopted detached agent (12-1 AMENDMENT: the disarm rides the record)"
    );

    // "The command after that": a THIRD engine re-adopts the still-alive
    // agent, and an explicit stop truly terminates it (no orphan) — stop
    // keeps working on an adopted DETACHED handle.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let re_adopted = facade.instance_status("detachee").unwrap();
    assert_eq!(
        re_adopted.instance.state,
        LifecycleState::Running,
        "the still-alive detached agent is re-adopted by the third engine"
    );
    // The re-held handle truly controls the process: a stop terminates it.
    let stopped = facade
        .stop("detachee", Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(stopped.state, LifecycleState::Stopped);
    wait_until_gone(
        pid,
        "stop on the re-adopted detached instance must terminate it (no orphan)",
    );
}

#[test]
fn whole_fleet_survives_a_reboot_and_reconciles_running_to_failed() {
    // THE reboot-durability proof (story 1-7, AC-B / AC7 / AC8). A machine reboot
    // is the degenerate "all processes gone" case of engine-crash recovery: every
    // agent PID AND the engine are gone, but the on-disk SQLite state + Agent
    // Homes survive. We SIMULATE it (a true reboot is CI-infeasible) with the 1-6
    // harness: an engine-1 subprocess registers several instances in different
    // states + starts `worker` (survives the crash), then the parent KILLS every
    // live agent process (fabricating "all processes gone" — their PIDs would not
    // survive a reboot) and opens a NEW engine over the SAME state dir. The test
    // asserts the reboot INVARIANTS, not a literal reboot.
    //
    // Runtime-skip on Windows (AI-29, story 11-5): the harness relies on
    // `worker` SURVIVING the engine-1 crash (Unix re-parenting to init) before
    // we fabricate the reboot; on Windows KILL_ON_JOB_CLOSE kills it when the
    // `run_engine1` helper exits. The Windows-correct counterpart — engine
    // death IS the reboot (every process gone), and the whole fleet's records
    // must reconcile honestly — is asserted affirmatively ON the Windows leg
    // by `windows_fleet_records_reconcile_after_engine_death_the_reboot_semantics`
    // below. NO `#[cfg]` (this file is outside the backends allowlist).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Temporary CI mitigation (#109): this test deadlocks uninterruptibly (D-state)
    // on the x86-64 ubuntu GitHub runner ONLY — it passes on macOS, Windows, arm64
    // Linux, and local Linux. Skip it on Linux-in-CI so #106's wins land + coverage
    // (#101) can run; #109 tracks the root-cause + un-skip. (See module docs: heavy
    // re-exec + surviving-orphan harness.)
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1 (crash semantics): register keeper/napper/worker/finished, start
    // worker (left running) + finished (cleanly stopped), then exit without drop.
    run_engine1("whole_fleet_reboot", state.path(), manifest.path());

    // `worker` survived the crash (re-parented to init); note its pid, then KILL
    // it to fabricate the reboot condition (every process gone). init reaps it.
    let worker_pid = wait_for_agent_pid(&agent_log_path(state.path(), "worker"));
    assert!(
        pid_alive(worker_pid),
        "worker must survive the engine crash"
    );
    kill_pid(worker_pid);
    wait_until_gone(worker_pid, "worker should be gone for the reboot condition");

    // "Reboot": open a NEW engine over the SAME state dir → adopt_orphans runs
    // with ZERO live matches (every process is gone).
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();

    // (a) EVERY registration is still present with name/kind/home intact — nothing
    // is lost across the reboot (durable state lives in SQLite, AD-6).
    let fleet = facade.fleet().unwrap();
    let mut names: Vec<&str> = fleet.iter().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec!["finished", "keeper", "napper", "worker"],
        "every registration must survive the reboot"
    );
    for entry in &fleet {
        assert!(
            entry.agent_home.contains(entry.name.as_str()),
            "agent home must be intact for {}",
            entry.name.as_str()
        );
        assert!(!entry.kind.is_empty(), "kind must be intact");
    }

    // (b) the previously-RUNNING instance reconciles to `failed` (reboot =
    // orphan-not-found), NEVER left `running` and NEVER dropped (AI-8 honesty).
    let worker = facade.instance_status("worker").unwrap();
    assert_eq!(
        worker.instance.state,
        LifecycleState::Failed,
        "a previously-running instance must reconcile to failed after a reboot"
    );

    // (c) the cleanly-STOPPED instance stays `stopped` (its record was cleared on
    // clean stop; a reboot must not resurrect it as an orphan).
    let finished = facade.instance_status("finished").unwrap();
    assert_eq!(
        finished.instance.state,
        LifecycleState::Stopped,
        "a cleanly-stopped instance must stay stopped after a reboot"
    );

    // the never-started instance stays `registered` (no process, nothing to
    // reconcile).
    let keeper = facade.instance_status("keeper").unwrap();
    assert_eq!(keeper.instance.state, LifecycleState::Registered);

    // (d) the persisted Restart Policy + count are UNCHANGED across the reopen —
    // `napper`'s explicitly-set `never` survived byte-intact (AD-6).
    let napper = facade.instance_status("napper").unwrap();
    assert_eq!(
        napper.restart_policy,
        RestartPolicy::Never,
        "the per-instance restart policy must survive the reboot"
    );
    assert_eq!(napper.restart_count, 0, "restart count must survive intact");
    // And the default-policy instances still read the default (survived intact).
    assert_eq!(keeper.restart_policy, RestartPolicy::OnFailure);

    // (e) no orphan process remains (the killed worker stays gone).
    assert!(
        !pid_alive(worker_pid),
        "no orphan process may remain after the reboot"
    );
}

#[test]
fn windows_engine_death_kills_the_child_and_reconciles_its_record_to_failed() {
    // AI-29 (story 11-5) — the Windows-POSITIVE NFR-1 proof, mirroring
    // `engine_kill_adopts_live_child_and_fails_gone_record`'s Unix shape with
    // the CORRECT Windows semantics. On Windows the agent is assigned to its
    // engine's Job Object with JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, so the
    // engine's death (the `run_engine1` helper exiting without a drop) KILLS
    // the whole tree — a Windows engine never leaves a surviving orphan. The
    // honest assertion is therefore the inverse of Unix: every child process
    // is GONE after the crash, and every record it left reconciles to
    // `failed` at the next open — NFR-1 ("no orphan survives an engine
    // death") affirmed on Windows, not merely gated. Runs ONLY on the
    // Windows matrix leg; the Unix siblings above carry the pointer comments.
    if hekma_engine::OsId::current() != hekma_engine::OsId::Windows {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1 in a subprocess (crash semantics): start survivor + ghost, exit.
    // The exit closes the job handles → BOTH children are killed (kill-on-close).
    run_engine1("survivor_and_ghost", state.path(), manifest.path());

    // Both children were announced in their logs, and both MUST be gone now —
    // the Windows-correct engine-death semantics (the exact inverse of the
    // Unix siblings' "survivor must survive" assert).
    let survivor_pid = wait_for_agent_pid(&agent_log_path(state.path(), "survivor"));
    let ghost_pid = wait_for_agent_pid(&agent_log_path(state.path(), "ghost"));
    wait_until_gone(
        survivor_pid,
        "engine death must kill the agent (Job kill-on-close) — no Windows orphan",
    );
    wait_until_gone(
        ghost_pid,
        "engine death must kill the agent (Job kill-on-close) — no Windows orphan",
    );

    // Engine 2: open over the SAME state dir → adopt_orphans finds NO live
    // process behind either `running` row and reconciles BOTH to `failed`
    // (AI-8 honesty), never a phantom `running`.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    for name in ["survivor", "ghost"] {
        let status = facade.instance_status(name).unwrap();
        assert_eq!(
            status.instance.state,
            LifecycleState::Failed,
            "a record whose process the job-close kill took must reconcile to failed ({name})"
        );
        let events = facade.transition_events(name).unwrap();
        let cause = serde_json::to_string(&events.last().unwrap().cause).unwrap();
        assert!(
            cause.contains("orphan not found"),
            "the reconcile cause must name the gone-process reconcile ({name}): {cause}"
        );
    }
}

#[test]
fn windows_fleet_records_reconcile_after_engine_death_the_reboot_semantics() {
    // AI-29 (story 11-5) — the reboot-fleet variant on Windows. On Unix,
    // `whole_fleet_survives_a_reboot_and_reconciles_running_to_failed` must
    // KILL the surviving worker out-of-band to fabricate "every process gone".
    // On Windows that fabrication is unnecessary: the engine-1 death itself
    // IS the reboot — the Job kill-on-close takes every agent process with
    // it. This test asserts the SAME fleet-reboot invariants on the Windows
    // leg, driven by the real Windows semantics: every registration survives
    // with name/kind/home intact, the previously-running worker reconciles to
    // `failed`, the cleanly-stopped instance stays `stopped`, the
    // never-started one stays `registered`, the persisted policy + count are
    // unchanged, and no orphan process remains.
    if hekma_engine::OsId::current() != hekma_engine::OsId::Windows {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1 (crash semantics): register keeper/napper/worker/finished,
    // start worker + cleanly stop finished, then exit — the job close kills
    // `worker` (and nothing else has a process).
    run_engine1("whole_fleet_reboot", state.path(), manifest.path());

    // `worker` was announced, then killed by the engine-1 death: gone, with
    // its `running` record still on disk.
    let worker_pid = wait_for_agent_pid(&agent_log_path(state.path(), "worker"));
    wait_until_gone(
        worker_pid,
        "the engine-1 death must take `worker` with it (Job kill-on-close)",
    );

    // "Reboot": open a NEW engine over the SAME state dir → adopt_orphans
    // runs with ZERO live matches (every process is gone).
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();

    // (a) every registration survives the reboot with its identity intact.
    let fleet = facade.fleet().unwrap();
    let mut names: Vec<&str> = fleet.iter().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec!["finished", "keeper", "napper", "worker"],
        "every registration must survive the engine death (the Windows reboot)"
    );
    for entry in &fleet {
        assert!(
            entry.agent_home.contains(entry.name.as_str()),
            "agent home must be intact for {}",
            entry.name.as_str()
        );
    }

    // (b) the previously-running worker reconciles to `failed` (the
    // job-close kill left a gone-process record — AI-8 honesty).
    let worker = facade.instance_status("worker").unwrap();
    assert_eq!(
        worker.instance.state,
        LifecycleState::Failed,
        "the killed worker's record must reconcile to failed"
    );

    // (c) the cleanly-stopped instance stays `stopped`; the never-started one
    // stays `registered`.
    assert_eq!(
        facade.instance_status("finished").unwrap().instance.state,
        LifecycleState::Stopped,
        "a cleanly-stopped instance must stay stopped"
    );
    assert_eq!(
        facade.instance_status("keeper").unwrap().instance.state,
        LifecycleState::Registered
    );

    // (d) the persisted Restart Policy + count are unchanged across the
    // reopen (`napper`'s explicit `never` survived byte-intact, AD-6).
    let napper = facade.instance_status("napper").unwrap();
    assert_eq!(
        napper.restart_policy,
        RestartPolicy::Never,
        "the per-instance restart policy must survive the engine death"
    );
    assert_eq!(napper.restart_count, 0, "restart count must survive intact");
    assert_eq!(
        facade.instance_status("keeper").unwrap().restart_policy,
        RestartPolicy::OnFailure
    );

    // (e) no orphan process remains (the kill-on-close took the only tree).
    assert!(
        !pid_alive(worker_pid),
        "no orphan process may remain after the engine death"
    );
}

#[test]
fn windows_paused_row_reconciles_to_failed_when_the_job_close_killed_it() {
    // AI-29 (story 11-5) — the Windows counterpart of the AI-7 test. A
    // `paused` row (Windows pause is cooperative best-effort — the command
    // succeeds and commits `paused` without a hard suspension) whose process
    // the engine-1 death's job-close kill took must reconcile to `failed` at
    // the next open: never a phantom `paused` implying a suspension that no
    // longer exists. The Unix AI-7 sibling asserts the LIVE-paused adoption +
    // resume path, which only exists where pause suspends.
    if hekma_engine::OsId::current() != hekma_engine::OsId::Windows {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1: start `nap`, best-effort pause it (commits `paused`), exit —
    // the job close kills the paused process.
    run_engine1("paused_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "nap"));
    wait_until_gone(
        pid,
        "the engine-1 death must kill the paused process (Job kill-on-close)",
    );

    // Engine 2: the `paused` row with a gone process reconciles to `failed`.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let status = engine.blocking().instance_status("nap").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Failed,
        "a paused row whose process the job-close kill took must reconcile to failed"
    );
}

#[test]
fn ai8_phantom_running_row_with_dead_process_reconciles_to_failed() {
    // AI-8 (honest adoption): a persisted `running` row whose process is gone at
    // open reconciles to `failed`, NOT a phantom `running`.
    //
    // Temporary CI mitigation (#109): this test deadlocks uninterruptibly (D-state)
    // on the x86-64 ubuntu GitHub runner ONLY — it passes on macOS, Windows, arm64
    // Linux, and local Linux. Skip it on Linux-in-CI so #106's wins land + coverage
    // (#101) can run; #109 tracks the root-cause + un-skip. (See module docs: heavy
    // re-exec + surviving-orphan harness.)
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    // Long linger so the process reliably survives start's readiness window + the
    // crash; the parent kills it (init reaps it — no zombie) to make it gone.
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    run_engine1("phantom", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "phantom"));
    kill_pid(pid);
    wait_until_gone(pid, "phantom should be killable after the crash");

    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let status = engine.blocking().instance_status("phantom").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Failed,
        "a phantom running row must reconcile to failed"
    );
    let events = engine.blocking().transition_events("phantom").unwrap();
    let last = events.last().unwrap();
    assert_eq!(last.new_state, LifecycleState::Failed);
    let cause = serde_json::to_string(&last.cause).unwrap();
    assert!(cause.contains("crashed"), "cause={cause}");
}

#[test]
fn ai7_paused_live_process_is_adopted_and_resumable() {
    // AI-7 (resume-from-paused survives restart): a `paused` row whose process is
    // LIVE is adopted (handle re-held) so a later `resume` works. Runs on Unix
    // (guaranteed pause → SIGSTOP); skipped at RUNTIME on Windows where pause is
    // best-effort and a subprocess-suspended process model differs (the adoption
    // path itself is identical and covered by the survivor test). The
    // Windows-correct counterpart — a `paused` row whose process the job-close
    // kill took with the engine reconciles to `failed`, never a phantom
    // `paused` — is asserted on the Windows leg by
    // `windows_paused_row_reconciles_to_failed_when_the_job_close_killed_it`.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Temporary CI mitigation (#109): this test deadlocks uninterruptibly (D-state)
    // on the x86-64 ubuntu GitHub runner ONLY — it passes on macOS, Windows, arm64
    // Linux, and local Linux. Skip it on Linux-in-CI so #106's wins land + coverage
    // (#101) can run; #109 tracks the root-cause + un-skip. (See module docs: heavy
    // re-exec + surviving-orphan harness.)
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    run_engine1("paused_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "nap"));
    // The process was SIGSTOP'd by the pause; it is still ALIVE (stopped). The new
    // engine must adopt it while the row stays `paused`.
    assert!(pid_alive(pid), "paused process must survive the crash");

    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let status = facade.instance_status("nap").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Paused,
        "a live paused process must be adopted while staying paused (AI-7)"
    );
    // A subsequent `resume` works (the handle was re-held) → running.
    let resumed = facade.resume("nap").unwrap();
    assert_eq!(resumed.state, LifecycleState::Running);
    assert!(pid_alive(pid));
    // Teardown: stop, confirm no orphan.
    facade.stop("nap", Some(Duration::from_secs(5))).unwrap();
    wait_until_gone(pid, "stop must terminate the resumed process");
}

#[test]
fn coop_paused_orphan_stops_without_the_signal_resume_and_says_so() {
    // 18-4 review round 1 (B1): a COOPERATIVELY paused orphan — its row reads
    // `paused` from the DECLARED pause command's committed edge, and the
    // process is live and NOT suspended — survives the engine crash and is
    // adopted. The stop ladder must SKIP the OS resume signal: there is no
    // suspension to undo, and claiming a resume would be exactly the lie the
    // cooperative skip exists to prevent. The skip is surfaced (`paused
    // COOPERATIVELY` reaches the sink) and the signal-path note never fires.
    //
    // Windows data-driven skip (the survivor_and_ghost sibling's shape): the
    // crash leg needs the agent to OUTLIVE the `run_engine1` helper, but on
    // Windows the spawning engine's Job-Object kill-on-close takes the child
    // at the helper's exit (the documented NFR-1 semantics) — a crash-shaped
    // helper can never leave a live adoptable child there, whatever the
    // pause flavor. The Windows-correct counterpart semantics — engine death
    // kills the child — are asserted affirmatively on the Windows leg by
    // `windows_engine_death_kills_the_child_and_reconciles_its_record_to_failed`;
    // the in-engine half of THIS proof (a cooperatively paused row's stop
    // skips the OS resume and surfaces the note) is pinned cross-OS by the
    // drain.rs suite's ladder drills. NO `#[cfg]` (this file is outside the
    // backends allowlist).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // No Windows runtime skip: the cooperative path is OS-independent by
    // construction (only the same #109 Linux-CI mitigation as its siblings).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    // The PAIR manifest (the touch-pair fixture builder): pause +
    // resume templates, no `[capabilities.pause]` needed — the cooperative
    // arm owns the transition on command strength.
    hekma_conformance::test_support::ManifestFixture::new("svc", &["--linger-ms", "600000"])
        .guaranteed_on_all_oses("interaction")
        .touch_pair("pause.sentinel", "resume.sentinel")
        .write(manifest.path());

    run_engine1("coop_paused_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "coop"));
    assert!(
        pid_alive(pid),
        "the coop-paused process must survive the engine-1 crash"
    );

    // Engine 2 adopts the live orphan with the sink installed from the first
    // moment (the stop ladder's note must reach it).
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine =
        Engine::open_with_diagnostics(Some(state.path().to_path_buf()), make_sink(&shared))
            .unwrap();
    let facade = engine.blocking();
    assert_eq!(
        facade.instance_status("coop").unwrap().instance.state,
        LifecycleState::Paused,
        "the live coop-paused orphan must be adopted while staying paused"
    );
    // The committed pause edge is the cooperative one — the durable record
    // the stop ladder's skip (and every other classify_pause_kind reader)
    // re-derives from.
    let events = facade.transition_events("coop").unwrap();
    let pause_edge = events
        .iter()
        .rev()
        .find(|e| e.new_state == LifecycleState::Paused)
        .expect("the cooperative pause edge exists");
    let cause = serde_json::to_string(&pause_edge.cause).unwrap();
    assert!(
        cause.contains("pause-cooperative"),
        "the adopted row's pause edge is the committed cooperative one: {cause}"
    );

    // The stop: the ladder skips the OS resume (surfaced) and lands stopped.
    facade.stop("coop", Some(Duration::from_secs(5))).unwrap();
    assert_eq!(
        facade.instance_status("coop").unwrap().instance.state,
        LifecycleState::Stopped
    );
    let sink = String::from_utf8_lossy(&shared.lock().unwrap()).into_owned();
    assert!(
        sink.contains("paused COOPERATIVELY"),
        "the cooperative skip must be surfaced to the sink: {sink}"
    );
    assert!(
        !sink.contains("resumed the paused process before the stop ladder"),
        "a cooperative pause's stop must not claim a signal resume (there is no \
         suspension to undo): {sink}"
    );
    wait_until_gone(pid, "stop must terminate the adopted process");
}

#[test]
fn ai13_adopted_process_exit_records_the_unavailable_exit_code_cause() {
    // AI-13: an ADOPTED (non-child) process exits with `code: None` — on UNIX
    // the engine cannot recover a non-child's exit code — so the crash cause
    // must say "exit code unavailable — adopted process is not this engine's
    // child", never the generic "terminated by signal" text (which would
    // assert a signal termination it cannot prove).
    //
    // Windows half (the 11-1 defer, closed in story 11-5): the Windows
    // adopted-handle poll (backends/windows reap_if_exited) reads the REAL
    // exit code via GetExitCodeProcess, so a Windows adopted exit carries its
    // true code in the cause and the "code unavailable" arm there means a
    // genuinely unreadable code. That read cannot run on this Unix host, so
    // the Windows half is proven by the Windows-hosted backend tests
    // (spawn seam + gone-pid read) plus the cross-compile check; this Unix
    // test pins the Unix-shaped cause text.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Same CI mitigation as the sibling adoption tests (#109).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1 (crash semantics): start `mortal` under a `never` policy, exit.
    run_engine1("never_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "mortal"));
    assert!(pid_alive(pid), "mortal must survive the engine crash");

    // Engine 2 adopts the live orphan (row stays `running`).
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    assert_eq!(
        facade.instance_status("mortal").unwrap().instance.state,
        LifecycleState::Running,
        "the live orphan must be adopted"
    );

    // The adopted process now exits (killed out-of-band; init reaps it — no
    // zombie). The engine's own reaper detects the exit and must record the
    // honest adopted-exit cause.
    kill_pid(pid);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let status = facade.instance_status("mortal").unwrap();
        if status.instance.state == LifecycleState::Failed {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the adopted process's exit was never crash-detected"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let events = facade.transition_events("mortal").unwrap();
    let last = events.last().unwrap();
    assert_eq!(last.new_state, LifecycleState::Failed);
    let cause = serde_json::to_string(&last.cause).unwrap();
    assert!(
        cause.contains("exit code unavailable"),
        "the crash cause must record the unavailable exit code (AI-13): {cause}"
    );
    assert!(
        cause.contains("not this engine's child"),
        "the crash cause must say WHY the code is unavailable: {cause}"
    );
    assert!(
        !cause.contains("terminated by signal"),
        "the crash cause must NOT claim a signal termination it cannot prove: {cause}"
    );
    wait_until_gone(pid, "the adopted process must be reaped after its exit");
}

#[test]
fn ai44_adopting_an_over_budget_paused_row_records_the_breach_and_stays_paused() {
    // AI-44 (loop 1) — the PAUSED-row case: an over-budget run that was PAUSED
    // before the engine crashed is adopted as a live suspended process with a
    // `paused` row. The adoption-time budget re-evaluation must still record
    // the breach (record-first), the row must STAY `paused` (the breach action
    // cannot re-pause an already-paused instance — the attempt is a surfaced
    // diagnostic, never a fake transition), the agent must not be stranded
    // (still alive, still stoppable), and a suspended agent emits no further
    // usage.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Same CI mitigation as the sibling adoption tests (#109).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(
        manifest.path(),
        "svc",
        &["--emit-usage", "5", "--linger-ms", "600000"],
    );

    run_engine1("budgeted_paused_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "napbud"));
    assert!(pid_alive(pid), "the paused agent must survive the crash");

    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    // The row stays `paused` (never a strand, never a fake `running`).
    let status = facade.instance_status("napbud").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Paused,
        "adopting an over-budget PAUSED row must keep the row paused"
    );
    // The breach IS recorded (FR-21 — record-first, regardless of the action).
    // Story 15-2 re-pin: the adopted instance RESUMES engine 1's Run (the
    // durable run_id on the spawn record) instead of minting a fresh one, and
    // the adoption-time re-evaluation SEEDS its latch from the breach engine 1
    // already recorded for that Run — so exactly ONE breach exists, under the
    // RESUMED run id, with no per-command duplicate (Fibery 205). AI-44's
    // intent holds: the over-budget run WAS acted upon (engine 1's pause, the
    // row under proof) — once per Run, not once per command.
    let breaches = facade.budget_breach_events("napbud").unwrap();
    assert_eq!(
        breaches.len(),
        1,
        "one breach per (dimension, scope) per RESUMED Run — no adoption \
         duplicate: {breaches:?}"
    );
    let db_run_id: String = rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .query_row(
            "SELECT r.run_id FROM agent_runtime r \
             JOIN agent_instances i ON i.id = r.instance_id WHERE i.name = 'napbud'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        breaches[0].run_id, db_run_id,
        "the recorded breach belongs to the RESUMED (persisted) Run id"
    );
    // No strand: the adopted process is alive and a stop lands cleanly.
    assert!(pid_alive(pid), "the paused agent must still be alive");
    let committed = {
        let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM usage_events e \
             JOIN agent_instances i ON i.id = e.instance_id WHERE i.name = 'napbud'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    // While the breach pause holds — frozen straight through adoption — the
    // ledger must be FROZEN too: the adopting engine never resumed the agent
    // and never metered anything new. Poll a short window; any growth HERE is
    // the strand/runaway this story exists to forbid.
    let frozen_window = Instant::now() + Duration::from_millis(750);
    loop {
        let count = {
            let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
            conn.query_row(
                "SELECT COUNT(*) FROM usage_events e \
                 JOIN agent_instances i ON i.id = e.instance_id WHERE i.name = 'napbud'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
        };
        assert_eq!(
            count, committed,
            "the ledger grew while the agent was suspended — the adopted row \
             must stay paused, never resumed"
        );
        if Instant::now() >= frozen_window {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    facade.stop("napbud", Some(Duration::from_secs(5))).unwrap();
    wait_until_gone(pid, "stop must terminate the adopted paused process");
    // No runaway: a suspended agent emits nothing on its own. The stop ladder,
    // though, DELIBERATELY resumes a signal-frozen process first (a suspended
    // process cannot receive the graceful stop signal) — and in that
    // resume→death window the agent may flush the REST of its `--emit-usage 5`
    // batch, which the engine's terminal drain-on-reap honestly records. So
    // the post-stop ledger may exceed the frozen count by at most the unflushed
    // batch remainder — bounded by the batch total — never by a LIVE agent
    // (the process is gone by this assert). The old `after == committed` pin
    // overclaimed: it went red on the slower macos/windows runners exactly
    // when one in-flight line landed in that window.
    let after = {
        let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM usage_events e \
             JOIN agent_instances i ON i.id = e.instance_id WHERE i.name = 'napbud'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert!(
        (committed..=5).contains(&after),
        "post-stop ledger = frozen count plus at most the resumed batch's \
         flush (frozen {committed}, after {after}, batch total 5)"
    );
}

#[test]
fn ai44_adopting_an_over_budget_run_enforces_the_budget() {
    // AI-44 (the crash-gap): a run already OVER its cumulative budget when the
    // engine crashed must be enforced at ADOPTION time — budgets re-evaluated
    // right after adoption, so the breach fires and the action lands (pause)
    // without waiting for a NEW usage event (which a quiet agent may never
    // send). The ledger survived the crash; the enforcement must too.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Same CI mitigation as the sibling adoption tests (#109).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(
        manifest.path(),
        "svc",
        &["--emit-usage", "5", "--linger-ms", "600000"],
    );

    // Engine 1: budget the instance BELOW one event's total (30 tokens), start
    // it, wait for the ledger to prove an over-ceiling commit, then crash.
    run_engine1("budgeted_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "budgeted"));
    assert!(pid_alive(pid), "budgeted must survive the engine crash");

    // Engine 2: open → adopt → budgets re-evaluated → breach + pause.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let status = facade.instance_status("budgeted").unwrap();
        if status.instance.state == LifecycleState::Paused {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the adoption-time budget breach never fired (state: {})",
            status.instance.state
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // The breach is durably RECORDED (FR-21 — regardless of the action taken).
    // Story 15-2 re-pin: the adopted instance RESUMES engine 1's Run (the
    // durable run_id), and the adoption-time re-evaluation's seeded latch makes
    // engine 1's already-recorded breach SPENT — exactly one breach exists,
    // under the RESUMED run id, with no duplicate (Fibery 205). AI-44's intent
    // holds — the over-budget run was acted upon (engine 1's pause landed; the
    // row under proof is that action's durable result) — once per Run, not
    // once per command. The engine-2-open with NO pre-recorded breach (the
    // true crash-gap leg: budgets armed only AFTER the crash) is pinned by
    // `adopting_an_over_budget_run_with_no_recorded_breach_fires_at_adoption`
    // below.
    let breaches = facade.budget_breach_events("budgeted").unwrap();
    assert_eq!(
        breaches.len(),
        1,
        "one breach per RESUMED Run — the adoption must not re-fire a spent \
         breach: {breaches:?}"
    );
    let db_run_id: String = rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .query_row(
            "SELECT r.run_id FROM agent_runtime r \
             JOIN agent_instances i ON i.id = r.instance_id WHERE i.name = 'budgeted'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        breaches[0].run_id, db_run_id,
        "the recorded breach belongs to the RESUMED (persisted) Run id"
    );
    // The agent was PAUSED (not killed): still alive, no longer emitting usage.
    assert!(
        pid_alive(pid),
        "the breach pause must leave the process alive (suspended/cooperative)"
    );
    // Story 15-2: per-run usage CONTINUED — the resumed Run's committed usage
    // is visible through the Fleet read's current-run totals (the whole point
    // of the durable Run identity: per-run totals no longer reset per command).
    let fleet = facade.fleet().unwrap();
    let entry = fleet
        .iter()
        .find(|e| e.name.as_str() == "budgeted")
        .unwrap();
    let committed = entry.usage.cumulative_input_tokens;
    assert!(
        committed >= 1,
        "the pre-crash usage must be in the ledger (committed input tokens: {committed})"
    );
    assert!(
        entry.usage.current_run_input_tokens >= 1,
        "the CURRENT-RUN totals must reflect the RESUMED Run's committed usage \
         (per-run totals survive the engine change): {:?}",
        entry.usage
    );

    // Teardown: stop (works from paused), confirm no orphan.
    facade
        .stop("budgeted", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "stop must terminate the paused over-budget process");
}

#[test]
fn ai44_adopting_an_over_budget_warn_run_records_the_breach_without_a_transition() {
    // AI-44 (loop 2) — the WARN variant: a genuinely RUNNING over-budget run at
    // adoption under `budget.breach_action = "warn"`. Engine 1's own enforcement
    // records the crossing without transitioning, and the adoption-time
    // re-evaluation must do the SAME for the ADOPTED Run's fresh id (the action
    // comes from the config, not from the breach): the breach is durably
    // RECORDED (FR-21 — record-first), the row STAYS `running` (the operator
    // chose observation, not enforcement-by-pause), and no pause/stop
    // transition is ever recorded across the crash gap.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    // Same CI mitigation as the sibling adoption tests (#109).
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(
        manifest.path(),
        "svc",
        &["--emit-usage", "5", "--linger-ms", "600000"],
    );

    // Engine 1: budget the instance BELOW one event's total (30 tokens) with a
    // WARN action, start it, wait for the ledger + engine-1's own warn breach,
    // then crash — a live RUNNING over-budget agent survives.
    run_engine1("budgeted_warn_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "budgeted"));
    assert!(pid_alive(pid), "budgeted must survive the engine crash");

    // Engine 2: open → adopt → budgets re-evaluated → the seeded latch makes
    // engine 1's warn breach SPENT (no duplicate), still NO transition.
    // Story 15-2 re-pin: the Run is RESUMED (not re-minted), so exactly ONE
    // breach exists — under engine 1's run id, now the adopted Run's own.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let breaches = facade.budget_breach_events("budgeted").unwrap();
    assert_eq!(
        breaches.len(),
        1,
        "one warn breach per RESUMED Run — no adoption duplicate: {breaches:?}"
    );
    let db_run_id: String = rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .query_row(
            "SELECT r.run_id FROM agent_runtime r \
             JOIN agent_instances i ON i.id = r.instance_id WHERE i.name = 'budgeted'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        breaches[0].run_id, db_run_id,
        "the warn breach belongs to the RESUMED (persisted) Run id"
    );
    // The configured WARN action transitioned NOTHING: the adopted row stays
    // `running` ...
    let status = facade.instance_status("budgeted").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Running,
        "adopting an over-budget run under breach_action=warn must keep the row running"
    );
    // ... and the lifecycle log holds NO pause/stop edge across the crash gap
    // (only engine-1's start and the adoption reconcile, never a breach-driven
    // transition).
    let events = facade.transition_events("budgeted").unwrap();
    assert!(
        !events.iter().any(|e| matches!(
            e.new_state,
            LifecycleState::Paused | LifecycleState::Stopping
        )),
        "warn must record NO pause/stop transition at adoption: {:?}",
        events.iter().map(|e| e.new_state).collect::<Vec<_>>()
    );

    // Teardown: stop (works from running), confirm no orphan.
    facade
        .stop("budgeted", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "stop must terminate the adopted over-budget process");
}

/// A `Write` adapter delegating into a shared buffer (the `diagnostic_sink.rs`
/// shape) so the test can read the sink's captured bytes while the engine owns
/// the boxed writer.
struct SinkCapture(Arc<Mutex<Vec<u8>>>);

impl Write for SinkCapture {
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

/// Build the engine-named sink handle over a shared capture buffer.
fn make_sink(shared: &Arc<Mutex<Vec<u8>>>) -> DiagnosticSink {
    Arc::new(Mutex::new(Box::new(SinkCapture(Arc::clone(shared)))))
}

#[test]
fn ai46_adopting_an_engine_observed_instance_strands_no_listener() {
    // AI-46 (story 11-3), moved to the shared Metering Proxy (story 23-1).
    // Before the shared proxy, an adopted ENGINE-OBSERVED agent's injected
    // `base_url` pointed at the previous engine's per-instance listener,
    // which died with it, so adoption had to say so. Now the agent's
    // `base_url` is the shared proxy's Run route (`<proxy url>/_hekma/runs/
    // <run id>`) on the state directory's sticky port, so nothing is
    // stranded: adoption says only what it says for every agent, and gives
    // no legacy root route (the Run recorded its upstream, so it is not a
    // pre-proxy launch). The adoption semantics are otherwise unchanged:
    // the row stays `running`, the process is re-held, and a stop still
    // terminates it. Runs where the siblings run (Unix survival harness;
    // same CI mitigation).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_observed_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    // Engine 1 (crash semantics): start the observed instance — its loopback
    // listener dies with this process — and leave the agent alive.
    run_engine1("observed_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "obssurv"));
    assert!(pid_alive(pid), "the observed agent must survive the crash");

    // Engine 2 with the sink installed FROM THE FIRST MOMENT
    // (`open_with_diagnostics` installs BEFORE orphan adoption runs), so the
    // adoption-time diagnostic lands in the capture, never on stderr.
    let captured: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
    let engine =
        Engine::open_with_diagnostics(Some(state.path().to_path_buf()), make_sink(&captured))
            .unwrap();
    let facade = engine.blocking();

    // State semantics unchanged: the orphan is ADOPTED as `running`.
    let status = facade.instance_status("obssurv").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Running,
        "a live orphan must be adopted as running (unchanged by AI-46)"
    );

    // The adoption line reached the sink. (Adoption runs inside Engine::open,
    // so by the time the open returned the line is already out; the bounded
    // poll only guards reordering.)
    let deadline = Instant::now() + Duration::from_secs(10);
    let text = loop {
        let bytes = captured.lock().unwrap().clone();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if text.contains("obssurv: adopted from a previous engine") {
            break text;
        }
        assert!(
            Instant::now() < deadline,
            "the adoption diagnostic never reached the sink (captured: {text})"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        text.contains("[hekma] obssurv:"),
        "the diagnostic is a [hekma]-prefixed engine line: {text}"
    );
    assert!(
        !text.contains("stranded") && !text.contains("legacy root route"),
        "an agent launched under the shared proxy is neither stranded nor on the \
         legacy route: {text}"
    );

    // Supervision itself has no strand: the adopted process is alive and a
    // stop lands cleanly.
    assert!(pid_alive(pid));
    facade
        .stop("obssurv", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "stop must terminate the adopted observed process");
}

#[test]
fn a_cleanly_stopped_instance_is_not_resurrected_on_reopen() {
    // The clear-on-clean-stop path: a cleanly-stopped instance cleared its
    // write-ahead record, so a later engine open does NOT adopt or fail it — it
    // stays `stopped` (no false orphan).
    //
    // Temporary CI mitigation (#109): this test deadlocks uninterruptibly (D-state)
    // on the x86-64 ubuntu GitHub runner ONLY — it passes on macOS, Windows, arm64
    // Linux, and local Linux. Skip it on Linux-in-CI so #106's wins land + coverage
    // (#101) can run; #109 tracks the root-cause + un-skip. (See module docs: heavy
    // re-exec + surviving-orphan harness.)
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    run_engine1("clean_stop", state.path(), manifest.path());

    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let status = engine.blocking().instance_status("clean").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Stopped,
        "a cleanly-stopped instance must stay stopped after a later open"
    );
}

#[test]
fn launch_failed_instance_surfaces_its_cause_via_instance_status() {
    // F-Med-3 (AC9): a launch-error `failed` instance has NO write-ahead spawn
    // record (the `starting → failed` launch error returns before the record is
    // written), yet `instance_status` must still surface the failed cause — by
    // falling back to the last transition-event-log cause (the preserved launch
    // diagnostic). Point a manifest at a non-existent exec, start it, and assert
    // the cause is surfaced.
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    let body = r#"
contract_version = "1.0.0"

[adapter]
kind = "bad"

[lifecycle.start]
exec = "ktesio-no-such-binary-med3"

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

[metering]
source = "self-reported"
"#;
    std::fs::write(manifest.path().join("adapter.toml"), body).unwrap();

    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade
        .register_with_adapter("bad", &AdapterRef::Manifest(manifest.path().to_path_buf()))
        .unwrap();
    // Start lands `failed` (launch error), returning an error, and writes NO
    // spawn record.
    let err = facade.start("bad").unwrap_err();
    assert!(err.to_string().contains("failed to launch"), "{err}");

    let status = facade.instance_status("bad").unwrap();
    assert_eq!(status.instance.state, LifecycleState::Failed);
    // The failed cause is surfaced from the event-log fallback (names the exec).
    let cause = status
        .failed_cause
        .expect("a launch-failed instance must surface a failed cause (AC9)");
    assert!(
        cause.contains("ktesio-no-such-binary-med3"),
        "failed cause should name the launch diagnostic; got: {cause}"
    );
}

#[test]
fn instance_status_and_set_policy_reject_an_invalid_name() {
    // The status read + policy set validate the name shape and reject a malformed
    // one with InvalidName before any lookup (the error paths). A missing but
    // well-formed name is NotFound for the status read.
    let state = TempDir::new().unwrap();
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let status_err = facade.instance_status("Bad Name").unwrap_err();
    assert!(status_err.to_string().contains("invalid"), "{status_err}");
    let policy_err = facade
        .set_restart_policy("Bad Name", RestartPolicy::Never)
        .unwrap_err();
    assert!(policy_err.to_string().contains("invalid"), "{policy_err}");
    let missing = facade.instance_status("ghost").unwrap_err();
    assert!(missing.to_string().contains("ghost"), "{missing}");
}

#[test]
fn fleet_composes_status_and_carries_the_metering_surface() {
    // Story 1-7 (Task 1, AC4/AC5) + story 3-1 (AC-C/AC11): Engine::fleet() composes
    // list() + the per-instance runtime status into FleetEntry rows, ordered by
    // name. `budget` stays the honest `None` seed (budgets are story 3-2), while
    // `usage` is now REAL — an all-zero UsageView for a never-metered instance (a
    // truthful zero, never null/fabricated) — and the active Metering Source is
    // surfaced.
    let state = TempDir::new().unwrap();
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade.register("beta", "mock").unwrap();
    facade.register("alpha", "mock").unwrap();

    let fleet = facade.fleet().unwrap();
    // Ordered by name (alpha before beta), one entry per registration.
    let names: Vec<&str> = fleet.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["alpha", "beta"]);
    for entry in &fleet {
        // budget: the honest seed (JSON null), never 0 and never fabricated.
        assert!(entry.budget.is_none(), "budget must be the null seed");
        // usage: real, all-zero token totals for a never-metered instance.
        assert_eq!(entry.usage.cumulative_input_tokens, 0);
        assert_eq!(entry.usage.cumulative_output_tokens, 0);
        assert_eq!(entry.usage.current_run_input_tokens, 0);
        // The mock declares self-reported metering (surfaced — AC-C).
        assert_eq!(entry.metering_source, "self-reported");
        // Runtime fields match the per-instance status the CLI already surfaces.
        let status = facade.instance_status(entry.name.as_str()).unwrap();
        assert_eq!(entry.state, status.instance.state);
        assert_eq!(entry.restart_count, status.restart_count);
        assert_eq!(entry.restart_policy, status.restart_policy);
        assert_eq!(entry.kind, status.instance.kind);
        assert_eq!(entry.agent_home, status.instance.agent_home);
    }
    // The human budget-seed token is the em dash (consistent list + show).
    assert_eq!(FleetEntry::METERING_SEED_CELL, "—");
}

#[test]
fn fleet_entry_surfaces_the_failed_cause_for_a_failed_instance() {
    // Story 1-7 (Task 1): a `failed` instance's FleetEntry carries the last-known
    // failed cause (the same value `show` uses), while a healthy instance carries
    // none. This exercises fleet_entry_for's cause-resolution path.
    let state = TempDir::new().unwrap();
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade.register("boom", "mock").unwrap();
    facade.register("ok", "mock").unwrap();

    // Seed `boom` to `failed` with a write-ahead record carrying a cause (the
    // record-based cause path), directly in the store — no real crash needed.
    let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
    conn.execute(
        "UPDATE agent_instances SET state = 'failed' WHERE name = 'boom'",
        [],
    )
    .unwrap();
    let id: i64 = conn
        .query_row(
            "SELECT id FROM agent_instances WHERE name = 'boom'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO agent_runtime \
         (instance_id, pid, start_time, restart_policy, restart_count, last_known_cause) \
         VALUES (?1, 0, 0, 'on-failure', 2, 'crashed with code 1')",
        rusqlite::params![id],
    )
    .unwrap();
    drop(conn);

    let fleet = facade.fleet().unwrap();
    let boom = fleet.iter().find(|e| e.name.as_str() == "boom").unwrap();
    assert_eq!(boom.state, LifecycleState::Failed);
    assert_eq!(
        boom.restart_count, 2,
        "the seeded restart count is surfaced"
    );
    assert_eq!(
        boom.failed_cause.as_deref(),
        Some("crashed with code 1"),
        "a failed entry must surface its cause"
    );
    // A healthy instance carries no failed cause.
    let ok = fleet.iter().find(|e| e.name.as_str() == "ok").unwrap();
    assert!(ok.failed_cause.is_none(), "a healthy entry has no cause");
}

#[test]
fn fleet_reflects_a_state_transition_on_the_next_read_freshness() {
    // Story 1-7 (Task 3, AC6 ≤2s freshness): the listing reads live persisted
    // state on every call — there is no cache — so a transition committed before
    // the read is ALWAYS reflected on the next fleet() (a single DB read, far
    // under 2s). We seed the transition directly (write the persisted state) and
    // assert the very next fleet() read reflects it — the reaper's 250ms poll only
    // makes long-lived embeddings fresh too; the read path itself is what carries
    // the guarantee. Seeding directly (rather than driving a real crash) keeps the
    // freshness assertion deterministic under coverage instrumentation.
    let state = TempDir::new().unwrap();
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade.register("svc", "mock").unwrap();

    // First read: freshly registered.
    let before = facade.fleet().unwrap();
    let entry = before.iter().find(|e| e.name.as_str() == "svc").unwrap();
    assert_eq!(entry.state, LifecycleState::Registered);

    // Commit a state transition out-of-band (a direct persisted write, standing in
    // for any committed transition), then read again WITHOUT reopening the engine.
    let conn = rusqlite::Connection::open(state.path().join("state.db")).unwrap();
    let affected = conn
        .execute(
            "UPDATE agent_instances SET state = 'stopped' WHERE name = ?1",
            ["svc"],
        )
        .unwrap();
    assert_eq!(affected, 1);

    // The next listing reflects the new state immediately (no stale cache).
    let after = facade.fleet().unwrap();
    let entry = after.iter().find(|e| e.name.as_str() == "svc").unwrap();
    assert_eq!(
        entry.state,
        LifecycleState::Stopped,
        "a committed transition must be reflected on the next listing (freshness)"
    );
}

#[test]
fn per_instance_restart_policy_defaults_to_on_failure_and_is_configurable() {
    // AC4: the effective per-instance policy defaults to `on-failure` (AD-15
    // default) and is per-instance configurable via the seed, surviving a reopen.
    let state = TempDir::new().unwrap();
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade.register("cfg", "mock").unwrap();
    assert_eq!(
        facade.instance_status("cfg").unwrap().restart_policy,
        RestartPolicy::OnFailure,
        "default policy is on-failure"
    );
    facade
        .set_restart_policy("cfg", RestartPolicy::Never)
        .unwrap();
    assert_eq!(
        facade.instance_status("cfg").unwrap().restart_policy,
        RestartPolicy::Never
    );
    drop(engine);
    // The policy seed survives a reopen; the instance stays `registered`.
    let engine2 = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let status = engine2.blocking().instance_status("cfg").unwrap();
    assert_eq!(
        status.restart_policy,
        RestartPolicy::Never,
        "seed survives reopen"
    );
    assert_eq!(status.instance.state, LifecycleState::Registered);
}

/// Count write-ahead spawn records (`agent_runtime` rows) for `name` by reading
/// the engine's SQLite DB directly — used to prove `remove` clears the record so
/// no orphan can be adopted later (AI-11). Returns 0 if the row/instance is gone.
fn spawn_record_count(state: &Path, name: &str) -> i64 {
    let conn = rusqlite::Connection::open(state.join("state.db")).unwrap();
    conn.query_row(
        "SELECT COUNT(*) FROM agent_runtime r \
         JOIN agent_instances i ON i.id = r.instance_id WHERE i.name = ?1",
        [name],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn ai11_remove_of_a_live_instance_terminates_it_and_leaves_no_orphan() {
    // AI-11: `remove` of a LIVE (running) instance must terminate its process
    // (leaving no unsupervised orphan) AND clear its write-ahead spawn record (so
    // a later engine crash cannot leave a TRUE orphan no future engine can adopt).
    // Drive the PUBLIC engine: start a long-lingering agent, capture its pid,
    // `remove --force`, then assert the process is gone and no spawn record / no
    // instance row remains.
    //
    // Temporary CI mitigation (#109): this test deadlocks uninterruptibly (D-state)
    // on the x86-64 ubuntu GitHub runner ONLY — it passes on macOS, Windows, arm64
    // Linux, and local Linux. Skip it on Linux-in-CI so #106's wins land + coverage
    // (#101) can run; #109 tracks the root-cause + un-skip. (See module docs: heavy
    // re-exec + surviving-orphan harness.)
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    facade
        .register_with_adapter(
            "victim",
            &AdapterRef::Manifest(manifest.path().to_path_buf()),
        )
        .unwrap();
    let started = facade.start("victim").unwrap();
    assert_eq!(started.state, LifecycleState::Running);

    // The process is alive and its write-ahead spawn record was committed.
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "victim"));
    assert!(pid_alive(pid), "the agent must be running before remove");
    assert_eq!(
        spawn_record_count(state.path(), "victim"),
        1,
        "a running instance has a committed spawn record"
    );

    // remove --force: the running-guard is satisfied, and the live process is
    // torn down BEFORE the row is deleted (AI-11).
    facade
        .remove("victim", RemoveDisposition::Delete, true)
        .unwrap();

    // (a) the process is gone — no unsupervised orphan left behind.
    wait_until_gone(
        pid,
        "remove of a live instance must terminate its process (no orphan)",
    );
    // (b) the instance row is gone (removed from the Fleet).
    let fleet = facade.fleet().unwrap();
    assert!(
        !fleet.iter().any(|e| e.name.as_str() == "victim"),
        "the removed instance must be gone from the Fleet"
    );
    // (c) no write-ahead spawn record remains — a later engine crash cannot leave
    // a TRUE orphan (the record the stop path cleared is what a future engine
    // would have adopted from).
    assert_eq!(
        spawn_record_count(state.path(), "victim"),
        0,
        "remove must clear the write-ahead spawn record (no adoptable orphan)"
    );

    // A fresh engine over the same state dir finds nothing to adopt and no orphan
    // process — the NFR-1 invariant holds across a restart after remove.
    drop(engine);
    let engine2 = Engine::open(Some(state.path().to_path_buf())).unwrap();
    assert!(
        !engine2
            .blocking()
            .fleet()
            .unwrap()
            .iter()
            .any(|e| e.name.as_str() == "victim"),
        "a reopened engine must not resurrect a removed instance"
    );
    assert!(!pid_alive(pid), "no orphan process may remain after remove");
}

// ---------------------------------------------------------------------------
// Story 15-2 — detached continuation: the durable Run, the seeded breach
// latch, the paused-detached release, and the stranded-paused note.
// ---------------------------------------------------------------------------

/// Whether a pid's scheduler state reads `T` (SIGSTOP-suspended) — the
/// Linux-only probe for "the child really froze / really woke". Off Linux the
/// path is absent, so the probe reports `false` and the callers' assertions
/// degrade to the durable row/transition evidence instead.
fn proc_pid_is_stopped(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| {
            stat.rsplit_once(')')
                .map(|(_, rest)| rest.split_whitespace().next() == Some("T"))
        })
        .unwrap_or(false)
}

/// The record's persisted `run_id` for an instance (NULL → None) — the
/// durable Run identity under proof.
fn record_run_id(state: &Path, name: &str) -> Option<String> {
    rusqlite::Connection::open(state.join("state.db"))
        .unwrap()
        .query_row(
            "SELECT r.run_id FROM agent_runtime r \
             JOIN agent_instances i ON i.id = r.instance_id WHERE i.name = ?1",
            [name],
            |r| r.get(0),
        )
        .optional()
        .unwrap()
        .flatten()
}

#[test]
fn a_detached_run_is_continued_across_engines_and_its_breach_fires_once() {
    // Story 15-2's headline (Fibery 205/206): a DETACHED instance is ONE Run
    // across the N commands of its life. Engine 1 (the helper, a real separate
    // process) starts `awaybud` detached under a cumulative ceiling its first
    // usage event crosses: the breach fires ONCE (recorded under the Run id
    // committed with the spawn record) and the breach action pauses it; the
    // helper's CLEAN exit then runs the paused-detached release pass, which
    // review round 1 REFINED: a BREACH pause is NOT resumed (the freeze holds
    // into the enforcement-free between-commands window) — engine 2 adopts a
    // PAUSED child and RESUMES the same Run, and its seeded latch makes the
    // recorded breach SPENT — no duplicate breach, no re-fired action. A THIRD
    // engine proves the once-per-RUN (not per-command) shape again. The
    // control leg then stops + starts the instance: a FRESH Run mints, the
    // latch resets, and the still-over-ceiling cumulative enforces again
    // under the new Run id (the unchanged genuine-restart semantics).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(
        manifest.path(),
        "svc",
        &["--emit-usage", "3", "--linger-ms", "600000"],
    );

    run_engine1("detached_budgeted_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "awaybud"));
    assert!(
        pid_alive(pid),
        "the detached agent must survive the command exit"
    );
    let first_run = record_run_id(state.path(), "awaybud").expect("the record carries the Run id");

    // Engine 2: adopt + resume the Run. The row reads `paused` — engine 1's
    // release pass FROZE the breach-paused child at ITS exit (the review
    // round 1 refinement: resuming it would run it unsupervised in the
    // enforcement-free between-commands window while the seeded latch
    // suppresses re-enforcement).
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine =
        Engine::open_with_diagnostics(Some(state.path().to_path_buf()), make_sink(&shared))
            .unwrap();
    let facade = engine.blocking();
    let status = facade.instance_status("awaybud").unwrap();
    assert_eq!(
        status.instance.state,
        LifecycleState::Paused,
        "engine 1's release pass must have left the breach-paused detached \
         child SIGSTOPped (the enforcement freeze holds between commands)"
    );
    // The Linux probe corroborates the freeze physically.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux {
        assert!(
            proc_pid_is_stopped(pid),
            "the breach-paused child must still read SIGSTOP-suspended after release"
        );
    }
    // And adoption SAYS so (AI-18): the stranded-paused note names the
    // BREACH-freeze semantics for a detached row (the next command's
    // visibility — the releasing engine's own note went to ITS stderr).
    let sink = String::from_utf8_lossy(&shared.lock().unwrap()).into_owned();
    assert!(
        sink.contains("awaybud: adopted a PAUSED instance"),
        "the stranded-paused adoption note must surface: {sink}"
    );
    assert!(
        sink.contains("paused by a BUDGET BREACH"),
        "the adoption note must name the breach-freeze semantics: {sink}"
    );
    // NO release edge was ever recorded: the only paused edge is the breach
    // itself (the BudgetExceeded cause the classifier reads).
    let events = facade.transition_events("awaybud").unwrap();
    assert!(
        !events
            .iter()
            .any(|e| e.prior_state == LifecycleState::Paused
                && e.new_state == LifecycleState::Running),
        "the breach freeze records no paused→running edge: {events:?}"
    );
    let last_pause = events
        .iter()
        .rev()
        .find(|e| e.new_state == LifecycleState::Paused)
        .expect("the breach pause edge exists");
    let cause = serde_json::to_string(&last_pause.cause).unwrap();
    assert!(
        cause.contains("budget-exceeded"),
        "the paused edge carries the budget cause the classifier reads: {cause}"
    );
    // The breach fired EXACTLY ONCE — under the RESUMED Run — and the seeded
    // latch made the adoption-time re-evaluation a no-op (Fibery 205).
    let breaches = facade.budget_breach_events("awaybud").unwrap();
    assert_eq!(
        breaches.len(),
        1,
        "one breach per Run, not per command: {breaches:?}"
    );
    assert_eq!(breaches[0].run_id, first_run);
    // Per-run usage CONTINUED (Fibery 206): the current-Run totals are scoped
    // to the RESUMED Run and are non-zero in this LATER command.
    let fleet = facade.fleet().unwrap();
    let entry = fleet.iter().find(|e| e.name.as_str() == "awaybud").unwrap();
    assert_eq!(
        entry.supervision,
        Some(Supervision::Detached),
        "the Fleet indicator must read detached for the live detached record"
    );
    assert!(
        entry.usage.current_run_input_tokens >= 1,
        "the current-Run totals must carry the RESUMED Run's committed usage: {:?}",
        entry.usage
    );
    // The record still names the SAME Run — engine 2 resumed, never re-minted.
    assert_eq!(
        record_run_id(state.path(), "awaybud").as_deref(),
        Some(first_run.as_str())
    );

    // Engine 3: a second intervening command changes nothing (once per RUN)
    // — including at ITS release: the breach freeze holds again (the row
    // still reads paused; still no release edge).
    drop(engine);
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let breaches = facade.budget_breach_events("awaybud").unwrap();
    assert_eq!(
        breaches.len(),
        1,
        "a third command must not re-fire the spent breach: {breaches:?}"
    );
    assert_eq!(
        facade.instance_status("awaybud").unwrap().instance.state,
        LifecycleState::Paused,
        "the breach freeze holds across every intervening command"
    );
    assert_eq!(
        record_run_id(state.path(), "awaybud").as_deref(),
        Some(first_run.as_str())
    );

    // CONTROL LEG (the genuine-restart semantics, unchanged): stop + start
    // DETACHED again → a FRESH Run mints, the latch resets, and the cumulative
    // total (still over the ceiling) enforces again under the NEW Run id.
    facade
        .stop("awaybud", Some(Duration::from_secs(5)))
        .unwrap();
    wait_until_gone(pid, "stop must terminate the detached agent");
    let fleet = facade.fleet().unwrap();
    let entry = fleet.iter().find(|e| e.name.as_str() == "awaybud").unwrap();
    assert_eq!(
        entry.supervision, None,
        "a STOPPED instance (record cleared) must never imply supervised"
    );
    facade.start_detached("awaybud").unwrap();
    let second_run =
        record_run_id(state.path(), "awaybud").expect("the fresh start persists a fresh Run id");
    assert_ne!(
        first_run, second_run,
        "a genuine restart mints a FRESH Run (the latch resets with it)"
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let breaches = facade.budget_breach_events("awaybud").unwrap();
        if breaches.len() == 2 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the still-over-ceiling cumulative must enforce again under the \
             fresh Run: {breaches:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let breaches = facade.budget_breach_events("awaybud").unwrap();
    assert_eq!(breaches[1].run_id, second_run);
    // Teardown: stop the instance (breach-paused under the fresh Run; the
    // stop ladder reaches the suspended child).
    facade
        .stop("awaybud", Some(Duration::from_secs(5)))
        .unwrap();
}

#[test]
fn adopting_an_over_budget_run_with_no_recorded_breach_fires_at_adoption() {
    // AI-44's crash-gap leg, made durable by story 15-2: the usage is
    // committed under the RESUMED Run but the breach was NEVER recorded
    // (engine 1 ran un-budgeted; the budget is armed only afterward). The
    // next adoption's re-evaluation MUST fire — record under the RESUMED Run
    // id + the configured pause action — proving the seeded latch never
    // silences a genuinely un-recorded crossing.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(
        manifest.path(),
        "svc",
        &["--emit-usage", "1", "--linger-ms", "600000"],
    );

    // Engine 1 (the helper): detached, ONE usage event (30 tokens), NO budget.
    run_engine1("detached_plain_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "away"));
    assert!(pid_alive(pid));
    let run = record_run_id(state.path(), "away").expect("the record carries the Run id");

    // Engine 2 (no budget yet): adopt + resume, then release it.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    assert!(
        facade.budget_breach_events("away").unwrap().is_empty(),
        "no breach exists yet (the budget was never armed)"
    );
    let config = engine
        .agent_home(&hekma_engine::InstanceName::new("away").unwrap())
        .join(hekma_engine::paths::INSTANCE_CONFIG_FILE);
    drop(engine);
    // Arm the ceiling while NO engine supervises the agent — a hand edit of
    // the instance config between hosts. (Since story 21-6 a `config set`
    // through a supervising engine breaches AT ONCE on a ceiling at or
    // below the usage, so the un-recorded crossing this leg proves can only
    // arise when no engine evaluated the write.)
    let existing = std::fs::read_to_string(&config).unwrap_or_default();
    assert!(!existing.contains("[budget"), "{existing}");
    std::fs::write(
        &config,
        format!(
            "{existing}\n[budget]\nbreach_action = \"pause\"\n\n[budget.tokens]\ncumulative = 15\n"
        ),
    )
    .unwrap();

    // Engine 3: adopt → re-evaluate → the crash-gap breach FIRES, under the
    // RESUMED Run id, with the (default) pause action.
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    let breaches = facade.budget_breach_events("away").unwrap();
    assert_eq!(
        breaches.len(),
        1,
        "the adoption-time re-evaluation must fire for an un-recorded crossing: {breaches:?}"
    );
    assert_eq!(
        breaches[0].run_id, run,
        "the crash-gap breach is recorded under the RESUMED Run id"
    );
    assert_eq!(breaches[0].action.as_str(), "pause");
    assert_eq!(
        facade.instance_status("away").unwrap().instance.state,
        LifecycleState::Paused,
        "the breach pause lands through the normal lifecycle path"
    );
    // The child really suspended (Linux probe; the row + transition carry the
    // fact everywhere else).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux {
        assert!(
            proc_pid_is_stopped(pid),
            "the breach-paused child must read SIGSTOP-suspended"
        );
    }
    // Dropping engine 3 runs the release pass: detached + BREACH-paused →
    // review round 1's FREEZE (the enforcement hold continues into the
    // between-commands window; no SIGCONT, no paused→running edge) — surfaced
    // by the next adoption's stranded-paused note.
    drop(engine);
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    assert_eq!(
        facade.instance_status("away").unwrap().instance.state,
        LifecycleState::Paused,
        "the release pass must leave the breach-paused detached child frozen"
    );
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux {
        assert!(
            proc_pid_is_stopped(pid),
            "the breach-paused child must stay SIGSTOP-suspended after release"
        );
    }
    let events = facade.transition_events("away").unwrap();
    assert!(
        !events
            .iter()
            .any(|e| e.prior_state == LifecycleState::Paused
                && e.new_state == LifecycleState::Running),
        "the breach freeze records no paused→running edge: {events:?}"
    );
    facade.stop("away", Some(Duration::from_secs(5))).unwrap();
    wait_until_gone(pid, "stop must terminate the frozen detached agent");
}

#[test]
fn adopting_a_stranded_paused_detached_row_keeps_it_paused_and_names_it() {
    // Fibery 178: an engine DIED mid-pause of a DETACHED child — the row is
    // `paused`, the child SIGSTOPped, and nobody supervises it. The next
    // adoption must keep it paused (the pinned AI-7 stays-paused contract —
    // adoption NEVER auto-resumes) and SURFACE the stranded-paused state with
    // the release semantics named. Releasing THAT engine then heals the strand
    // (SIGCONT + paused→running at its exit) — never stranded frozen forever.
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "svc", &["--linger-ms", "600000"]);

    run_engine1("detached_paused_crash", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "strand"));
    assert!(
        pid_alive(pid),
        "the paused detached child survives the crash"
    );
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux {
        assert!(
            proc_pid_is_stopped(pid),
            "premise: the stranded child is SIGSTOP-suspended"
        );
    }

    // Adopt with the sink installed from the first moment.
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine =
        Engine::open_with_diagnostics(Some(state.path().to_path_buf()), make_sink(&shared))
            .unwrap();
    let facade = engine.blocking();
    // The pinned AI-7 contract: adoption keeps the row PAUSED.
    assert_eq!(
        facade.instance_status("strand").unwrap().instance.state,
        LifecycleState::Paused,
        "adoption must keep a stranded paused row paused (AI-7)"
    );
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux {
        assert!(proc_pid_is_stopped(pid), "the child stays suspended");
    }
    // And SAYS so (AI-18): the stranded-paused note names the instance, the
    // never-auto-resumes contract, the resume path, and — for a detached row —
    // the release-at-exit semantics.
    let sink = String::from_utf8_lossy(&shared.lock().unwrap()).into_owned();
    assert!(
        sink.contains("strand: adopted a PAUSED instance"),
        "the stranded-paused adoption note must surface: {sink}"
    );
    assert!(
        sink.contains("adoption never auto-resumes"),
        "the note must state the stays-paused contract: {sink}"
    );
    // Cites int-02fxwp#ac6.
    assert!(
        sink.contains("wakes a signal-paused child (SIGCONT) and moves the row to running"),
        "the detached variant must name the release-at-exit semantics: {sink}"
    );
    assert!(
        sink.contains("a normal stop of its host stops it"),
        "the detached variant must name what a host stop does: {sink}"
    );
    // The OPERATOR variant must NOT read as the breach freeze (review round
    // 1's distinction, pinned both ways across the e2e pair).
    assert!(
        !sink.contains("paused by a BUDGET BREACH"),
        "an operator pause must never read as the breach freeze: {sink}"
    );

    // Releasing THIS engine heals the strand: SIGCONT + paused→running.
    drop(engine);
    let engine = Engine::open(Some(state.path().to_path_buf())).unwrap();
    let facade = engine.blocking();
    assert_eq!(
        facade.instance_status("strand").unwrap().instance.state,
        LifecycleState::Running,
        "the release pass must heal the stranded paused row at engine exit"
    );
    if hekma_engine::OsId::current() == hekma_engine::OsId::Linux {
        assert!(!proc_pid_is_stopped(pid), "the child woke at release");
    }
    let events = facade.transition_events("strand").unwrap();
    let release = events
        .iter()
        .find(|e| e.prior_state == LifecycleState::Paused && e.new_state == LifecycleState::Running)
        .expect("the heal edge must be recorded");
    let cause = serde_json::to_string(&release.cause).unwrap();
    assert!(
        cause.contains("detached-resumed"),
        "the heal edge carries the dedicated cause: {cause}"
    );
    facade.stop("strand", Some(Duration::from_secs(5))).unwrap();
    wait_until_gone(pid, "stop must terminate the healed detached child");
}

#[test]
fn a_pre_v9_spawn_record_mints_a_run_once_persists_it_and_notes_it_once() {
    // The I/O matrix's pre-v9 row: a record whose run_id column reads NULL
    // (written before the v9 migration) is adopted by a v9 engine → the id is
    // MINTED (the back-compat default), PERSISTED back onto the record, and
    // noted — ONCE. The next command RESUMES that minted id (no second mint,
    // no second note).
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }
    if is_linux_ci() {
        return;
    }
    let state = TempDir::new().unwrap();
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(
        manifest.path(),
        "svc",
        &["--emit-usage", "1", "--linger-ms", "600000"],
    );

    run_engine1("detached_plain_survivor", state.path(), manifest.path());
    let pid = wait_for_agent_pid(&agent_log_path(state.path(), "away"));
    assert!(pid_alive(pid));
    // Fabricate the pre-v9 record: NULL the run_id column in place.
    rusqlite::Connection::open(state.path().join("state.db"))
        .unwrap()
        .execute(
            "UPDATE agent_runtime SET run_id = NULL \
             WHERE instance_id = (SELECT id FROM agent_instances WHERE name = 'away')",
            [],
        )
        .unwrap();
    assert_eq!(record_run_id(state.path(), "away"), None);

    // The adopting engine mints + persists + notes — once.
    let shared = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine =
        Engine::open_with_diagnostics(Some(state.path().to_path_buf()), make_sink(&shared))
            .unwrap();
    let sink = String::from_utf8_lossy(&shared.lock().unwrap()).into_owned();
    assert_eq!(
        sink.matches("predates durable Run ids").count(),
        1,
        "the pre-v9 mint note fires exactly once: {sink}"
    );
    let minted = record_run_id(state.path(), "away").expect("the mint is persisted");
    assert!(!minted.is_empty());
    drop(engine);

    // The NEXT command resumes the minted id — no second mint, no second note.
    let shared2 = Arc::new(Mutex::new(Vec::<u8>::new()));
    let engine =
        Engine::open_with_diagnostics(Some(state.path().to_path_buf()), make_sink(&shared2))
            .unwrap();
    let facade = engine.blocking();
    let sink2 = String::from_utf8_lossy(&shared2.lock().unwrap()).into_owned();
    assert!(
        !sink2.contains("predates durable Run ids"),
        "the mint note must be one-time (the id resumed): {sink2}"
    );
    assert_eq!(
        record_run_id(state.path(), "away").as_deref(),
        Some(minted.as_str())
    );
    facade.stop("away", Some(Duration::from_secs(5))).unwrap();
    wait_until_gone(pid, "stop must terminate the detached agent");
}

/// Story 15-2 (M2 CI fix, OS-uniform half): the SESSION supervision
/// composition — a live NON-DETACHED spawn under THIS engine reads
/// `Some(Supervision::Session)`, and the record's clear at stop returns the
/// field to its absent state. This in-process proof runs on EVERY OS (the
/// child lives exactly as long as this engine session — no cross-command
/// survival needed); the cross-command session surface (list/show/--json)
/// is the CLI leg, Unix-only by the documented NFR-1 Windows semantics.
#[test]
fn a_live_session_bound_spawn_reads_session_supervision_in_process() {
    let base = TempDir::new().unwrap();
    let shared: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
    let engine = Engine::open_with_diagnostics(Some(base.path().to_path_buf()), make_sink(&shared))
        .expect("engine open");
    let name = "sessy-inprocess";
    let manifest = TempDir::new().unwrap();
    write_fake_manifest(manifest.path(), "fake", &["--linger-ms", "600000"]);
    engine
        .blocking()
        .register_with_adapter(name, &AdapterRef::Manifest(manifest.path().to_path_buf()))
        .expect("register the fake instance");
    let started = engine.blocking().start(name).expect("start");
    assert_eq!(started.state, LifecycleState::Running);

    let entry = engine.blocking().fleet_entry(name).expect("fleet entry");
    assert_eq!(
        entry.supervision,
        Some(Supervision::Session),
        "a live session-bound spawn reads Session: {:?}",
        entry.supervision
    );

    let stopped = engine
        .blocking()
        .stop(name, Some(Duration::from_secs(5)))
        .expect("stop");
    assert_eq!(stopped.state, LifecycleState::Stopped);
    let entry = engine.blocking().fleet_entry(name).expect("fleet entry");
    assert_eq!(
        entry.supervision, None,
        "the stopped record never implies supervised"
    );
}
