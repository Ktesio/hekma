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

enum CliAction {
    Help,
    Version,
    Serve(Box<hekma_host::ServeOptions>),
}

fn parse_cli_args(
    args: &[String],
    handoff_env: Option<&str>,
    shim_exe: Option<std::path::PathBuf>,
) -> Result<CliAction, String> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(CliAction::Help);
    }
    if args.iter().any(|a| a == "--version" || a == "-V") {
        return Ok(CliAction::Version);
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
                    None => return Err("--state-dir needs a directory argument".to_string()),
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
                    _ => {
                        return Err(format!(
                            "--stop-window needs a whole number of seconds from {} to {}",
                            hekma_host::MIN_STOP_WINDOW_SECS,
                            hekma_host::MAX_STOP_WINDOW_SECS
                        ))
                    }
                }
            }
            "--metering-listen" => {
                i += 1;
                match args.get(i).map(|v| hekma_host::parse_metering_listen(v)) {
                    Some(Ok((addr, port))) => {
                        metering_listen = port;
                        metering_listen_addr = addr;
                    }
                    Some(Err(message)) => return Err(message),
                    None => {
                        return Err(
                            "--metering-listen needs a port (0-65535) or an IP:PORT address"
                                .to_string(),
                        )
                    }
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
                        _ => {
                            proxy_public_host =
                                Some(hekma_host::normalize_proxy_public_host(value)?);
                        }
                    },
                    _ => return Err(format!("{flag} needs a value")),
                }
            }
            "--listen" => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.parse::<std::net::SocketAddr>().ok())
                {
                    Some(addr) => control_listen = Some(addr),
                    None => {
                        return Err(
                            "--listen needs a socket address like 127.0.0.1:8477".to_string()
                        )
                    }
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
                    Some(_) => {
                        return Err(
                            "--bearer-secret needs a secret NAME (the env var or secrets-file \
                             key), not a flag-looking value; e.g. `--bearer-secret \
                             CONTROL_BEARER`"
                                .to_string(),
                        )
                    }
                    None => return Err("--bearer-secret needs a secret NAME".to_string()),
                }
            }
            // Story 24-2: internal — this host is an in-place upgrade's
            // successor (the previous host launched it).
            "--handoff-from" => {
                i += 1;
                match args.get(i) {
                    Some(channel) => handoff_from = Some(std::path::PathBuf::from(channel)),
                    None => {
                        return Err("--handoff-from needs the handoff channel's path".to_string())
                    }
                }
            }
            "--handoff" | "--no-handoff" => {
                let on = args[i] == "--handoff";
                // The two are mutually exclusive, as on `hekma serve`.
                if handoff_flag.is_some_and(|earlier| earlier != on) {
                    return Err("--handoff and --no-handoff cannot be used together".to_string());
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
                        return Err(
                            "--log-capture needs one of \"full\", \"metadata\", or \"off\""
                                .to_string(),
                        )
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
                    Some(_) => {
                        return Err("--otlp-endpoint needs a collector URL like \
                             http://127.0.0.1:4318"
                            .to_string())
                    }
                    None => return Err("--otlp-endpoint needs a collector URL".to_string()),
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
                    Some(_) => {
                        return Err("--otlp-headers needs name=value pairs like \
                             authorization=secret:OTLP_AUTH"
                            .to_string())
                    }
                    None => return Err("--otlp-headers needs name=value pairs".to_string()),
                }
            }
            "--otlp-flush-interval" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    Some(secs) => otlp_flush_interval = Some(secs),
                    None => {
                        return Err(
                            "--otlp-flush-interval needs a whole number of seconds".to_string()
                        )
                    }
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
                    _ => return Err(format!("{flag} needs a value")),
                }
            }
            "--otlp-label-cardinality" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    Some(n) => otlp_label_cardinality = Some(n),
                    None => return Err("--otlp-label-cardinality needs a whole number".to_string()),
                }
            }
            "--tls-cert" => {
                i += 1;
                match args.get(i) {
                    Some(path) if !path.starts_with('-') => {
                        tls_cert = Some(std::path::PathBuf::from(path))
                    }
                    _ => return Err("--tls-cert needs a PEM certificate file path".to_string()),
                }
            }
            "--tls-key" => {
                i += 1;
                match args.get(i) {
                    Some(path) if !path.starts_with('-') => {
                        tls_key = Some(std::path::PathBuf::from(path))
                    }
                    _ => return Err("--tls-key needs a PEM private key file path".to_string()),
                }
            }
            "--config" => {
                i += 1;
                match args.get(i) {
                    Some(path) if !path.starts_with('-') => {
                        config_file = Some(std::path::PathBuf::from(path))
                    }
                    _ => return Err("--config needs a hekma.toml file path".to_string()),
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
                    _ => return Err("--ro-bearer-secret needs a secret NAME".to_string()),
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
                    _ => {
                        return Err("--scoped-bearer-secret needs NAME=key=value[,key=value...]"
                            .to_string())
                    }
                }
            }
            "--cors-origin" => {
                i += 1;
                match args.get(i) {
                    Some(origin) if !origin.starts_with('-') => cors_origins.push(origin.clone()),
                    _ => {
                        return Err("--cors-origin needs an origin like https://console.example"
                            .to_string())
                    }
                }
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 1;
    }
    // The OTLP flags parse through the ONE site both surfaces share; a
    // malformed combination (bad scheme, out-of-bounds interval, headers
    // without an endpoint) is the same usage refusal as any bad flag value.
    let mut otlp = hekma_host::OtlpOptions::from_flags(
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
    })?;
    otlp.spool_dir = otlp_spool_dir;
    // The same resolution as `hekma serve`: the flag, then HEKMA_HANDOFF,
    // then off (not chosen).
    let chosen_handoff = hekma_host::handoff_mode(handoff_flag, handoff_env)?;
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
    Ok(CliAction::Serve(Box::new(options)))
}

