//! `hekma doctor [--json]` (plan 6.5, Appendix C #19): pass/fail checks of
//! the state directory, the Service Host and the terminal, each with a fix
//! line.
//!
//! * **Never starts a host.** The checks that only a running host can answer
//!   (`handoff`, `tls`) read it when one answers and are marked
//!   `skip` (host-only) otherwise.
//! * **No OS logic here.** Owner-only file permissions are checked through
//!   the engine's own secrets-file check ([`hekma_engine::check_owner_only_file`]);
//!   where that check does not apply ([`hekma_engine::owner_only_file_check_applies`]
//!   is `false`, on Windows), the result is `skip`, "not checked here",
//!   never a pass.
//! * **Exit `1` when a check fails** (no new exit code); warnings and skips
//!   exit `0`.

use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use super::host_client::HostClient;
use crate::ui::palette::Role;
use crate::ui::Look;

/// The `--json` document's schema version (D12).
pub(crate) const DOCTOR_SCHEMA_VERSION: u32 = 1;

/// The bound on each call to a running host.
const HOST_CALL_BOUND: Duration = Duration::from_secs(5);

/// A check's outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Outcome {
    /// Fine.
    Ok,
    /// Works, but worth a look.
    Warn,
    /// Broken: `doctor` exits `1`.
    Fail,
    /// Not checked here: host-only with no host, or not on this platform.
    Skip,
}

impl Outcome {
    fn mark(self) -> String {
        match self {
            Outcome::Ok => paint(Role::Ok, "✓"),
            Outcome::Warn => paint(Role::Warn, "!"),
            Outcome::Fail => paint(Role::Bad, "✗"),
            Outcome::Skip => paint(Role::Quiet, "-"),
        }
    }
}

/// One check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Check {
    /// A stable id (`state-dir`, `secrets-file`, …).
    pub(crate) id: &'static str,
    pub(crate) status: Outcome,
    /// What was found.
    pub(crate) detail: String,
    /// What to do about it, when something should be done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fix: Option<String>,
}

impl Check {
    fn new(id: &'static str, status: Outcome, detail: impl Into<String>) -> Self {
        Self {
            id,
            status,
            detail: detail.into(),
            fix: None,
        }
    }

    fn fix(mut self, fix: impl Into<String>) -> Self {
        self.fix = Some(fix.into());
        self
    }
}

/// The `--json` document.
#[derive(Debug, Serialize)]
pub(crate) struct DoctorDocument {
    pub(crate) schema_version: u32,
    /// No check failed.
    pub(crate) ok: bool,
    pub(crate) checks: Vec<Check>,
}

/// `hekma doctor [--json]`.
pub fn run(json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let paths =
        hekma_engine::Registry::resolve_state_paths(None).map_err(super::agent::map_error)?;
    let root = paths.state_base().to_path_buf();
    let mut checks = state_checks(&root, &paths.secrets_file());
    checks.extend(host_and_store_checks(&root));
    checks.extend(terminal_checks(&TerminalFacts::read()));
    let failed = checks
        .iter()
        .filter(|check| check.status == Outcome::Fail)
        .count();
    let document = DoctorDocument {
        schema_version: DOCTOR_SCHEMA_VERSION,
        ok: failed == 0,
        checks,
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&document)?);
    } else {
        for line in render(&document) {
            println!("{line}");
        }
    }
    if failed > 0 {
        return Err(format!(
            "{failed} check{} failed; each one's fix line says what to do",
            if failed == 1 { "" } else { "s" }
        )
        .into());
    }
    Ok(())
}

