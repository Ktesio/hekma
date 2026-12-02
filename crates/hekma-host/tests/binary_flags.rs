//! Integration tests for the `hekma-host` BINARY's arg loop (story 17-4,
//! review finding 17): `--log-capture` parity with `hekma serve` — the same
//! flag, the same three values, the same parse refusal — proven against the
//! REAL binary (`CARGO_BIN_EXE_hekma-host`), so the 17-5 container binary
//! can reach every capture posture, not a hardcoded Full.
//!
//! The parse-refusal pins run everywhere. The end-to-end OFF leg (the flag
//! lands in a serving engine and `/v0/version` self-describes it)
//! RUNTIME-SKIPS on Windows via the house OS-id check (the OS is data,
//! decided at runtime): it shuts the
//! child down with POSIX `kill -TERM`, and the Windows console-event
//! harness is the recorded deferred-work gap (the serve CLI e2e's
//! disclosure — the same posture applies here).
//!
//! The file's ONE cfg is the secrets file's 0600 chmod helper below — the
//! control_api suite's sanctioned class: `PermissionsExt` is an OS-API-
//! boundary import that cannot be made data-driven (OsId cannot import a
//! platform-only trait), and on Windows the file-leg ACL check accepts a
//! fresh user-owned file, so the plain write is enough there.

use std::process::Command;
use std::time::{Duration, Instant};

/// The house runtime-skip check (the serve CLI e2e's idiom): every TEST's
/// OS handling is data, decided at runtime — the file's only cfg is the
/// chmod helper's `PermissionsExt` import (the header's disclosure).
fn is_windows() -> bool {
    hekma_engine::OsId::current() == hekma_engine::OsId::Windows
}

/// The secrets file's 0600 write (the control_api suite's shape): the mode
/// set needs `PermissionsExt` — an OS-API-boundary import that cannot be
/// data-driven — so it is the file's ONE cfg, disclosed in the boundary
/// gate's allowlist; on Windows the file-leg ACL check accepts a fresh
/// user-owned file and the plain write above is enough.
#[cfg(unix)]
fn chmod_600(path: &std::path::Path) {
    chmod(path, 0o600);
}

/// The same helper for the Shim test's 0700 socket directory.
#[cfg(unix)]
fn chmod(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The HTTP client (the control_api suite's idiom: statuses are data, not
/// errors, and every wait is bounded).
fn client() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_recv_response(Some(Duration::from_secs(10)))
        .timeout_recv_body(Some(Duration::from_secs(10)))
        .build();
    ureq::Agent::new_with_config(config)
}

/// The binary's path (the integration-test convention — the env var is set
/// for integration tests on every OS).
fn hekma_host_bin() -> &'static str {
    env!("CARGO_BIN_EXE_hekma-host")
}

#[test]
fn an_unparseable_log_capture_value_is_a_usage_refusal_naming_the_values() {
    // The parse pin: an invalid mode is a usage error (exit 2) whose output
    // names the accepted values — the SAME refusal shape `hekma serve`'s
    // clap parser gives (review finding 17: one surface to learn).
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .args(["--log-capture", "sometimes"])
        .output()
        .expect("the binary must run");
    assert_eq!(
        output.status.code(),
        Some(2),
        "an invalid mode is a usage refusal: {output:?}"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--log-capture needs one of"),
        "the refusal names the expectation: {stderr}"
    );
    assert!(
        stderr.contains("full") && stderr.contains("metadata") && stderr.contains("off"),
        "the accepted values are named: {stderr}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.is_empty(),
        "a usage error never writes stdout (help is the only stdout product): {stdout:?}"
    );
}

#[test]
fn a_missing_log_capture_value_is_a_usage_refusal() {
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .arg("--log-capture")
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--log-capture needs one of"),
        "a valueless flag refuses the same way: {stderr}"
    );
}

