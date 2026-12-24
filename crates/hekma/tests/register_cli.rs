//! `hekma agent register` with `--command`, `--args` and `--set` (the agent
//! and its config in one step), and `hekma agent kinds`.
//!
//! Every OS: nothing is started, so no agent needs to be installed.

mod helpers;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use helpers::{run_hekma_agent, run_hekma_agent_with_env, stop_host, KtRun, TestContext};

/// Stops the state root's auto-started host on drop.
struct HostGuard<'a>(&'a Path);

impl Drop for HostGuard<'_> {
    fn drop(&mut self) {
        stop_host(self.0);
    }
}

fn both(run: &KtRun) -> String {
    format!("{}\n{}", run.stdout, run.stderr)
}

/// One line, however the error block wrapped it.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn json(run: &KtRun) -> serde_json::Value {
    serde_json::from_str(&run.stdout).unwrap_or_else(|err| panic!("{err}: {}", both(run)))
}

#[test]
fn one_command_registers_and_configures_an_agent() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // `--args` takes a value that starts with a dash, and `--command` alone
    // means the acp kind.
    let run = hekma(&[
        "agent",
        "register",
        "pilot",
        "--command",
        "copilot",
        "--args",
        "--acp --stdio",
        "--set",
        "labels.team=core",
        "--set",
        "agent.token=value=with=equals",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    assert!(run.stdout.contains("pilot (acp)"), "{}", run.stdout);
    assert!(
        run.stdout
            .contains("config: acp.command, acp.args, labels.team, agent.token"),
        "{}",
        run.stdout
    );
    // The keys are printed, never a value: one may be a secret.
    assert!(!both(&run).contains("with=equals"), "{}", both(&run));

    for (key, value) in [
        ("acp.command", "copilot"),
        ("acp.args", "--acp --stdio"),
        ("labels.team", "core"),
        ("agent.token", "value=with=equals"),
    ] {
        let run = hekma(&["agent", "config", "get", "pilot", key]);
        assert!(run.stdout.contains(value), "{key}: {}", both(&run));
    }

    // A limit nothing would count is written, and said so on stderr; the
    // `--json` document keeps its shape.
    let run = hekma(&[
        "agent",
        "register",
        "coder",
        "--kind",
        "acp",
        "--command",
        "opencode",
        "--set",
        "budget.tokens.cumulative=500000",
        "--json",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let document = json(&run);
    assert_eq!(document["verb"], "register");
    assert_eq!(
        document["instance"]["budget"]["cumulative_limit"], 500_000,
        "{document}"
    );
    assert!(document.get("config_warnings").is_none(), "{document}");
    assert!(
        flat(&run.stderr).contains("this limit never triggers"),
        "{}",
        run.stderr
    );

    // An executable known not to speak ACP is registered with a warning.
    let run = hekma(&["agent", "register", "cc", "--command", "claude"]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let stderr = flat(&run.stderr);
    assert!(stderr.contains("does not speak ACP itself"), "{stderr}");
    assert!(stderr.contains("claude-agent-acp"), "{stderr}");

    // The arguments inside the command's quotes: said at once, with the fix.
    let run = hekma(&["agent", "register", "one", "--command", "opencode acp"]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    assert!(
        flat(&run.stderr).contains("hekma agent config set one acp.args \"acp\""),
        "{}",
        run.stderr
    );
}

#[test]
fn a_registration_that_is_refused_leaves_nothing() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);

    let cases: &[(&[&str], i32, &str)] = &[
        (
            &["--command", "opencode", "--set", "nope.key=1"],
            2,
            "nope.key",
        ),
        (
            &[
                "--command",
                "opencode",
                "--set",
                "budget.breach_action=block",
            ],
            1,
            "metering.upstream_base_url",
        ),
        (
            &["--command", "opencode", "--set", "acp.command=other"],
            2,
            "'acp.command' is given twice",
        ),
        (
            &["--kind", "mock", "--command", "opencode"],
            2,
            "--command is for the acp kind",
        ),
        (
            &["--command", "opencode", "--set", "no-equals-sign"],
            2,
            "expected KEY=VALUE",
        ),
        (
            &[
                "--command",
                "opencode",
                "--set",
                "agent.a.b=1",
                "--set",
                "agent.a=2",
            ],
            2,
            "'agent.a.b' and 'agent.a' cannot both hold a value",
        ),
        (&["--command", " "], 2, "--command is empty"),
        (&["--kind", "acp", "--args", "acp"], 2, "--command"),
        (
            &["--manifest", "./x", "--command", "opencode"],
            2,
            "cannot be used with",
        ),
        (&[], 2, "--command"),
        // A name people try as a kind gets the whole command back.
        (
            &["--kind", "opencode"],
            2,
            "hekma agent register bad --command opencode --args acp",
        ),
        (&["--kind", "codex"], 2, "third-party adapter"),
        (&["--kind", "nope"], 2, "acp, claude, hermes, mock"),
    ];
    for (flags, code, needle) in cases {
        let mut args = vec!["agent", "register", "bad"];
        args.extend_from_slice(flags);
        // Wide enough that no needle is split between two lines.
        let run =
            run_hekma_agent_with_env(&args, &ctx.project_dir, state_dir, &[("COLUMNS", "200")]);
        assert_eq!(run.code, Some(*code), "{flags:?}: {}", both(&run));
        assert!(
            flat(&run.stderr).contains(needle),
            "{flags:?}: no `{needle}` in {}",
            run.stderr
        );
        assert!(!state_dir.join("agents").join("bad").exists(), "{flags:?}");
    }
    let run = run_hekma_agent(&["agent", "list", "--json"], &ctx.project_dir, state_dir);
    assert_eq!(json(&run)["instances"], serde_json::json!([]));
}

/// A stand-in for a 0.13.0 Service Host: it registers (ignoring `config`, so
/// its answer carries no `config_warnings`), takes each config write unless it
/// names `refused`, and records `METHOD path body` of every request.
fn older_host(refused: &'static str) -> (std::net::SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            let _ = reader.read_line(&mut request_line);
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0u8; length];
            let _ = reader.read_exact(&mut body);
            let body = String::from_utf8_lossy(&body).into_owned();
            let request = request_line.trim_end_matches("HTTP/1.1\r\n").trim();
            let (status, answer) = if request.starts_with("GET /v0/version") {
                (200, r#"{"api":"hekma-control-api"}"#.to_string())
            } else {
                log.lock().unwrap().push(format!("{request} {body}"));
                if request.starts_with("POST") {
                    // No `config_warnings`, and no row: the CLI reads that
                    // from the state directory then.
                    (201, r#"{"schema_version":1}"#.to_string())
                } else if request.starts_with("PUT") && body.contains(refused) {
                    (
                        400,
                        r#"{"error":{"kind":"invalid_body","message":"that key is refused"}}"#
                            .to_string(),
                    )
                } else {
                    (200, r#"{"warnings":["mind the gap"]}"#.to_string())
                }
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
        }
    });
    (addr, seen)
}

fn discover(state_dir: &Path, addr: std::net::SocketAddr) {
    hekma_host::write_discovery(
        state_dir,
        &hekma_host::Discovery {
            schema_version: hekma_host::DISCOVERY_SCHEMA_VERSION,
            pid: 4242,
            addr,
            token: "ab".repeat(32),
            hekma_version: env!("CARGO_PKG_VERSION").to_string(),
            autostarted: true,
            metering_proxy_url: None,
            metering_proxy_public_url: None,
        },
    )
    .unwrap();
}

#[test]
fn an_older_host_is_configured_key_by_key_and_undone_when_one_is_refused() {
    let ctx = TestContext::new();
    let args = [
        "agent",
        "register",
        "coder",
        "--command",
        "opencode",
        "--args",
        "acp",
    ];

    // Accepted: one write per entry, in order, with each write's warnings.
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    hekma_engine::Engine::open(Some(state_dir.to_path_buf()))
        .unwrap()
        .blocking()
        .register("coder", "acp")
        .unwrap();
    let (addr, seen) = older_host("nothing is refused");
    discover(state_dir, addr);
    let run = run_hekma_agent(&args, &ctx.project_dir, state_dir);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    assert!(run.stdout.contains("config: acp.command, acp.args"));
    assert_eq!(
        run.stderr.matches("mind the gap").count(),
        2,
        "{}",
        run.stderr
    );
    let requests = seen.lock().unwrap().clone();
    assert_eq!(requests.len(), 3, "{requests:?}");
    assert!(requests[0].starts_with("POST /v0/instances "));
    assert!(requests[1].starts_with("PUT /v0/instances/coder/config "));
    assert!(requests[1].contains("acp.command") && requests[2].contains("acp.args"));

    // Refused half-way: the registration is undone. The home goes with it,
    // unless it was there before this command.
    for (kept, disposition) in [(false, "delete"), (true, "retain")] {
        let state = TestContext::new();
        let state_dir = state.project_dir.as_path();
        if kept {
            std::fs::create_dir_all(state_dir.join("agents").join("coder")).unwrap();
        }
        let (addr, seen) = older_host("acp.args");
        discover(state_dir, addr);
        let run = run_hekma_agent(&args, &ctx.project_dir, state_dir);
        assert!(!run.success, "{}", both(&run));
        assert!(run.stderr.contains("that key is refused"), "{}", run.stderr);
        assert!(!run.stdout.contains("Registered"), "{}", run.stdout);
        let last = seen.lock().unwrap().last().unwrap().clone();
        assert!(
            last.starts_with(&format!(
                "DELETE /v0/instances/coder?disposition={disposition}"
            )),
            "{last}"
        );
    }
}

#[test]
fn kinds_lists_what_register_accepts_without_a_host() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let hekma = |args: &[&str], path: &str| {
        run_hekma_agent_with_env(
            args,
            &ctx.project_dir,
            state_dir,
            &[("PATH", path), ("COLUMNS", "100")],
        )
    };

    // An empty PATH finds none of them; a directory holding one finds that one.
    let bin = ctx.project_dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let empty = bin.to_string_lossy().into_owned();
    let run = hekma(&["agent", "kinds", "--json"], &empty);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let document = json(&run);
    assert_eq!(document["schema_version"], 1);
    let kinds: Vec<&str> = document["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kind| kind["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, hekma_engine::NATIVE_KINDS);
    let agents = document["acp_agents"].as_array().unwrap();
    assert!(agents.iter().all(|agent| agent["on_path"] == false));

    // Both names, so the same files work where PATHEXT decides.
    for file in ["goose", "goose.exe"] {
        std::fs::write(bin.join(file), "").unwrap();
    }
    let run = hekma(&["agent", "kinds", "--json"], &empty);
    for agent in json(&run)["acp_agents"].as_array().unwrap() {
        assert_eq!(agent["on_path"], agent["id"] == "goose", "{agent}");
    }

    // The table.
    let run = hekma(&["agent", "kinds"], &empty);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    for needle in ["acp", "hermes", "mock", "claude-agent-acp", "start only"] {
        assert!(run.stdout.contains(needle), "{needle}: {}", run.stdout);
    }

    // `register --help` names the same agents and commands.
    let help = flat(&hekma(&["agent", "register", "--help"], &empty).stdout);
    for agent in agents {
        let name = agent["name"].as_str().unwrap();
        let mut line = format!("{name} --command {}", agent["command"].as_str().unwrap());
        if let Some(args) = agent["args"].as_str().filter(|args| !args.is_empty()) {
            line.push_str(&format!(" --args {args}"));
        }
        assert!(help.contains(&line), "`{line}` is not in {help}");
    }
    for kind in kinds {
        assert!(help.contains(kind), "{kind}");
    }
    // Reading the list starts no host.
    assert!(!state_dir.join("control.json").exists());
}
