//! `hekma status [--json]` (plan 3.1): one screen of where things stand —
//! the Service Host, the metering proxy, the Fleet, the Runs that need you,
//! and whether an update is out.
//!
//! * **Never starts a host.** The host is found through `control.json`
//!   ([`HostClient::find`]); the state is read through a read-only engine
//!   open of its own (no host is started even when the database needs a
//!   migration: that is reported instead).
//! * **The UPDATE row reads the cache only.** It shows what the last passive
//!   check stored, never asks the network, and so never blocks; with
//!   `HEKMA_NO_UPDATE_CHECK`, `KTESIO_NO_UPDATE_CHECK` or `CI` set it says
//!   checks are off. `status` itself runs no passive check.
//! * **`--json`** prints one document, `schema_version: 1` (D12), documented
//!   in docs/output.md.
//!
//! Exit `0` whatever it finds (a missing host or an unreadable state is a
//! finding, shown); `1` only when the state directory cannot be resolved.

use std::collections::BTreeMap;
use std::time::Duration;

use hekma_engine::{ListRunsQuery, ListingView};
use serde::Serialize;
use serde_json::Value;

use super::agent::state_root;
use super::host_client::HostClient;
use crate::ui;
use crate::ui::palette::Role;
use crate::ui::Look;
use crate::update_check::{self, CachedUpdate};

/// The `--json` document's schema version (D12).
pub(crate) const STATUS_SCHEMA_VERSION: u32 = 1;

/// The bound on each call to a running host.
const HOST_CALL_BOUND: Duration = Duration::from_secs(5);

/// The width of the row labels.
const LABEL_WIDTH: usize = 9;

/// The whole `status` document.
#[derive(Debug, Serialize)]
pub(crate) struct StatusDocument {
    pub(crate) schema_version: u32,
    pub(crate) host: HostStatus,
    pub(crate) proxy: ProxyStatus,
    pub(crate) state: StateStatus,
    /// `null` when the state cannot be read.
    pub(crate) fleet: Option<FleetStatus>,
    /// `null` when the state cannot be read.
    pub(crate) runs: Option<RunsStatus>,
    pub(crate) update: UpdateStatus,
}

/// The HOST row.
#[derive(Debug, Default, Serialize)]
pub(crate) struct HostStatus {
    /// A host answers on the address `control.json` names.
    pub(crate) running: bool,
    /// The host's pid (also given for a stale `control.json`).
    pub(crate) pid: Option<u32>,
    /// The hekma build the host runs.
    pub(crate) hekma_version: Option<String>,
    /// The local endpoint's address.
    pub(crate) control: Option<String>,
    /// A CLI command auto-started it (it exits when idle).
    pub(crate) autostarted: Option<bool>,
    /// The host runs another hekma build than this command.
    pub(crate) version_skew: bool,
    /// `control.json` names a host that does not answer.
    pub(crate) stale_control_file: bool,
    /// `GET /v0/host`'s `event_streams` (since 0.13.0; `null` from an older
    /// host or with none running).
    pub(crate) event_streams: Option<Value>,
}

/// The PROXY row.
#[derive(Debug, Default, Serialize)]
pub(crate) struct ProxyStatus {
    /// Its local base URL (the running host's, else the recorded port's).
    pub(crate) url: Option<String>,
    /// Whether identity headers go to the provider (the running host's
    /// effective value, else the stored one).
    pub(crate) identity_headers: Option<bool>,
}

/// The state database, as this build reads it.
#[derive(Debug, Default, Serialize)]
pub(crate) struct StateStatus {
    /// `current`, `migration-pending` or `unreadable`.
    pub(crate) schema: String,
    /// On `migration-pending`: the schema found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) found: Option<i64>,
    /// On `migration-pending`: the schema this build reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) current: Option<i64>,
    /// On `unreadable`: why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) detail: Option<String>,
}