/// The state directory and the owner-only files in it.
fn state_checks(root: &Path, secrets: &Path) -> Vec<Check> {
    let mut checks = Vec::new();
    checks.push(if root.is_dir() {
        Check::new("state-dir", Outcome::Ok, root.display().to_string())
    } else if root.exists() {
        Check::new(
            "state-dir",
            Outcome::Fail,
            format!("{} is not a directory", root.display()),
        )
        .fix("move the file away, or point HEKMA_STATE_DIR at a directory")
    } else {
        Check::new(
            "state-dir",
            Outcome::Ok,
            format!(
                "{} (not created yet: the first command that writes creates it)",
                root.display()
            ),
        )
    });
    checks.push(Check::new(
        "state-dir-permissions",
        Outcome::Skip,
        "not checked here: the directory's own mode is the platform's; the owner-only files in \
         it are checked below",
    ));
    checks.push(owner_only_check(
        "secrets-file",
        secrets,
        hekma_engine::owner_only_file_check_applies(),
    ));
    checks.push(owner_only_check(
        "shim-host-key",
        &root.join(hekma_engine::shim::secret::HOST_KEY_FILE),
        hekma_engine::owner_only_file_check_applies(),
    ));
    checks
}

/// An owner-only file: absent is fine; present is checked by the engine's
/// secrets-file rule where it applies, and `skip` where it does not.
fn owner_only_check(id: &'static str, path: &Path, applies: bool) -> Check {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !path.exists() {
        return Check::new(id, Outcome::Ok, format!("no {name} in the state directory"));
    }
    if !applies {
        return Check::new(
            id,
            Outcome::Skip,
            format!(
                "{name}: not checked here (this platform's per-user profile access control \
                 applies)"
            ),
        );
    }
    match hekma_engine::check_owner_only_file(path) {
        Ok(()) => Check::new(
            id,
            Outcome::Ok,
            format!("{name} is readable only by its owner"),
        ),
        Err(message) => {
            // A mode refusal ends with the engine's own remedy; the check's
            // fix line carries it, so it is said once. Any other refusal (an
            // unreadable file) has no chmod remedy to offer.
            match message.split_once("; fix it with:") {
                Some((detail, remedy)) => {
                    Check::new(id, Outcome::Fail, detail).fix(remedy.trim().to_string())
                }
                None => Check::new(id, Outcome::Fail, message.clone())
                    .fix("check that the file exists and this user can read it"),
            }
        }
    }
}

/// The host's `GET /v0/host` and `/v0/proxy`, when one answers.
struct LiveHost {
    pid: u32,
    addr: String,
    skew: Option<String>,
    host: Option<Value>,
}

/// The control file, the host's build, its handoff check and TLS, the
/// schema and the Rates.
fn host_and_store_checks(root: &Path) -> Vec<Check> {
    let live = HostClient::find(root).map(|host| {
        let pid = host.pid;
        let addr = host.addr().to_string();
        let skew = host.skewed_version().map(str::to_string);
        let host = host.bounded(HOST_CALL_BOUND);
        LiveHost {
            pid,
            addr,
            skew,
            host: host.call("GET", "/v0/host", None).ok().flatten(),
        }
    });
    let discovery = hekma_host::read_discovery(root).ok();
    let mut checks = vec![control_check(
        live.as_ref(),
        discovery.as_ref().map(|d| (d.pid, d.addr.to_string())),
        root,
    )];
    checks.push(match &live {
        None => Check::new("host-build", Outcome::Skip, "no host is running"),
        Some(LiveHost {
            skew: Some(version),
            pid,
            ..
        }) => Check::new(
            "host-build",
            Outcome::Warn,
            format!(
                "the host runs hekma {version}; this command is hekma {}",
                env!("CARGO_PKG_VERSION")
            ),
        )
        .fix(format!(
            "stop its agents, then end pid {pid}; the next command starts a host from this build"
        )),
        Some(_) => Check::new(
            "host-build",
            Outcome::Ok,
            format!(
                "the host runs this build (hekma {})",
                env!("CARGO_PKG_VERSION")
            ),
        ),
    });
    checks.extend(store_checks(
        live.as_ref().is_some_and(|l| l.skew.is_some()),
    ));
    checks.push(handoff_check(live.as_ref().map(|l| l.host.as_ref())));
    checks.push(Check::new(
        "tls",
        Outcome::Skip,
        "host-only: a host refuses to start with a --listen or --metering-listen beyond \
         loopback and no TLS certificate, and it does not report its listen addresses here",
    ));
    checks
}

