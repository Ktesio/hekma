//! `hekma agent start <name> --open`: pre-flight refusals (unsupported agents
//! and non-terminal invocations start nothing), flag conflicts, and full
//! end-to-end PTY launch against a fake `opencode` executable exercising both
//! `provider.custody=off` (metered calls through Hekma's proxy counted on the
//! Usage Ledger) and `provider.custody=on` (child Run Key in `OPENAI_API_KEY`
//! + `HEKMA_RUN_KEY`, ambient provider key stripped, child Run closed on exit).

mod helpers;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use helpers::{run_hekma_agent, run_hekma_agent_with_env, stop_host, KtRun, TestContext};

struct HostGuard<'a>(&'a Path);

impl Drop for HostGuard<'_> {
    fn drop(&mut self) {
        stop_host(self.0);
    }
}

fn both(run: &KtRun) -> String {
    format!("{}\n{}", run.stdout, run.stderr)
}

fn json(run: &KtRun) -> serde_json::Value {
    serde_json::from_str(&run.stdout).unwrap_or_else(|err| panic!("{err}: {}", both(run)))
}

#[test]
fn open_flag_conflicts_and_preflight_refusals_start_nothing() {
    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);
    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // Flag conflicts (exit 2).
    for bad in [
        &["agent", "start", "x", "--open", "--detach"][..],
        &["agent", "start", "x", "--open", "--json"][..],
        &["agent", "start", "x", "--open", "--follow"][..],
    ] {
        let run = hekma(bad);
        assert_eq!(run.code, Some(2), "{bad:?}: {}", both(&run));
    }

    // Register unsupported agents (`mock` and a custom unknown `acp` agent)
    // plus supported profiles (`claude-agent-acp` and `opencode`).
    let run = hekma(&["agent", "register", "m1", "--kind", "mock"]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let run = hekma(&[
        "agent",
        "register",
        "custom",
        "--command",
        "my-custom-acp-bot",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let run = hekma(&["agent", "register", "cc", "--command", "claude-agent-acp"]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let run = hekma(&[
        "agent",
        "register",
        "oc",
        "--command",
        "opencode",
        "--args",
        "acp",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));

    // Unsupported kind -> exit 5 before starting.
    let run = hekma(&["agent", "start", "m1", "--open"]);
    assert_eq!(run.code, Some(5), "{}", both(&run));
    assert!(
        run.stderr.contains("hekma::agent::open_unsupported"),
        "{}",
        both(&run)
    );
    assert_eq!(
        json(&hekma(&["agent", "show", "m1", "--json"]))["instance"]["state"],
        "registered"
    );

    // Unknown custom ACP agent -> exit 5 before starting.
    let run = hekma(&["agent", "start", "custom", "--open"]);
    assert_eq!(run.code, Some(5), "{}", both(&run));
    assert!(
        run.stderr.contains("hekma::agent::open_unsupported"),
        "{}",
        both(&run)
    );
    assert_eq!(
        json(&hekma(&["agent", "show", "custom", "--json"]))["instance"]["state"],
        "registered"
    );

    // Supported `claude-agent-acp` profile passes profile check and hits terminal check (exit 2).
    let run = run_hekma_agent_with_env(
        &["agent", "start", "cc", "--open"],
        &ctx.project_dir,
        state_dir,
        &[("CI", "")],
    );
    assert_eq!(run.code, Some(2), "{}", both(&run));
    assert!(
        run.stderr.contains("hekma::agent::open_needs_terminal"),
        "{}",
        both(&run)
    );
    assert_eq!(
        json(&hekma(&["agent", "show", "cc", "--json"]))["instance"]["state"],
        "registered"
    );

    // Piped stdin/stdout on an opencode agent -> exit 2 before starting.
    let run = run_hekma_agent_with_env(
        &["agent", "start", "oc", "--open"],
        &ctx.project_dir,
        state_dir,
        &[("CI", "")],
    );
    assert_eq!(run.code, Some(2), "{}", both(&run));
    assert!(
        run.stderr.contains("hekma::agent::open_needs_terminal"),
        "{}",
        both(&run)
    );
    assert_eq!(
        json(&hekma(&["agent", "show", "oc", "--json"]))["instance"]["state"],
        "registered"
    );
}

/// Start a tiny HTTP stand-in model server that requires `Bearer <expected_key>`
/// and returns a valid OpenAI chat completion with fixed usage counts.
fn start_standin_server(expected_key: &'static str) -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_clone = Arc::clone(&hits);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let hits = Arc::clone(&hits_clone);
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]);
                let ok_auth = head.lines().any(|l| {
                    l.to_ascii_lowercase().starts_with("authorization:")
                        && l.contains(&format!("Bearer {expected_key}"))
                });
                let (status, body) = if ok_auth {
                    hits.fetch_add(1, Ordering::SeqCst);
                    (
                        "200 OK",
                        r#"{"id":"chatcmpl-open","object":"chat.completion","model":"m1","choices":[{"index":0,"message":{"role":"assistant","content":"hi"},"finish_reason":"stop"}],"usage":{"prompt_tokens":77,"completion_tokens":23,"total_tokens":100}}"#,
                    )
                } else {
                    ("401 Unauthorized", r#"{"error":"bad key"}"#)
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            });
        }
    });
    (port, hits)
}