#[test]
fn the_log_capture_flag_lands_in_the_serving_engine_and_the_version_says_so() {
    if is_windows() {
        return; // POSIX `kill -TERM` shutdown; on Windows the same flag path
                // is exercised by the parse-refusal pins above and by the
                // library-level serve suite — the real-console-event e2e
                // is the recorded deferred-work gap (the serve CLI e2e's
                // disclosure — the same posture applies here).
    }
    // The end-to-end parity leg: `hekma-host --log-capture off` serves with
    // capture OFF, and `/v0/version`'s self-description names it (review
    // finding 21's field, reached through the BINARY's flag).
    let state = tempfile::tempdir().unwrap();
    let base = state.path().to_path_buf();
    // The secrets file the bearer resolver reads (the API is on).
    let secrets = base.join(hekma_engine::paths::SECRETS_FILE);
    std::fs::write(&secrets, "CONTROL_BEARER = \"test-bearer-value\"\n").unwrap();
    // The resolver's 0600 refusal is a unix permission-model check — the
    // same sanctioned write the control_api and serve_cli suites make.
    #[cfg(unix)]
    chmod_600(&secrets);

    // An OS-ephemeral port for the API (bind-and-release; the classical
    // small race is acceptable in a hermetic test).
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let mut child = Command::new(hekma_host_bin())
        .args([
            "--state-dir",
            base.to_str().unwrap(),
            "--listen",
            &format!("127.0.0.1:{port}"),
            "--bearer-secret",
            "CONTROL_BEARER",
            "--log-capture",
            "off",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the binary spawns");

    // Poll /v0/version until the API is up (the child reports listening on
    // stderr too — the status poll is the simpler latch here).
    let client = client();
    let deadline = Instant::now() + Duration::from_secs(15);
    let body = loop {
        match client
            .get(format!("http://127.0.0.1:{port}/v0/version"))
            .header("Authorization", "Bearer test-bearer-value")
            .call()
        {
            Ok(mut response) if response.status().as_u16() == 200 => {
                break response
                    .body_mut()
                    .read_to_string()
                    .expect("the body reads");
            }
            _ => {
                assert!(
                    Instant::now() < deadline,
                    "the API never came up (child alive: {:?})",
                    child.try_wait().unwrap().is_none()
                );
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    };
    let json: serde_json::Value = serde_json::from_str(&body).expect("the version body is JSON");
    assert_eq!(
        json["log_capture"], "off",
        "the binary's flag reached the serving engine's self-description: {json}"
    );

    // Clean shutdown: SIGTERM via the `kill` shell-out (the serve CLI e2e's
    // idiom — std has no signal-a-child API), then the drain exits 0 (the
    // host stops nothing — no agents — and exits cleanly).
    let status = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .expect("kill shell-out");
    assert!(status.success(), "the kill shell-out failed");
    let deadline = Instant::now() + Duration::from_secs(60);
    let exit = loop {
        if let Some(exit) = child.try_wait().expect("try_wait") {
            break exit;
        }
        assert!(
            Instant::now() < deadline,
            "the host did not exit after SIGTERM"
        );
        std::thread::sleep(Duration::from_millis(30));
    };
    assert_eq!(
        exit.code(),
        Some(0),
        "a signalled host drains and exits zero: {exit}"
    );
}

/// Story 21-4: the binary's TLS flags parse like `hekma serve`'s — a
/// valueless flag (or one followed by another flag) is a usage refusal
/// naming what it needs.
#[test]
fn a_tls_flag_without_its_path_is_a_usage_refusal() {
    for (flag, needs) in [
        ("--tls-cert", "--tls-cert needs a PEM certificate file path"),
        ("--tls-key", "--tls-key needs a PEM private key file path"),
    ] {
        for args in [vec![flag], vec![flag, "--listen"]] {
            let output = Command::new(hekma_host_bin())
                .args(&args)
                .output()
                .expect("the binary must run");
            assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains(needs), "{args:?}: {stderr}");
        }
    }
}

/// Story 21-4: the parsed TLS paths reach the host's option check — an
/// unreadable certificate is refused (exit 2) naming the path, before
/// anything is created in the state directory.
#[test]
fn the_tls_paths_reach_the_host_and_an_unreadable_cert_refuses_before_anything_opens() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let cert = dir.path().join("missing-cert.pem");
    let key = dir.path().join("missing-key.pem");
    let output = Command::new(hekma_host_bin())
        .arg("--state-dir")
        .arg(&state)
        .args(["--listen", "0.0.0.0:0", "--bearer-secret", "UNUSED_BEARER"])
        .arg("--tls-cert")
        .arg(&cert)
        .arg("--tls-key")
        .arg(&key)
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("missing-cert.pem"), "{stderr}");
    assert!(!state.exists(), "nothing was created: {state:?}");
}

/// Story 22-5: the binary's proxy flags parse like `hekma serve`'s — a bad
/// `--metering-listen` or a valueless proxy flag is a usage refusal, and a
/// parsed wide bind reaches the host's checks (no TLS: refused, naming the
/// remediation; a missing PEM: refused, naming the path), before anything
/// is created.
#[test]
fn the_proxy_flags_parse_and_reach_the_hosts_checks() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    for (args, expected) in [
        (
            vec!["--metering-listen", "proxy.example:8400"],
            "IP literal",
        ),
        (vec!["--metering-listen"], "--metering-listen needs a port"),
        (vec!["--proxy-tls-cert"], "--proxy-tls-cert needs a value"),
        (
            vec!["--proxy-tls-key", "--listen"],
            "--proxy-tls-key needs a value",
        ),
        (
            vec!["--proxy-public-host"],
            "--proxy-public-host needs a value",
        ),
        (
            vec!["--proxy-public-host", "proxy.example:8400"],
            "has a port",
        ),
        (
            vec!["--proxy-public-host", "proxy.example/v1"],
            "has a path",
        ),
        (
            vec!["--metering-listen", "0.0.0.0:0"],
            "without transport encryption",
        ),
        (
            vec![
                "--metering-listen",
                "0.0.0.0:0",
                "--proxy-tls-cert",
                "missing-cert.pem",
                "--proxy-tls-key",
                "missing-key.pem",
                "--proxy-public-host",
                "proxy.example",
            ],
            "missing-cert.pem",
        ),
    ] {
        let output = Command::new(hekma_host_bin())
            .arg("--state-dir")
            .arg(&state)
            .args(&args)
            .output()
            .expect("the binary must run");
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(expected), "{args:?}: {stderr}");
        assert!(!state.exists(), "{args:?} created the state directory");
    }
}