/// The FLEET row.
#[derive(Debug, Default, Serialize)]
pub(crate) struct FleetStatus {
    /// Registered agents.
    pub(crate) agents: u64,
    /// Agents per Lifecycle State.
    pub(crate) states: BTreeMap<String, u64>,
}

/// The RUNS row: the counts `hekma ps` reads.
#[derive(Debug, Default, Serialize)]
pub(crate) struct RunsStatus {
    /// The Runs `hekma ps` lists (the exceptions view).
    pub(crate) need_you: u64,
    /// `active` Runs with no Anomaly.
    pub(crate) healthy_open: u64,
}

/// The UPDATE row.
#[derive(Debug, Default, Serialize)]
pub(crate) struct UpdateStatus {
    /// `up-to-date`, `available`, `unknown` (nothing cached yet) or
    /// `disabled`.
    pub(crate) state: String,
    /// This build.
    pub(crate) current: String,
    /// The cached latest release.
    pub(crate) latest: Option<String>,
    /// When the cached result was checked (RFC 3339).
    pub(crate) checked_at: Option<String>,
    /// The variable that turned checks off.
    pub(crate) disabled_by: Option<String>,
}

/// `hekma status [--json]`.
pub fn run(json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let root = state_root()?;
    let document = gather(&root);
    if json {
        println!("{}", serde_json::to_string_pretty(&document)?);
    } else {
        for line in render(&document) {
            println!("{line}");
        }
    }
    Ok(())
}

/// Read everything `status` shows, never starting a host.
pub(crate) fn gather(root: &std::path::Path) -> StatusDocument {
    let mut host_status = HostStatus::default();
    let mut live_proxy = None;
    match HostClient::find(root) {
        Some(host) => {
            host_status.running = true;
            host_status.pid = Some(host.pid);
            host_status.hekma_version = Some(host.hekma_version().to_string());
            host_status.control = Some(host.addr().to_string());
            host_status.autostarted = Some(host.autostarted());
            host_status.version_skew = host.skewed_version().is_some();
            let host = host.bounded(HOST_CALL_BOUND);
            host_status.event_streams = host
                .call("GET", "/v0/host", None)
                .ok()
                .flatten()
                .and_then(|doc| doc.get("event_streams").cloned())
                .filter(|streams| !streams.is_null());
            live_proxy = host.call("GET", "/v0/proxy", None).ok().flatten();
        }
        None => {
            if let Ok(discovery) = hekma_host::read_discovery(root) {
                host_status.stale_control_file = true;
                host_status.pid = Some(discovery.pid);
                host_status.hekma_version = Some(discovery.hekma_version);
                host_status.control = Some(discovery.addr.to_string());
            }
        }
    }
    let mut proxy = ProxyStatus::default();
    let mut state = StateStatus {
        schema: "current".to_string(),
        ..StateStatus::default()
    };
    let (mut fleet, mut runs) = (None, None);
    match hekma_engine::Engine::open_read_only(None) {
        Ok(engine) => {
            let facade = engine.blocking();
            let stored = facade
                .proxy_settings()
                .ok()
                .map(|settings| settings.stored_identity_headers);
            proxy.identity_headers = live_proxy
                .as_ref()
                .and_then(|doc| doc["identity_headers"].as_bool())
                .or(stored);
            proxy.url = super::proxy::local_url(
                engine.recorded_metering_port(),
                live_proxy.as_ref().and_then(|doc| doc["url"].as_str()),
            );
            match facade.fleet() {
                Ok(entries) => {
                    let mut states = BTreeMap::new();
                    for entry in &entries {
                        *states.entry(entry.state.as_str().to_string()).or_insert(0) += 1;
                    }
                    fleet = Some(FleetStatus {
                        agents: entries.len() as u64,
                        states,
                    });
                }
                Err(err) => unreadable(&mut state, err.to_string()),
            }
            match facade.list_runs(ListRunsQuery {
                view: ListingView::Exceptions,
                selector: None,
                after: None,
                limit: 1,
            }) {
                Ok(listing) => {
                    runs = Some(RunsStatus {
                        need_you: listing.counts.listed,
                        healthy_open: listing.counts.healthy_open,
                    })
                }
                Err(err) => unreadable(&mut state, err.to_string()),
            }
        }
        Err(hekma_engine::RegistryError::Store(
            hekma_engine::ports::StoreError::NeedsMigration { found, current },
        )) => {
            state.schema = "migration-pending".to_string();
            state.found = Some(found);
            state.current = Some(current);
        }
        Err(err) => unreadable(&mut state, err.to_string()),
    }
    if proxy.url.is_none() {
        proxy.url = live_proxy
            .as_ref()
            .and_then(|doc| doc["url"].as_str())
            .map(str::to_string);
    }
    StatusDocument {
        schema_version: STATUS_SCHEMA_VERSION,
        host: host_status,
        proxy,
        state,
        fleet,
        runs,
        update: update_status(update_check::cached_update()),
    }
}