/// Run a command inside a real Unix PTY via `python3`, returning `(exit_code, output)`.
fn run_in_pty(bin: &Path, args: &[&str], cwd: &Path, envs: &[(&str, &str)]) -> (i32, String) {
    let py = r#"
import os, pty, select, subprocess, sys, time
master, slave = pty.openpty()
cmd = sys.argv[1:]
p = subprocess.Popen(cmd, stdin=slave, stdout=slave, stderr=slave, close_fds=True)
os.close(slave)
out = bytearray()
while True:
    r, _, _ = select.select([master], [], [], 0.1)
    if r:
        try:
            chunk = os.read(master, 4096)
            if not chunk:
                break
            out.extend(chunk)
        except OSError:
            break
    if p.poll() is not None:
        # Drain remaining output
        while True:
            r, _, _ = select.select([master], [], [], 0.05)
            if not r:
                break
            try:
                chunk = os.read(master, 4096)
                if not chunk:
                    break
                out.extend(chunk)
            except OSError:
                break
        break
os.close(master)
sys.stdout.buffer.write(out)
sys.exit(p.wait())
"#;
    let mut cmd = Command::new("python3");
    cmd.arg("-c").arg(py).arg(bin).args(args).current_dir(cwd);
    cmd.env_remove("CI");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let output = cmd.output().expect("python3 pty runner");
    let code = output.status.code().unwrap_or(-1);
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (code, text)
}