/// `control.json`: no host, a host that answers, or a stale file.
fn control_check(live: Option<&LiveHost>, discovery: Option<(u32, String)>, root: &Path) -> Check {
    match (live, discovery) {
        (Some(live), _) => Check::new(
            "control-file",
            Outcome::Ok,
            format!("the host (pid {}) answers at {}", live.pid, live.addr),
        ),
        (None, Some((pid, addr))) => Check::new(
            "control-file",
            Outcome::Warn,
            format!("control.json names pid {pid} at {addr}, which does not answer (stale)"),
        )
        .fix("nothing to do: the next command that needs a host starts one and replaces it"),
        (None, None) => Check::new(
            "control-file",
            Outcome::Ok,
            if hekma_host::control_file(root).exists() {
                "control.json is unreadable or from another build, so no host is used from it"
            } else {
                "no host is running (no control.json)"
            },
        ),
    }
}

/// The schema and the Policy Rates, from a read-only open of the state.
fn store_checks(host_is_older_build: bool) -> Vec<Check> {
    match hekma_engine::Engine::open_read_only(None) {
        Ok(engine) => {
            let schema = Check::new(
                "schema",
                Outcome::Ok,
                "the state database is at the schema this build reads (or not created yet)",
            );
            let rate = match engine.blocking().policies() {
                Ok(policies) => rate_check(
                    policies
                        .iter()
                        .map(|policy| {
                            policy.rates.len() + usize::from(policy.limits.rate.is_some())
                        })
                        .sum(),
                ),
                Err(err) => Check::new(
                    "rate",
                    Outcome::Skip,
                    format!("the Policies could not be read: {err}"),
                ),
            };
            vec![schema, rate]
        }
        Err(hekma_engine::RegistryError::Store(
            hekma_engine::ports::StoreError::NeedsMigration { found, current },
        )) => {
            let schema = Check::new(
                "schema",
                Outcome::Warn,
                format!("the state database is at schema v{found}; this build reads v{current}"),
            );
            let schema = if host_is_older_build {
                schema.fix(
                    "the running host is from an older build and does not migrate it: stop its \
                     agents, end it, and the next command starts a host that migrates",
                )
            } else {
                schema.fix("the next host start migrates it (`hekma serve`, or any agent command)")
            };
            vec![
                schema,
                Check::new("rate", Outcome::Skip, "the Policies wait for the migration"),
            ]
        }
        Err(err) => vec![
            Check::new(
                "schema",
                Outcome::Fail,
                format!("the state database cannot be read: {err}"),
            )
            .fix("check the state directory's permissions and free space"),
            Check::new("rate", Outcome::Skip, "the Policies could not be read"),
        ],
    }
}

/// Whether any Policy prices a model.
fn rate_check(rates: usize) -> Check {
    if rates > 0 {
        Check::new(
            "rate",
            Outcome::Ok,
            format!(
                "{rates} Policy Rate{} price model calls",
                if rates == 1 { "" } else { "s" }
            ),
        )
    } else {
        Check::new(
            "rate",
            Outcome::Warn,
            "no Policy sets a Rate, so dollar figures stay `—` (a Rate in an agent's own config \
             still prices that agent)",
        )
        .fix(
            "hekma policy change default --rate-for <model> --rate-input <dollars per 1M> \
             --rate-output <dollars per 1M>",
        )
    }
}

/// The host's own handoff check (`GET /v0/host`'s `handoff_check`).
fn handoff_check(live: Option<Option<&Value>>) -> Check {
    let Some(host) = live else {
        return Check::new(
            "handoff",
            Outcome::Skip,
            "host-only: no host is running, and doctor never starts one",
        );
    };
    let Some(host) = host else {
        return Check::new(
            "handoff",
            Outcome::Skip,
            "the host did not answer GET /v0/host",
        );
    };
    if host["handoff"].as_bool() != Some(true) {
        return Check::new(
            "handoff",
            Outcome::Skip,
            "Handoff Mode is off, so a host stop stops its agents",
        );
    }
    let detail = host["handoff_check_detail"].as_str().unwrap_or("");
    match host["handoff_check"].as_str() {
        Some("verified") => Check::new("handoff", Outcome::Ok, format!("verified: {detail}")),
        Some("unsafe") => Check::new(
            "handoff",
            Outcome::Warn,
            format!("unsafe: the service manager would stop the agents with the host ({detail})"),
        )
        .fix("see docs/hosting.md: run the host so its service manager leaves the agents running"),
        _ => Check::new(
            "handoff",
            Outcome::Skip,
            format!("the host could not verify it: {detail}"),
        ),
    }
}