fn unreadable(state: &mut StateStatus, detail: String) {
    state.schema = "unreadable".to_string();
    state.detail.get_or_insert(detail);
}

/// The UPDATE row from the cached result.
fn update_status(cached: CachedUpdate) -> UpdateStatus {
    let current = env!("CARGO_PKG_VERSION").to_string();
    match cached {
        CachedUpdate::Disabled(name) => UpdateStatus {
            state: "disabled".to_string(),
            current,
            disabled_by: Some(name.to_string()),
            ..UpdateStatus::default()
        },
        CachedUpdate::Unknown => UpdateStatus {
            state: "unknown".to_string(),
            current,
            ..UpdateStatus::default()
        },
        CachedUpdate::UpToDate {
            latest,
            checked_at_unix_secs,
        } => UpdateStatus {
            state: "up-to-date".to_string(),
            current,
            latest: Some(latest),
            checked_at: Some(hekma_engine::format_rfc3339(checked_at_unix_secs)),
            disabled_by: None,
        },
        CachedUpdate::Available {
            latest,
            checked_at_unix_secs,
        } => UpdateStatus {
            state: "available".to_string(),
            current,
            latest: Some(latest),
            checked_at: Some(hekma_engine::format_rfc3339(checked_at_unix_secs)),
            disabled_by: None,
        },
    }
}

/// One labelled row: the label dim and padded, then the text.
fn row(label: &str, text: impl std::fmt::Display) -> String {
    format!(
        "{}{text}",
        paint(Role::Quiet, format!("{label:<LABEL_WIDTH$}"))
    )
}

