//! The `hekma-host` binary (story 17-2): a THIN wrapper over the library's
//! [`hekma_host::serve`] — the real operator surface is the `hekma serve`
//! CLI subcommand (CLI-first gate), and the full container/daemon surface
//! (flags, env wiring, health exposure) is story 17-5's. This bin exists so
//! the crate is the ratified "bin + lib" shape and a container image can
//! run the host without the `hekma` CLI present.
//!
//! Hand-rolled arg loop (no clap here — the crate's deps stay hekma-engine +
//! tokio + the axum set, the AD-2 tree discipline): `--help`/`-h`,
//! `--version`/`-V`, `--state-dir <dir>` (the SAME flag name and semantics as
//! `hekma serve`'s `--state-dir` — one surface to learn; review finding 19),
//! `--stop-window <secs>` (bounded 1..=86400 like every other surface,
//! finding 9), `--metering-listen <port>`, and — story 17-3 — `--listen
//! <addr>` + `--bearer-secret <name>` (the Control API; BOTH or NEITHER — a
//! half-configured API is a usage error, and an unparseable address is too).
//! Story 17-4 (review finding 17): `--log-capture <full|metadata|off>` —
//! the SAME flag and values as `hekma serve`, so the container binary can
//! reach every capture posture. Story 21-4: `--tls-cert <pem>` + `--tls-key
//! <pem>` (both or neither) serve `--listen` over HTTPS — REQUIRED for a
//! non-loopback `--listen` (refused with exit 2 before anything binds). The
//! binary has no auto mode (`--autostart` is the `hekma` CLI's).
//! Anything else is a usage error:
//! the message AND the usage text go to STDERR (help is the only stdout
//! product; finding 19), exit 2. `ServeError` variants map onto the same
//! exit classes as the CLI (finding 8): the lock refusal and an invalid
//! option are usage (exit 2); a startup failure is IO/system (exit 1).
//! Both state-dir env overrides the engine honors (`HEKMA_STATE_DIR` and
//! the legacy `KTESIO_STATE_DIR`) are named in the help.