#[cfg(not(tarpaulin_include))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // The hidden internal `shim` command: with `HEKMA_SHIM=1` this binary is
    // its own Shim program, exactly as `hekma shim` is for `hekma serve`.
    if args.first().map(String::as_str) == Some("shim") {
        run_shim(&args[1..]);
    }
    let handoff_env = std::env::var("HEKMA_HANDOFF").ok();
    let options = match parse_cli_args(
        &args,
        handoff_env.as_deref(),
        hekma_host::shim_exe_from_env(),
    ) {
        Ok(CliAction::Help) => {
            print_usage();
            std::process::exit(0);
        }
        Ok(CliAction::Version) => {
            println!("hekma-host {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        Ok(CliAction::Serve(opts)) => *opts,
        Err(message) => usage_error(&message),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|v| (*v).to_string()).collect()
    }

    #[test]
    fn parse_cli_args_covers_help_version_all_flags_and_errors() {
        assert!(matches!(
            parse_cli_args(&s(&["--help"]), None, None).unwrap(),
            CliAction::Help
        ));
        assert!(matches!(
            parse_cli_args(&s(&["-V"]), None, None).unwrap(),
            CliAction::Version
        ));
        assert!(usage_text().contains("--no-health-unauthenticated"));

        let full = s(&[
            "--state-dir",
            "/tmp/hekma-state",
            "--stop-window",
            "45",
            "--metering-listen",
            "127.0.0.1:4100",
            "--proxy-tls-cert",
            "/tmp/proxy.crt",
            "--proxy-tls-key",
            "/tmp/proxy.key",
            "--proxy-public-host",
            "proxy.example.com",
            "--proxy-upstream-ca-file",
            "/tmp/upstream-ca.pem",
            "--listen",
            "127.0.0.1:8477",
            "--bearer-secret",
            "ADMIN_TOKEN",
            "--handoff-from",
            "/tmp/handoff.sock",
            "--handoff",
            "--log-capture",
            "metadata",
            "--otlp-endpoint",
            "http://127.0.0.1:4318",
            "--otlp-headers",
            "authorization=secret:OTLP_AUTH",
            "--otlp-flush-interval",
            "15",
            "--otlp-exposition",
            "v2",
            "--otlp-label-keys",
            "team,env",
            "--otlp-label-cardinality",
            "50",
            "--otlp-spool-dir",
            "/tmp/otlp-spool",
            "--tls-cert",
            "/tmp/tls.crt",
            "--tls-key",
            "/tmp/tls.key",
            "--config",
            "/tmp/hekma.toml",
            "--notify-desktop",
            "--no-health-unauthenticated",
            "--ro-bearer-secret",
            "RO_TOKEN",
            "--scoped-bearer-secret",
            "TEAM_TOKEN=team=core",
            "--cors-origin",
            "https://console.example",
        ]);
        let CliAction::Serve(opts) = parse_cli_args(&full, None, None).unwrap() else {
            panic!("expected Serve");
        };
        assert_eq!(opts.stop_window, Some(45));
        assert_eq!(opts.metering_listen_port, 4100);
        assert_eq!(opts.proxy_public_host.as_deref(), Some("proxy.example.com"));
        assert_eq!(opts.bearer_secret.as_deref(), Some("ADMIN_TOKEN"));
        assert!(opts.handoff);
        assert!(opts.handoff_chosen);
        assert!(opts.notify_desktop);
        assert_eq!(opts.health_unauthenticated, Some(false));
        assert_eq!(opts.ro_bearer_secret.as_deref(), Some("RO_TOKEN"));
        assert_eq!(
            opts.scoped_bearer_secrets,
            vec![("TEAM_TOKEN".to_string(), "team=core".to_string())]
        );
        assert_eq!(
            opts.cors_origins,
            vec!["https://console.example".to_string()]
        );
        assert_eq!(
            opts.otlp.spool_dir,
            Some(std::path::PathBuf::from("/tmp/otlp-spool"))
        );

        // Default handoff follows shim_exe presence when neither flag nor env is set.
        let CliAction::Serve(default_on) =
            parse_cli_args(&[], None, Some(std::path::PathBuf::from("/bin/hekma"))).unwrap()
        else {
            panic!("expected Serve");
        };
        assert!(default_on.handoff);
        assert!(!default_on.handoff_chosen);

        let CliAction::Serve(opt_out) = parse_cli_args(
            &s(&["--no-handoff"]),
            None,
            Some(std::path::PathBuf::from("/bin/hekma")),
        )
        .unwrap() else {
            panic!("expected Serve");
        };
        assert!(!opt_out.handoff);
        assert!(opt_out.handoff_chosen);

        // Exercise every error branch.
        for bad in [
            vec!["--state-dir"],
            vec!["--stop-window"],
            vec!["--stop-window", "0"],
            vec!["--metering-listen"],
            vec!["--metering-listen", "not-a-port"],
            vec!["--proxy-tls-cert"],
            vec!["--proxy-tls-key", "-bad"],
            vec!["--proxy-public-host", "https://has-scheme"],
            vec!["--proxy-upstream-ca-file"],
            vec!["--listen"],
            vec!["--listen", "bad-addr"],
            vec!["--bearer-secret"],
            vec!["--bearer-secret", "--listen"],
            vec!["--handoff-from"],
            vec!["--handoff", "--no-handoff"],
            vec!["--log-capture"],
            vec!["--log-capture", "bogus"],
            vec!["--otlp-endpoint"],
            vec!["--otlp-endpoint", "--listen"],
            vec!["--otlp-headers"],
            vec!["--otlp-headers", "--listen"],
            vec!["--otlp-flush-interval"],
            vec!["--otlp-flush-interval", "abc"],
            vec!["--otlp-exposition"],
            vec!["--otlp-label-keys", "-bad"],
            vec!["--otlp-ca-file"],
            vec![
                "--otlp-endpoint",
                "https://127.0.0.1:4318",
                "--otlp-ca-file",
                "/nonexistent-ca.pem",
            ],
            vec!["--otlp-spool-dir"],
            vec!["--otlp-label-cardinality"],
            vec!["--otlp-label-cardinality", "nan"],
            vec!["--tls-cert"],
            vec!["--tls-key"],
            vec!["--config"],
            vec!["--ro-bearer-secret"],
            vec!["--scoped-bearer-secret"],
            vec!["--scoped-bearer-secret", "NO_EQUALS"],
            vec!["--cors-origin"],
            vec!["--unknown-flag"],
        ] {
            assert!(
                parse_cli_args(&s(&bad), None, None).is_err(),
                "expected error for {bad:?}"
            );
        }
        assert!(parse_cli_args(&[], Some("bogus"), None).is_err());
    }
}