/// What the terminal checks read: the environment and the streams.
#[derive(Clone, Debug, Default)]
pub(crate) struct TerminalFacts {
    pub(crate) stdout_colour: bool,
    pub(crate) stderr_colour: bool,
    /// The first of `LC_ALL`, `LC_CTYPE`, `LANG` that is set: its name and
    /// value.
    pub(crate) locale: Option<(&'static str, String)>,
    pub(crate) term: Option<String>,
    pub(crate) columns_env: Option<String>,
    /// The terminal's width when stdout is one.
    pub(crate) terminal_width: Option<u16>,
}

impl TerminalFacts {
    fn read() -> Self {
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().find_map(|name| {
            std::env::var(name)
                .ok()
                .filter(|value| !value.is_empty())
                .map(|value| (name, value))
        });
        let term = console::Term::stdout();
        Self {
            stdout_colour: console::colors_enabled(),
            stderr_colour: console::colors_enabled_stderr(),
            locale,
            term: std::env::var("TERM").ok(),
            columns_env: std::env::var("COLUMNS").ok(),
            terminal_width: term
                .is_term()
                .then(|| term.size_checked().map(|(_, cols)| cols))
                .flatten(),
        }
    }
}

/// Colour, UTF-8 and width.
pub(crate) fn terminal_checks(facts: &TerminalFacts) -> Vec<Check> {
    let word = |on: bool| if on { "coloured" } else { "plain" };
    let colour = Check::new(
        "terminal-colour",
        Outcome::Ok,
        format!(
            "stdout {}, stderr {} (--color, NO_COLOR and CLICOLOR_FORCE decide)",
            word(facts.stdout_colour),
            word(facts.stderr_colour)
        ),
    );
    let utf8 = match &facts.locale {
        None => Check::new(
            "terminal-utf8",
            Outcome::Ok,
            "no locale is set (read as UTF-8)",
        ),
        Some((name, value)) => {
            let lower = value.to_ascii_lowercase();
            if lower.contains("utf-8") || lower.contains("utf8") {
                Check::new(
                    "terminal-utf8",
                    Outcome::Ok,
                    format!("UTF-8 ({name}={value})"),
                )
            } else {
                Check::new(
                    "terminal-utf8",
                    Outcome::Warn,
                    format!(
                        "{name}={value} is not a UTF-8 locale: marks such as `…`, `—`, `→` and \
                         `✓` may print wrongly"
                    ),
                )
                .fix("use a UTF-8 locale, such as LANG=en_US.UTF-8")
            }
        }
    };
    let utf8 = match &facts.term {
        Some(term) if term == "dumb" && utf8.status == Outcome::Ok => Check::new(
            "terminal-utf8",
            Outcome::Ok,
            format!("{} · TERM=dumb", utf8.detail),
        ),
        _ => utf8,
    };
    let width = match (&facts.columns_env, facts.terminal_width) {
        (Some(columns), _) => format!("{columns} columns (COLUMNS)"),
        (None, Some(cols)) => format!("{cols} columns (the terminal)"),
        (None, None) => "stdout is not a terminal: tables lay out to 80 columns".to_string(),
    };
    vec![
        colour,
        utf8,
        Check::new("terminal-width", Outcome::Ok, width),
    ]
}

/// The human report: one line per check (mark, id, detail), the fix
/// indented below, then the tally.
pub(crate) fn render(document: &DoctorDocument) -> Vec<String> {
    let width = document
        .checks
        .iter()
        .map(|check| check.id.len())
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for check in &document.checks {
        lines.push(format!(
            "{} {:<width$}  {}",
            check.status.mark(),
            check.id,
            check.detail
        ));
        if let Some(fix) = &check.fix {
            lines.push(format!(
                "  {:<width$}  {}",
                "",
                paint(Role::Quiet, format!("fix: {fix}"))
            ));
        }
    }
    let count = |outcome: Outcome| {
        document
            .checks
            .iter()
            .filter(|check| check.status == outcome)
            .count()
    };
    lines.push(String::new());
    lines.push(paint(
        Role::Quiet,
        format!(
            "{} checks: {} ok · {} to look at · {} failed · {} not checked here",
            document.checks.len(),
            count(Outcome::Ok),
            count(Outcome::Warn),
            count(Outcome::Fail),
            count(Outcome::Skip)
        ),
    ));
    lines
}

/// `text` in `role`'s colour on stdout (plain with colour off).
fn paint(role: Role, text: impl std::fmt::Display) -> String {
    Look::stdout().paint(role, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(lines: Vec<String>) -> String {
        lines
            .iter()
            .map(|line| console::strip_ansi_codes(line).into_owned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn an_absent_or_owner_only_file_passes_and_a_platform_without_the_check_skips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.toml");
        assert_eq!(
            owner_only_check("secrets-file", &path, true).status,
            Outcome::Ok
        );
        std::fs::write(&path, "A = \"b\"\n").unwrap();
        hekma_engine::restrict_to_owner(&path).unwrap();
        let checked = owner_only_check("secrets-file", &path, true);
        assert_eq!(checked.status, Outcome::Ok, "{checked:?}");
        let skipped = owner_only_check("secrets-file", &path, false);
        assert_eq!(skipped.status, Outcome::Skip);
        assert!(skipped.detail.contains("not checked here"), "{skipped:?}");
    }

    #[test]
    fn a_file_others_can_read_fails_with_its_fix_where_the_check_applies() {
        if !hekma_engine::owner_only_file_check_applies() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("secrets.toml");
        std::fs::write(&path, "A = \"b\"\n").unwrap();
        // Readable by others: what `chmod 644` leaves (set through the
        // shell, so this file holds no OS cfg).
        let status = std::process::Command::new("chmod")
            .arg("644")
            .arg(&path)
            .status()
            .unwrap();
        assert!(status.success());
        let check = owner_only_check("secrets-file", &path, true);
        assert_eq!(check.status, Outcome::Fail, "{check:?}");
        assert!(
            check.detail.contains("readable only by its owner"),
            "{check:?}"
        );
        assert!(!check.detail.contains("fix it with"), "{check:?}");
        assert!(check.fix.unwrap().starts_with("chmod 600 "));
    }

    #[test]
    fn the_state_checks_cover_a_missing_a_present_and_a_wrong_state_directory() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope");
        let checks = state_checks(&missing, &missing.join("secrets.toml"));
        assert_eq!(checks[0].status, Outcome::Ok);
        assert!(checks[0].detail.contains("not created yet"));
        assert_eq!(checks[1].status, Outcome::Skip);
        let checks = state_checks(dir.path(), &dir.path().join("secrets.toml"));
        assert_eq!(checks[0].detail, dir.path().display().to_string());
        assert!(
            checks[3].detail.contains("no shim-host-key"),
            "{:?}",
            checks[3]
        );
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        let checks = state_checks(&file, &file.join("secrets.toml"));
        assert_eq!(checks[0].status, Outcome::Fail);
    }

    #[test]
    fn the_control_file_check_tells_a_live_host_from_a_stale_file() {
        let dir = tempfile::tempdir().unwrap();
        let live = LiveHost {
            pid: 1,
            addr: "127.0.0.1:9".into(),
            skew: None,
            host: None,
        };
        assert_eq!(
            control_check(Some(&live), None, dir.path()).status,
            Outcome::Ok
        );
        let stale = control_check(None, Some((7, "127.0.0.1:9".into())), dir.path());
        assert_eq!(stale.status, Outcome::Warn);
        assert!(stale.detail.contains("pid 7"));
        let none = control_check(None, None, dir.path());
        assert_eq!(none.detail, "no host is running (no control.json)");
        std::fs::write(hekma_host::control_file(dir.path()), "garbage").unwrap();
        let garbled = control_check(None, None, dir.path());
        assert!(garbled.detail.contains("unreadable"), "{garbled:?}");
    }

    #[test]
    fn rates_and_the_handoff_check_read_what_the_host_reports() {
        assert_eq!(rate_check(0).status, Outcome::Warn);
        assert_eq!(rate_check(1).detail, "1 Policy Rate price model calls");
        assert_eq!(rate_check(2).status, Outcome::Ok);
        assert_eq!(handoff_check(None).status, Outcome::Skip);
        assert_eq!(handoff_check(Some(None)).status, Outcome::Skip);
        let off = serde_json::json!({"handoff": false});
        assert!(handoff_check(Some(Some(&off))).detail.contains("off"));
        let host = |check: &str| {
            serde_json::json!({
                "handoff": true, "handoff_check": check, "handoff_check_detail": "d"
            })
        };
        assert_eq!(
            handoff_check(Some(Some(&host("verified")))).status,
            Outcome::Ok
        );
        assert_eq!(
            handoff_check(Some(Some(&host("unsafe")))).status,
            Outcome::Warn
        );
        assert_eq!(
            handoff_check(Some(Some(&host("unverified")))).status,
            Outcome::Skip
        );
    }

    #[test]
    fn the_terminal_checks_read_colour_locale_and_width() {
        let facts = TerminalFacts {
            stdout_colour: true,
            stderr_colour: false,
            locale: Some(("LANG", "en_US.UTF-8".into())),
            term: Some("xterm-256color".into()),
            columns_env: None,
            terminal_width: Some(120),
        };
        let checks = terminal_checks(&facts);
        assert_eq!(
            checks[0].detail,
            "stdout coloured, stderr plain (--color, NO_COLOR and CLICOLOR_FORCE decide)"
        );
        assert_eq!(checks[1].detail, "UTF-8 (LANG=en_US.UTF-8)");
        assert_eq!(checks[2].detail, "120 columns (the terminal)");
        let latin = TerminalFacts {
            locale: Some(("LC_ALL", "C".into())),
            columns_env: Some("80".into()),
            ..TerminalFacts::default()
        };
        let checks = terminal_checks(&latin);
        assert_eq!(checks[1].status, Outcome::Warn);
        assert_eq!(checks[2].detail, "80 columns (COLUMNS)");
        let dumb = TerminalFacts {
            term: Some("dumb".into()),
            ..TerminalFacts::default()
        };
        let checks = terminal_checks(&dumb);
        assert_eq!(
            checks[1].detail,
            "no locale is set (read as UTF-8) · TERM=dumb"
        );
        assert!(checks[2].detail.starts_with("stdout is not a terminal"));
        assert!(!TerminalFacts::read().stdout_colour || console::colors_enabled());
    }

    #[test]
    fn the_report_lists_each_check_with_its_fix_and_a_tally() {
        let document = DoctorDocument {
            schema_version: DOCTOR_SCHEMA_VERSION,
            ok: false,
            checks: vec![
                Check::new("state-dir", Outcome::Ok, "<state>"),
                Check::new("secrets-file", Outcome::Fail, "readable by others")
                    .fix("chmod 600 '<state>/secrets.toml'"),
                Check::new("tls", Outcome::Skip, "host-only"),
                Check::new("rate", Outcome::Warn, "no Rate"),
            ],
        };
        assert_eq!(
            plain(render(&document)),
            "✓ state-dir     <state>\n\
             ✗ secrets-file  readable by others\n\
             \x20               fix: chmod 600 '<state>/secrets.toml'\n\
             - tls           host-only\n\
             ! rate          no Rate\n\
             \n\
             4 checks: 1 ok · 1 to look at · 1 failed · 1 not checked here"
        );
        let json = serde_json::to_value(&document).unwrap();
        assert_eq!(json["checks"][1]["status"], "fail");
        assert!(json["checks"][0].get("fix").is_none());
    }
}