#[cfg(not(tarpaulin_include))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The hidden internal `shim` command: with `HEKMA_SHIM=1` this binary is
    // its own Shim program, exactly as `hekma shim` is for `hekma serve`.
    if args.first().map(String::as_str) == Some("shim") {
        run_shim(&args[1..]);
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        std::process::exit(0);
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("hekma-host {}", env!("CARGO_PKG_VERSION"));
        std::process::exit(0);
    }
    let mut state_dir: Option<std::path::PathBuf> = None;
    let mut stop_window: Option<u64> = None;
    let mut metering_listen: u16 = 0;
    let mut metering_listen_addr: Option<std::net::IpAddr> = None;
    let mut proxy_tls_cert: Option<std::path::PathBuf> = None;
    let mut proxy_tls_key: Option<std::path::PathBuf> = None;
    let mut proxy_public_host: Option<String> = None;
    let mut proxy_upstream_ca_file: Option<std::path::PathBuf> = None;
    let mut control_listen: Option<std::net::SocketAddr> = None;
    let mut bearer_secret: Option<String> = None;
    let mut log_capture: Option<hekma_engine::LogCaptureMode> = None;
    let mut otlp_endpoint: Option<String> = None;
    let mut otlp_headers: Option<String> = None;
    let mut otlp_flush_interval: Option<u64> = None;
    let mut otlp_exposition: Option<String> = None;
    let mut otlp_label_keys: Option<String> = None;
    let mut otlp_label_cardinality: Option<u64> = None;
    let mut otlp_ca_file: Option<std::path::PathBuf> = None;
    let mut otlp_spool_dir: Option<std::path::PathBuf> = None;
    let mut tls_cert: Option<std::path::PathBuf> = None;
    let mut tls_key: Option<std::path::PathBuf> = None;
    let mut handoff_from: Option<std::path::PathBuf> = None;
    let mut handoff_flag: Option<bool> = None;
    let mut config_file: Option<std::path::PathBuf> = None;
    let mut notify_desktop = false;
    let mut health_unauthenticated: Option<bool> = None;
    let mut ro_bearer_secret: Option<String> = None;
    let mut scoped_bearer_secrets: Vec<(String, String)> = Vec::new();
    let mut cors_origins: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--state-dir" => {
                i += 1;
                match args.get(i) {
                    Some(dir) => state_dir = Some(std::path::PathBuf::from(dir)),
                    None => usage_error("--state-dir needs a directory argument"),
                }
            }
            "--stop-window" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    // The same inclusive bounds every surface honors
                    // (review finding 9): clap ranges on the CLI, this
                    // check here, `ServeError::InvalidOptions` in the lib.
                    Some(secs)
                        if (hekma_host::MIN_STOP_WINDOW_SECS
                            ..=hekma_host::MAX_STOP_WINDOW_SECS)
                            .contains(&secs) =>
                    {
                        stop_window = Some(secs)
                    }
                    _ => usage_error(&format!(
                        "--stop-window needs a whole number of seconds from {} to {}",
                        hekma_host::MIN_STOP_WINDOW_SECS,
                        hekma_host::MAX_STOP_WINDOW_SECS
                    )),
                }
            }
            "--metering-listen" => {
                i += 1;
                match args.get(i).map(|v| hekma_host::parse_metering_listen(v)) {
                    Some(Ok((addr, port))) => {
                        metering_listen = port;
                        metering_listen_addr = addr;
                    }
                    Some(Err(message)) => usage_error(&message),
                    None => usage_error(
                        "--metering-listen needs a port (0-65535) or an IP:PORT address",
                    ),
                }
            }
            "--proxy-tls-cert"
            | "--proxy-tls-key"
            | "--proxy-public-host"
            | "--proxy-upstream-ca-file" => {
                let flag = args[i].clone();
                i += 1;
                match args.get(i) {
                    Some(value) if !value.starts_with('-') => match flag.as_str() {
                        "--proxy-tls-cert" => {
                            proxy_tls_cert = Some(std::path::PathBuf::from(value));
                        }
                        "--proxy-tls-key" => {
                            proxy_tls_key = Some(std::path::PathBuf::from(value));
                        }
                        "--proxy-upstream-ca-file" => {
                            proxy_upstream_ca_file = Some(std::path::PathBuf::from(value));
                        }
                        _ => match hekma_host::normalize_proxy_public_host(value) {
                            Ok(host) => proxy_public_host = Some(host),
                            Err(message) => usage_error(&message),
                        },
                    },
                    _ => usage_error(&format!("{flag} needs a value")),
                }
            }
            "--listen" => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.parse::<std::net::SocketAddr>().ok())
                {
                    Some(addr) => control_listen = Some(addr),
                    None => usage_error("--listen needs a socket address like 127.0.0.1:8477"),
                }
            }
            "--bearer-secret" => {
                i += 1;
                match args.get(i) {
                    // The NAME of the secret (env var or secrets-file key) —
                    // never the secret value itself. A FLAG-looking value
                    // (`--bearer-secret --listen ...`) is a swallowed
                    // neighbor, not a name — refuse with a usage error
                    // naming the expectation (review item 5) instead of
                    // "resolving" a secret literally named `--listen`.
                    Some(name) if !name.starts_with('-') => {
                        bearer_secret = Some(name.clone());
                    }
                    Some(_) => usage_error(
                        "--bearer-secret needs a secret NAME (the env var or secrets-file \
                         key), not a flag-looking value; e.g. `--bearer-secret \
                         CONTROL_BEARER`",
                    ),
                    None => usage_error("--bearer-secret needs a secret NAME"),
                }
            }
            // Story 24-2: internal — this host is an in-place upgrade's
            // successor (the previous host launched it).
            "--handoff-from" => {
                i += 1;
                match args.get(i) {
                    Some(channel) => handoff_from = Some(std::path::PathBuf::from(channel)),
                    None => usage_error("--handoff-from needs the handoff channel's path"),
                }
            }
            "--handoff" | "--no-handoff" => {
                let on = args[i] == "--handoff";
                // The two are mutually exclusive, as on `hekma serve`.
                if handoff_flag.is_some_and(|earlier| earlier != on) {
                    usage_error("--handoff and --no-handoff cannot be used together");
                }
                handoff_flag = Some(on);
            }
            "--log-capture" => {
                i += 1;
                // Story 17-4 (review finding 17): the SAME flag, values, and
                // parse refusal as `hekma serve` (one surface to learn) —
                // the 17-5 container binary must reach every capture
                // mode, not a hardcoded Full. The engine's FromStr names
                // the accepted values in its error (surfaced verbatim).
                match args
                    .get(i)
                    .and_then(|v| v.parse::<hekma_engine::LogCaptureMode>().ok())
                {
                    Some(mode) => log_capture = Some(mode),
                    None => {
                        usage_error("--log-capture needs one of \"full\", \"metadata\", or \"off\"")
                    }
                }
            }
            "--otlp-endpoint" => {
                i += 1;
                match args.get(i) {
                    // The collector base URL, http:// or https://. The scheme
                    // check itself lives in `OtlpOptions::from_flags` (the
                    // ONE parse site both surfaces call); the flag-looking
                    // guard here mirrors `--bearer-secret` (a swallowed
                    // neighbor is a usage error, not a value).
                    Some(url) if !url.starts_with('-') => otlp_endpoint = Some(url.clone()),
                    Some(_) => usage_error(
                        "--otlp-endpoint needs a collector URL like \
                         http://127.0.0.1:4318",
                    ),
                    None => usage_error("--otlp-endpoint needs a collector URL"),
                }
            }
            "--otlp-headers" => {
                i += 1;
                match args.get(i) {
                    // `k=v[,k=v...]` — values may be `secret:NAME` refs.
                    // The spec is parsed by `OtlpOptions::from_flags`; the
                    // raw text is held verbatim and never printed (the
                    // redacting newtype wraps it inside the options).
                    Some(spec) if !spec.starts_with('-') => otlp_headers = Some(spec.clone()),
                    Some(_) => usage_error(
                        "--otlp-headers needs name=value pairs like \
                         authorization=secret:OTLP_AUTH",
                    ),
                    None => usage_error("--otlp-headers needs name=value pairs"),
                }
            }
            "--otlp-flush-interval" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    Some(secs) => otlp_flush_interval = Some(secs),
                    None => usage_error("--otlp-flush-interval needs a whole number of seconds"),
                }
            }
            "--otlp-exposition" | "--otlp-label-keys" | "--otlp-ca-file" | "--otlp-spool-dir" => {
                let flag = args[i].clone();
                i += 1;
                match args.get(i) {
                    Some(value) if !value.starts_with('-') => match flag.as_str() {
                        "--otlp-exposition" => otlp_exposition = Some(value.clone()),
                        "--otlp-label-keys" => otlp_label_keys = Some(value.clone()),
                        "--otlp-spool-dir" => {
                            otlp_spool_dir = Some(std::path::PathBuf::from(value))
                        }
                        _ => otlp_ca_file = Some(std::path::PathBuf::from(value)),
                    },
                    _ => usage_error(&format!("{flag} needs a value")),
                }
            }
            "--otlp-label-cardinality" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    Some(n) => otlp_label_cardinality = Some(n),
                    None => usage_error("--otlp-label-cardinality needs a whole number"),
                }
            }
            "--tls-cert" => {
                i += 1;
                match args.get(i) {
                    Some(path) if !path.starts_with('-') => {
                        tls_cert = Some(std::path::PathBuf::from(path))
                    }
                    _ => usage_error("--tls-cert needs a PEM certificate file path"),
                }
            }
            "--tls-key" => {
                i += 1;
                match args.get(i) {
                    Some(path) if !path.starts_with('-') => {
                        tls_key = Some(std::path::PathBuf::from(path))
                    }
                    _ => usage_error("--tls-key needs a PEM private key file path"),
                }
            }
            "--config" => {
                i += 1;
                match args.get(i) {
                    Some(path) if !path.starts_with('-') => {
                        config_file = Some(std::path::PathBuf::from(path))
                    }
                    _ => usage_error("--config needs a hekma.toml file path"),
                }
            }
            "--notify-desktop" => {
                notify_desktop = true;
            }
            "--no-health-unauthenticated" => {
                health_unauthenticated = Some(false);
            }
            "--ro-bearer-secret" => {
                i += 1;
                match args.get(i) {
                    Some(name) if !name.starts_with('-') => ro_bearer_secret = Some(name.clone()),
                    _ => usage_error("--ro-bearer-secret needs a secret NAME"),
                }
            }
            "--scoped-bearer-secret" => {
                i += 1;
                match args.get(i).and_then(|v| v.split_once('=')) {
                    Some((name, sel))
                        if !name.is_empty() && !name.starts_with('-') && !sel.is_empty() =>
                    {
                        scoped_bearer_secrets.push((name.to_string(), sel.to_string()))
                    }
                    _ => usage_error("--scoped-bearer-secret needs NAME=key=value[,key=value...]"),
                }
            }
            "--cors-origin" => {
                i += 1;
                match args.get(i) {
                    Some(origin) if !origin.starts_with('-') => cors_origins.push(origin.clone()),
                    _ => usage_error("--cors-origin needs an origin like https://console.example"),
                }
            }
            other => usage_error(&format!("unknown argument {other:?}")),
        }
        i += 1;
    }
    // The OTLP flags parse through the ONE site both surfaces share; a
    // malformed combination (bad scheme, out-of-bounds interval, headers
    // without an endpoint) is the same usage refusal as any bad flag value.
    let mut otlp = match hekma_host::OtlpOptions::from_flags(
        otlp_endpoint,
        otlp_headers.as_deref(),
        otlp_flush_interval,
    )
    .and_then(|options| {
        options.with_exposition_flags(
            otlp_exposition.as_deref(),
            otlp_label_keys.as_deref(),
            otlp_label_cardinality,
            otlp_ca_file,
        )
    }) {
        Ok(options) => options,
        Err(message) => usage_error(&message),
    };
    otlp.spool_dir = otlp_spool_dir;
    // The same resolution as `hekma serve`: the flag, then HEKMA_HANDOFF,
    // then off (not chosen).
    let chosen_handoff = match hekma_host::handoff_mode(
        handoff_flag,
        std::env::var("HEKMA_HANDOFF").ok().as_deref(),
    ) {
        Ok(chosen) => chosen,
        Err(message) => usage_error(&message),
    };
    let shim_exe = hekma_host::shim_exe_from_env();
    // Phase 4B (Ruling A4): Shim & Handoff graduate to default-on on Unix
    // when neither flag nor env overrides them.
    let handoff = chosen_handoff.unwrap_or(shim_exe.is_some());
    let options = hekma_host::ServeOptions {
        state_base: state_dir,
        stop_window,
        metering_listen_port: metering_listen,
        metering_listen_addr,
        proxy_tls_cert,
        proxy_tls_key,
        proxy_public_host,
        proxy_upstream_ca_file,
        control_listen,
        bearer_secret,
        // Story 17-4 (review finding 17): the parsed flag (absent = the
        // engine's `full` default — the same single defaulting site as the
        // CLI, never a second one here).
        log_capture: log_capture.unwrap_or_default(),
        diagnostics: None,
        otlp,
        tls_cert,
        tls_key,
        handoff_token: handoff_from.as_ref().and_then(|_| {
            let name = hekma_engine::handoff::HANDOFF_TOKEN_ENV;
            let token = std::env::var(name).ok();
            std::env::remove_var(name);
            token
        }),
        handoff_from,
        shim_exe,
        handoff,
        handoff_chosen: chosen_handoff.is_some(),
        config_file,
        notify_desktop,
        health_unauthenticated,
        ro_bearer_secret,
        scoped_bearer_secrets,
        cors_origins,
        ..hekma_host::ServeOptions::default()
    };
    match hekma_host::serve(options) {
        Ok(()) => std::process::exit(0),
        Err(err) => {
            // The same variant → exit-class mapping the `hekma serve` CLI
            // uses (review finding 8): a held lock / invalid option is a
            // usage refusal (2); a startup failure is IO/system (1).
            let exit = match err {
                hekma_host::ServeError::StateDirLocked { .. }
                | hekma_host::ServeError::InvalidOptions { .. } => 2,
                hekma_host::ServeError::Startup { .. } => 1,
            };
            eprintln!("[hekma] {err}");
            std::process::exit(exit);
        }
    }
}