/// Story 24-2: the internal `--handoff-from` needs its channel, and a
/// successor launched without its token is refused before it touches the
/// state directory.
#[test]
fn handoff_from_needs_its_channel_and_its_token() {
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .arg("--handoff-from")
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("--handoff-from needs"));
    let state = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .args(["--handoff-from", "/nonexistent/h.sock", "--state-dir"])
        .arg(state.path())
        .env_remove("HEKMA_HANDOFF_TOKEN")
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("HEKMA_HANDOFF_TOKEN"),
        "{output:?}"
    );
}

/// `hekma-host` takes the same Handoff Mode surface as `hekma serve`: the
/// flags are in its help, and an unusable `HEKMA_HANDOFF` is a usage
/// refusal before the state directory is touched.
#[test]
fn the_handoff_surface_matches_hekma_serve() {
    let help = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .arg("--help")
        .output()
        .expect("the binary must run");
    let text = String::from_utf8_lossy(&help.stdout);
    for needle in ["--handoff", "--no-handoff", "HEKMA_HANDOFF", "HEKMA_SHIM"] {
        assert!(text.contains(needle), "{needle} missing from help: {text}");
    }
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    for flags in [["--handoff", "--no-handoff"], ["--no-handoff", "--handoff"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
            .args(flags)
            .arg("--state-dir")
            .arg(&state)
            .output()
            .expect("the binary must run");
        assert_eq!(output.status.code(), Some(2), "{flags:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("cannot be used together"),
            "{output:?}"
        );
        assert!(!state.exists());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .arg("--state-dir")
        .arg(&state)
        .env("HEKMA_HANDOFF", "maybe")
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("HEKMA_HANDOFF=maybe"),
        "{output:?}"
    );
    assert!(!state.exists(), "the refusal touched the state directory");
}

/// The hidden `shim` command: refused without its arguments, and, given
/// them, a real Shim that answers a hello from the host that holds its
/// secret (so `HEKMA_SHIM=1` works on this binary).
#[test]
fn hekma_host_is_its_own_shim_program() {
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .arg("shim")
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("shim is internal"));
    let output = Command::new(env!("CARGO_BIN_EXE_hekma-host"))
        .args([
            "shim",
            "--listen",
            "/nonexistent/s.sock",
            "--expect-secret-hash",
            "zz",
        ])
        .output()
        .expect("the binary must run");
    assert_eq!(output.status.code(), Some(2), "{output:?}");

    if std::env::consts::FAMILY != "unix" {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // The Shim refuses a socket directory other users can read.
    let socket_dir = dir.path().join("shims");
    std::fs::create_dir(&socket_dir).unwrap();
    #[cfg(unix)]
    chmod(&socket_dir, 0o700);
    let socket = socket_dir.join("s.sock");
    let secret = [7u8; 32];
    let hash =
        hekma_engine::shim::secret::to_hex(&hekma_engine::shim::secret::secret_hash(&secret));
    struct KillOnDrop(std::process::Child);
    impl Drop for KillOnDrop {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let _child = KillOnDrop(
        Command::new(env!("CARGO_BIN_EXE_hekma-host"))
            .arg("shim")
            .arg("--listen")
            .arg(&socket)
            .args(["--expect-secret-hash", &hash, "--launch-id", "l1"])
            .spawn()
            .expect("the binary must run"),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while !socket.exists() {
        assert!(Instant::now() < deadline, "the Shim never listened");
        std::thread::sleep(Duration::from_millis(25));
    }
    let hello = hekma_engine::shim::connect(&socket, &secret, Duration::from_secs(5));
    assert!(
        hello.is_ok(),
        "the Shim refused its holder: {:?}",
        hello.err()
    );
    drop(hello);
}