fn plural(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// The human screen.
pub(crate) fn render(document: &StatusDocument) -> Vec<String> {
    let quiet = |text: &str| paint(Role::Quiet, text);
    let mut lines = Vec::new();
    let host = &document.host;
    let host_text = if host.running {
        let mut parts = vec![ui::status::state_word("running")];
        if let Some(pid) = host.pid {
            parts.push(format!("pid {pid}"));
        }
        if let Some(version) = &host.hekma_version {
            parts.push(format!("hekma {version}"));
        }
        if let Some(control) = &host.control {
            parts.push(format!("control {control}"));
        }
        if host.autostarted == Some(true) {
            parts.push(quiet("auto-started, exits when idle"));
        }
        let mut text = parts.join(" · ");
        if host.version_skew {
            text.push_str(&format!(
                " · {} this command is hekma {}",
                paint(Role::Warn, "!"),
                env!("CARGO_PKG_VERSION")
            ));
        }
        text
    } else if host.stale_control_file {
        format!(
            "{} · control.json names pid {}, which does not answer (stale; the next command \
             that needs a host replaces it)",
            ui::status::state_word("stopped"),
            host.pid
                .map_or_else(|| "?".to_string(), |pid| pid.to_string())
        )
    } else {
        format!(
            "{} · agent commands start one when they need it; `hekma serve` runs one",
            quiet("not running")
        )
    };
    lines.push(row("HOST", host_text));
    let proxy = &document.proxy;
    let proxy_text = match (&proxy.url, proxy.identity_headers) {
        (Some(url), Some(on)) => {
            format!("{url} · identity-headers {}", if on { "on" } else { "off" })
        }
        (Some(url), None) => url.clone(),
        (None, _) => quiet("no address recorded yet (the first host records one)"),
    };
    lines.push(row("PROXY", proxy_text));
    match document.state.schema.as_str() {
        "migration-pending" => lines.push(row(
            "STATE",
            format!(
                "{} the state database is at schema v{} and this build reads v{}; the next \
                 host start migrates it",
                paint(Role::Warn, "!"),
                document.state.found.unwrap_or_default(),
                document.state.current.unwrap_or_default()
            ),
        )),
        "unreadable" => lines.push(row(
            "STATE",
            format!(
                "{} unreadable: {}",
                paint(Role::Bad, "✗"),
                document.state.detail.as_deref().unwrap_or("")
            ),
        )),
        _ => {}
    }
    let fleet_text = match &document.fleet {
        Some(fleet) if fleet.agents == 0 => {
            format!(
                "0 agents · {}",
                quiet("register one with: hekma agent register")
            )
        }
        Some(fleet) => {
            let mut parts = vec![plural(fleet.agents, "agent", "agents")];
            for (state, count) in &fleet.states {
                parts.push(format!("{count} {}", ui::status::state_word(state)));
            }
            parts.join(" · ")
        }
        None => quiet("not read"),
    };
    lines.push(row("FLEET", fleet_text));
    let runs_text = match &document.runs {
        Some(runs) => {
            let mut text = format!(
                "{} need you · {} healthy open",
                runs.need_you, runs.healthy_open
            );
            if runs.need_you > 0 {
                text.push_str(&quiet(" · see them with: hekma ps"));
            }
            text
        }
        None => quiet("not read"),
    };
    lines.push(row("RUNS", runs_text));
    let update = &document.update;
    let update_text = match update.state.as_str() {
        "disabled" => quiet(&format!(
            "not checked ({} is set)",
            update.disabled_by.as_deref().unwrap_or("")
        )),
        "up-to-date" => format!(
            "up to date · hekma {}{}",
            update.current,
            quiet(&format!(
                " · checked {}",
                update.checked_at.as_deref().unwrap_or("")
            ))
        ),
        "available" => format!(
            "{} hekma {} is available (this is {}) · update with: hekma self-update",
            paint(Role::Warn, "!"),
            update.latest.as_deref().unwrap_or(""),
            update.current
        ),
        _ => quiet("not checked yet (other commands check at most once an hour)"),
    };
    lines.push(row("UPDATE", update_text));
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

    fn document() -> StatusDocument {
        StatusDocument {
            schema_version: STATUS_SCHEMA_VERSION,
            host: HostStatus::default(),
            proxy: ProxyStatus::default(),
            state: StateStatus {
                schema: "current".into(),
                ..StateStatus::default()
            },
            fleet: Some(FleetStatus::default()),
            runs: Some(RunsStatus::default()),
            update: update_status(CachedUpdate::Unknown),
        }
    }

    #[test]
    fn a_quiet_state_directory_reads_as_nothing_running() {
        let text = plain(render(&document()));
        assert_eq!(
            text,
            "HOST     not running · agent commands start one when they need it; `hekma serve` runs one\n\
             PROXY    no address recorded yet (the first host records one)\n\
             FLEET    0 agents · register one with: hekma agent register\n\
             RUNS     0 need you · 0 healthy open\n\
             UPDATE   not checked yet (other commands check at most once an hour)"
        );
    }

    #[test]
    fn a_running_host_its_fleet_and_runs() {
        let mut doc = document();
        doc.host = HostStatus {
            running: true,
            pid: Some(4812),
            hekma_version: Some("0.12.0".into()),
            control: Some("127.0.0.1:59607".into()),
            autostarted: Some(true),
            version_skew: true,
            stale_control_file: false,
            event_streams: None,
        };
        doc.proxy = ProxyStatus {
            url: Some("http://127.0.0.1:59606".into()),
            identity_headers: Some(true),
        };
        doc.fleet = Some(FleetStatus {
            agents: 3,
            states: BTreeMap::from([("registered".into(), 2), ("running".into(), 1)]),
        });
        doc.runs = Some(RunsStatus {
            need_you: 2,
            healthy_open: 1,
        });
        doc.update = update_status(CachedUpdate::Available {
            latest: "9.0.0".into(),
            checked_at_unix_secs: 0,
        });
        let text = plain(render(&doc));
        assert!(text.starts_with(
            "HOST     running · pid 4812 · hekma 0.12.0 · control 127.0.0.1:59607 · auto-started, exits when idle · ! this command is hekma"
        ), "{text}");
        assert!(
            text.contains("\nPROXY    http://127.0.0.1:59606 · identity-headers on\n"),
            "{text}"
        );
        assert!(
            text.contains("\nFLEET    3 agents · 2 registered · 1 running\n"),
            "{text}"
        );
        assert!(
            text.contains("\nRUNS     2 need you · 1 healthy open · see them with: hekma ps\n"),
            "{text}"
        );
        assert!(
            text.contains("\nUPDATE   ! hekma 9.0.0 is available (this is "),
            "{text}"
        );
        let json = serde_json::to_value(&doc).unwrap();
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["update"]["state"], "available");
        assert_eq!(json["update"]["checked_at"], "1970-01-01T00:00:00Z");
        assert_eq!(json["fleet"]["states"]["running"], 1);
    }

    #[test]
    fn a_stale_control_file_a_pending_migration_and_checks_turned_off() {
        let mut doc = document();
        doc.host = HostStatus {
            stale_control_file: true,
            pid: Some(77),
            ..HostStatus::default()
        };
        doc.proxy.url = Some("http://127.0.0.1:1".into());
        doc.state = StateStatus {
            schema: "migration-pending".into(),
            found: Some(31),
            current: Some(32),
            detail: None,
        };
        doc.fleet = None;
        doc.runs = None;
        doc.update = update_status(CachedUpdate::Disabled("HEKMA_NO_UPDATE_CHECK"));
        let text = plain(render(&doc));
        assert!(
            text.contains("HOST     stopped · control.json names pid 77, which does not answer"),
            "{text}"
        );
        assert!(text.contains("\nPROXY    http://127.0.0.1:1\n"), "{text}");
        assert!(
            text.contains(
                "STATE    ! the state database is at schema v31 and this build reads v32"
            ),
            "{text}"
        );
        assert!(
            text.contains("\nFLEET    not read\nRUNS     not read\n"),
            "{text}"
        );
        assert!(
            text.ends_with("UPDATE   not checked (HEKMA_NO_UPDATE_CHECK is set)"),
            "{text}"
        );
        let json = serde_json::to_value(&doc).unwrap();
        assert_eq!(json["state"]["found"], 31);
        assert!(json["fleet"].is_null());
        assert_eq!(json["update"]["disabled_by"], "HEKMA_NO_UPDATE_CHECK");
    }

    #[test]
    fn an_unreadable_state_and_an_up_to_date_build() {
        let mut doc = document();
        let mut state = StateStatus::default();
        unreadable(&mut state, "disk on fire".into());
        unreadable(&mut state, "second reason is not kept".into());
        doc.state = state;
        doc.update = update_status(CachedUpdate::UpToDate {
            latest: "0.1.0".into(),
            checked_at_unix_secs: 86_400,
        });
        let text = plain(render(&doc));
        assert!(
            text.contains("STATE    ✗ unreadable: disk on fire\n"),
            "{text}"
        );
        assert!(text.contains("UPDATE   up to date · hekma "), "{text}");
        assert!(text.ends_with(" · checked 1970-01-02T00:00:00Z"), "{text}");
    }
}