#[cfg(not(tarpaulin_include))]
fn print_usage() {
    println!("{}", usage_text());
}

/// The usage text, built ONCE — `--help` prints it to stdout, a usage error
/// prints the SAME text to stderr (review finding 19).
#[cfg(not(tarpaulin_include))]
fn usage_text() -> String {
    "hekma-host — the Hekma long-running Service Host\n\
     \n\
     USAGE:\n    \
         hekma-host [OPTIONS]\n\
     \n\
     OPTIONS:\n    \
         --state-dir <dir>        Serve this state directory (default: the platform\n    \
                                  data dir; the engine honors HEKMA_STATE_DIR and the\n    \
                                  legacy KTESIO_STATE_DIR)\n    \
         --stop-window <secs>     Graceful stop window for the shutdown drain, a\n    \
                                  whole number of seconds from 1 to 86400 (default:\n    \
                                  the engine's 30s)\n    \
         --metering-listen <port|ip:port>\n    \
                                  The metering proxy's port (default: 0 = the\n    \
                                  recorded port, else OS-picked), or an address\n    \
                                  and port. A loopback address binds it alone;\n    \
                                  beyond loopback only 0.0.0.0 or [::] is accepted,\n    \
                                  with --proxy-tls-cert and --proxy-tls-key\n    \
         --proxy-tls-cert <pem>   The metering proxy's PEM certificate chain\n    \
                                  (owner-only), for a bind beyond loopback\n    \
         --proxy-tls-key <pem>    Its PEM private key (owner-only)\n    \
         --proxy-public-host <name>\n    \
                                  The host name clients on other machines use\n    \
                                  (a bare name or IP, no port). Without it no\n    \
                                  remote address is shown\n    \
         --listen <addr>          Expose the v0 Control API on this address\n    \
                                  (e.g. 127.0.0.1:8477). Default: off\n    \
         --bearer-secret <name>   The NAME of the bearer secret guarding the\n    \
                                  Control API (an env var, or a key in the\n    \
                                  state dir's secrets file). Required with\n    \
                                  --listen; the API never serves unauthenticated\n    \
         --tls-cert <pem>         Serve --listen over HTTPS with this PEM\n    \
                                  certificate chain (with --tls-key). Required\n    \
                                  for a non-loopback --listen\n    \
         --tls-key <pem>          The PEM private key for --tls-cert\n    \
         --handoff                Handoff Mode: when this host stops, agents in\n    \
                                  their own Shim (HEKMA_SHIM=1) are released, not\n    \
                                  stopped. Also HEKMA_HANDOFF=on\n    \
         --no-handoff             Stop every agent on shutdown, and clean up the\n    \
                                  agents of a crashed host (HEKMA_HANDOFF=off)\n    \
         --log-capture <mode>     The capture posture: full (default),\n    \
                                  metadata (hashed records at rest), or off\n    \
                                  (nothing captured). Same flag and values\n    \
                                  as `hekma serve`\n    \
         --otlp-endpoint <url>    OPT-IN OTLP metrics export to this\n    \
                                  collector (http:// or https://).\n    \
                                  Default: off - no export task, no dial\n    \
         --otlp-headers <k=v,...> Headers for every OTLP POST; a value may\n    \
                                  be a `secret:NAME` reference (resolved\n    \
                                  at startup, never logged). Requires\n    \
                                  --otlp-endpoint\n    \
         --otlp-flush-interval <secs>\n    \
                                  The export flush interval, whole seconds\n    \
                                  1..=3600 (default: 10)\n    \
         --otlp-exposition <v1|v2>\n    \
                                  The exposition (default: v2; v1 is\n    \
                                  deprecated)\n    \
         --otlp-label-keys <k,...>\n    \
                                  Label keys exported as attributes in v2\n    \
                                  (at most 8; default: none)\n    \
         --otlp-label-cardinality <n>\n    \
                                  Each key's distinct-value cap, 2..=10000\n    \
                                  (default: 200)\n    \
         --otlp-ca-file <pem>     A root to trust for an https collector\n    \
         --otlp-spool-dir <dir>   Optional bounded disk ring-spool (16 MiB) for OTLP batches\n    \
         --config <hekma.toml>    Declarative fleet config reconciled at startup\n    \
         --notify-desktop         Emit local OS desktop alerts on breaches & holds\n    \
         --no-health-unauthenticated\n    \
                                  Require bearer auth on /healthz and /readyz\n    \
         --ro-bearer-secret <name>\n    \
                                  Read-only Control API bearer secret NAME\n    \
         --scoped-bearer-secret <NAME=key=value,...>\n    \
                                  Label-scoped read-only Control API bearer secret\n    \
         --cors-origin <origin>   Allowlisted browser Origin for CORS (repeatable)\n    \
         -h, --help               Print this help\n    \
         -V, --version            Print the version\n\
     \n\
     ENVIRONMENT:\n    \
         HEKMA_SHIM=1|0           Launch each agent in its own Shim (default: on on Unix)\n    \
         HEKMA_HANDOFF=on|off     Handoff Mode, when no flag says\n\
     \n\
     The full operator surface is `hekma serve --help`."
        .to_string()
}