#[test]
fn start_open_launches_opencode_on_same_session_with_metering_and_custody_unix() {
    if hekma_engine::OsId::current() == hekma_engine::OsId::Windows {
        return;
    }

    let ctx = TestContext::new();
    let state = TestContext::new();
    let state_dir = state.project_dir.as_path();
    let _host = HostGuard(state_dir);
    let hekma_path = Path::new(env!("CARGO_BIN_EXE_hekma"));
    let fake_acp = hekma_conformance::fake_acp_agent_bin();

    // Build a fake `opencode` executable:
    // - `opencode acp` -> execs `fake_acp_agent --mode chunky`
    // - `opencode --standalone ...` -> writes args, cwd, and selected env to
    //   FAKE_OPEN_CAPTURE, optionally POSTs to $OPENAI_BASE_URL/chat/completions
    //   using $OPENAI_API_KEY, and exits with FAKE_OPEN_EXIT (default 0).
    let bin_dir = ctx.project_dir.join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let fake_opencode = bin_dir.join("opencode");
    let script = format!(
        r#"#!/usr/bin/env python3
import json, os, sys, urllib.request
if len(sys.argv) >= 2 and sys.argv[1] == "acp":
    os.execv({fake_acp:?}, [{fake_acp:?}, "--mode", "chunky"])
capture = os.environ.get("FAKE_OPEN_CAPTURE")
if capture:
    data = {{
        "argv": sys.argv[1:],
        "cwd": os.getcwd(),
        "OPENAI_BASE_URL": os.environ.get("OPENAI_BASE_URL"),
        "OPENAI_API_KEY": os.environ.get("OPENAI_API_KEY"),
        "HEKMA_RUN_KEY": os.environ.get("HEKMA_RUN_KEY"),
        "ANTHROPIC_API_KEY": os.environ.get("ANTHROPIC_API_KEY"),
        "OPENCODE_CONFIG_CONTENT": os.environ.get("OPENCODE_CONFIG_CONTENT"),
        "TOOL_TOKEN": os.environ.get("TOOL_TOKEN"),
    }}
    with open(capture, "w") as f:
        json.dump(data, f)
if os.environ.get("FAKE_OPEN_CALL") == "1" and os.environ.get("OPENAI_BASE_URL"):
    url = os.environ["OPENAI_BASE_URL"].rstrip("/") + "/chat/completions"
    req = urllib.request.Request(
        url,
        data=b'{{"model":"m1","messages":[]}}',
        headers={{
            "Content-Type": "application/json",
            "Authorization": "Bearer " + os.environ.get("OPENAI_API_KEY", ""),
        }},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        resp.read()
sys.exit(int(os.environ.get("FAKE_OPEN_EXIT", "0")))
"#,
        fake_acp = fake_acp.to_string_lossy()
    );
    std::fs::write(&fake_opencode, script).unwrap();
    Command::new("chmod")
        .args(["+x", fake_opencode.to_str().unwrap()])
        .status()
        .unwrap();

    // Stand-in HTTP model server + secrets file.
    const OPT_OUT_KEY: &str = "sk-open-optout-real-key-42";
    const CUSTODY_KEY: &str = "sk-open-custody-secret-99";
    let (standin_port, hits) = start_standin_server(OPT_OUT_KEY);
    let secrets_file = state_dir.join("secrets.toml");
    std::fs::write(
        &secrets_file,
        format!(
            "OPT_OUT_KEY = \"{OPT_OUT_KEY}\"\n\
             CUSTODY_KEY = \"{CUSTODY_KEY}\"\n\
             TOOL_SECRET = \"tool-secret-from-file\"\n\
             [custody.CUSTODY_KEY]\n\
             origins = [\"https://api.openai.com\"]\n\
             paths = [\"/v1/chat/completions\"]\n"
        ),
    )
    .unwrap();
    Command::new("chmod")
        .args(["600", secrets_file.to_str().unwrap()])
        .status()
        .unwrap();

    let hekma = |args: &[&str]| run_hekma_agent(args, &ctx.project_dir, state_dir);

    // ---- Case A: metered with provider.custody=off ----
    let capture_a = ctx.project_dir.join("capture-a.json");
    let run = hekma(&[
        "agent",
        "register",
        "oc-optout",
        "--command",
        fake_opencode.to_str().unwrap(),
        "--args",
        "acp",
        "--set",
        &format!("metering.upstream_base_url=http://127.0.0.1:{standin_port}/v1"),
        "--set",
        "provider.api_key=secret:OPT_OUT_KEY",
        "--set",
        "provider.custody=off",
        "--set",
        &format!("agent.FAKE_OPEN_CAPTURE={}", capture_a.display()),
        "--set",
        "agent.FAKE_OPEN_CALL=1",
        "--set",
        "agent.OPENCODE_CONFIG_CONTENT={\"model\":\"metered/m1\"}",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));

    let (code, pty_out) = run_in_pty(
        hekma_path,
        &["agent", "start", "oc-optout", "--open"],
        &ctx.project_dir,
        &[
            ("HEKMA_STATE_DIR", state_dir.to_str().unwrap()),
            ("HEKMA_NO_UPDATE_CHECK", "1"),
            ("NO_COLOR", "1"),
        ],
    );
    assert_eq!(code, 0, "pty output:\n{pty_out}");
    assert!(
        pty_out.contains("oc-optout is still running"),
        "expected still-running reminder:\n{pty_out}"
    );

    let cap_a: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&capture_a).unwrap()).unwrap();
    let show_a = json(&hekma(&["agent", "show", "oc-optout", "--json"]));
    let agent_home_a = show_a["instance"]["agent_home"].as_str().unwrap();
    let argv_a = cap_a["argv"].as_array().unwrap();
    assert_eq!(argv_a[0], "--standalone");
    assert_eq!(argv_a[1], "--session");
    assert!(
        argv_a[2].as_str().is_some_and(|s| !s.is_empty()),
        "session id passed: {cap_a}"
    );
    assert_eq!(argv_a[3], agent_home_a);
    assert_eq!(
        std::fs::canonicalize(cap_a["cwd"].as_str().unwrap()).unwrap(),
        std::fs::canonicalize(agent_home_a).unwrap()
    );
    assert_eq!(cap_a["OPENAI_API_KEY"], OPT_OUT_KEY);
    assert!(
        cap_a["OPENAI_BASE_URL"]
            .as_str()
            .is_some_and(|s| s.contains("/_hekma/runs/")),
        "{cap_a}"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Usage from the opened app's proxied call landed on the agent's ledger.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let s = json(&hekma(&["agent", "show", "oc-optout", "--json"]));
        if s["instance"]["usage"]["cumulative_input_tokens"] == 77
            && s["instance"]["usage"]["cumulative_output_tokens"] == 23
        {
            break;
        }
        assert!(Instant::now() < deadline, "usage never committed: {s}");
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = hekma(&["agent", "stop", "oc-optout", "--timeout", "5"]);

    // ---- Case B: metered with provider.custody=on (default) ----
    let capture_b = ctx.project_dir.join("capture-b.json");
    let run = hekma(&[
        "agent",
        "register",
        "oc-custody",
        "--command",
        fake_opencode.to_str().unwrap(),
        "--args",
        "acp",
        "--set",
        "metering.upstream_base_url=https://api.openai.com/v1",
        "--set",
        "provider.api_key=secret:CUSTODY_KEY",
        "--set",
        &format!("agent.FAKE_OPEN_CAPTURE={}", capture_b.display()),
        "--set",
        "agent.TOOL_TOKEN=secret:TOOL_SECRET",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));

    let (code, pty_out) = run_in_pty(
        hekma_path,
        &["agent", "start", "oc-custody", "--open"],
        &ctx.project_dir,
        &[
            ("HEKMA_STATE_DIR", state_dir.to_str().unwrap()),
            ("HEKMA_NO_UPDATE_CHECK", "1"),
            ("NO_COLOR", "1"),
            ("ANTHROPIC_API_KEY", "sk-ambient-must-not-leak"),
        ],
    );
    assert_eq!(code, 0, "pty output:\n{pty_out}");
    let cap_b: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&capture_b).unwrap()).unwrap();
    let api_key_b = cap_b["OPENAI_API_KEY"].as_str().unwrap();
    assert!(
        api_key_b.starts_with("hk_run_"),
        "under custody, opened app must receive a child Run Key: {cap_b}"
    );
    assert_ne!(api_key_b, CUSTODY_KEY);
    assert_eq!(cap_b["HEKMA_RUN_KEY"], api_key_b);
    assert!(
        cap_b["ANTHROPIC_API_KEY"].is_null(),
        "ambient provider key must be stripped under custody: {cap_b}"
    );
    assert_eq!(cap_b["TOOL_TOKEN"], "tool-secret-from-file");

    // Verify the temporary child Run (`source=hekma-open`) was closed on exit.
    let ps_all = json(&hekma(&["ps", "--all", "--json"]));
    let runs = ps_all["items"]
        .as_array()
        .unwrap_or_else(|| panic!("expected items array in ps output: {ps_all}"));
    let open_children = runs
        .iter()
        .filter(|r| {
            let has_label = r["labels"].as_array().is_some_and(|labels| {
                labels
                    .iter()
                    .any(|l| l["key"] == "source" && l["value"] == "hekma-open")
            }) || r["labels"]
                .as_object()
                .and_then(|m| m.get("source"))
                .and_then(|v| v.as_str())
                == Some("hekma-open");
            has_label && r["status"] != "ended"
        })
        .count();
    assert_eq!(
        open_children, 0,
        "child Run must be closed when the opened app exits: {ps_all}"
    );
    let _ = hekma(&["agent", "stop", "oc-custody", "--timeout", "5"]);

    // ---- Case C: opened app exits non-zero -> exit 1 with reminder ----
    let run = hekma(&[
        "agent",
        "register",
        "oc-fail",
        "--command",
        fake_opencode.to_str().unwrap(),
        "--args",
        "acp",
        "--set",
        "agent.FAKE_OPEN_EXIT=42",
    ]);
    assert_eq!(run.code, Some(0), "{}", both(&run));
    let (code, pty_out) = run_in_pty(
        hekma_path,
        &["agent", "start", "oc-fail", "--open"],
        &ctx.project_dir,
        &[
            ("HEKMA_STATE_DIR", state_dir.to_str().unwrap()),
            ("HEKMA_NO_UPDATE_CHECK", "1"),
            ("NO_COLOR", "1"),
        ],
    );
    assert_eq!(code, 1, "pty output:\n{pty_out}");
    assert!(pty_out.contains("42"), "{pty_out}");
    assert!(pty_out.contains("hekma::agent::open_failed"), "{pty_out}");
    let _ = hekma(&["agent", "stop", "oc-fail", "--timeout", "5"]);
}