/// A usage refusal: the message AND the usage text go to STDERR (stdout
/// stays clean for `--help`'s product — review finding 19), exit 2.
#[cfg(not(tarpaulin_include))]
fn usage_error(message: &str) -> ! {
    eprintln!("[hekma] {message}");
    eprintln!("{}", usage_text());
    std::process::exit(2);
}

/// The internal `shim --listen <socket> --expect-secret-hash <hex> --launch-id
/// <id>` entry: runs the engine's Shim and exits.
#[cfg(not(tarpaulin_include))]
fn run_shim(args: &[String]) -> ! {
    let value = |flag: &str| {
        args.iter()
            .position(|arg| arg == flag)
            .and_then(|index| args.get(index + 1))
    };
    let (Some(listen), Some(hash)) = (value("--listen"), value("--expect-secret-hash")) else {
        eprintln!(
            "[hekma] hekma-host shim is internal: the Service Host starts it \
             (--listen <socket> --expect-secret-hash <hex> --launch-id <id>)"
        );
        std::process::exit(2);
    };
    match hekma_engine::shim::run(std::path::Path::new(listen), hash) {
        Ok(_) => std::process::exit(0),
        Err(message) => {
            eprintln!(
                "[hekma] {message} (hekma-host shim is internal: the Service Host starts it)"
            );
            std::process::exit(2);
        }
    }
}
