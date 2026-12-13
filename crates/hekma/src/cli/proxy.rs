//! `hekma proxy` (story 21-8): the shared Metering Proxy's Operator
//! settings. `show` reads the state directory read-only and starts no
//! Service Host (a running host is asked, never started, whether a serve
//! flag overrides the stored setting); `set` is one `PATCH /v0/proxy`
//! routed to the state root's local Service Host, which stores the setting
//! and publishes it before it answers, so the very next forwarded call
//! follows it.

use std::time::Duration;

use serde_json::{json, Value};

use super::agent::{open_read_only_engine, route, state_root, RoutedError};
use super::host_client::{CallError, HostClient};
use crate::cli::run::map_run_code;
use crate::ui;

/// The `--json` document's schema version (the proxy family).
const PROXY_DOCUMENT_SCHEMA_VERSION: u32 = 1;

fn word(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

/// The proxy's local base URL: the address a running host reports when it
/// serves the recorded `port`, else the recorded port on `127.0.0.1` (the
/// default bind), else none (no port was ever recorded).
pub(crate) fn local_url(port: Option<u16>, reported: Option<&str>) -> Option<String> {
    let port = port?;
    match reported {
        Some(url) if url.ends_with(&format!(":{port}")) => Some(url.to_string()),
        _ => Some(format!("http://127.0.0.1:{port}")),
    }
}

/// `hekma proxy show [--json]`.
pub fn show(json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let stored = engine
        .blocking()
        .proxy_settings()
        .map_err(|err| map_run_code(err.code(), err.to_string()))?
        .stored_identity_headers;
    let port = engine.recorded_metering_port();
    drop(engine);
    // A running host knows its serve flag; ask it (bounded), never start one.
    let live = state_root()
        .ok()
        .and_then(|root| HostClient::find(&root))
        .and_then(|host| {
            host.bounded(Duration::from_secs(5))
                .call("GET", "/v0/proxy", None)
                .ok()
                .flatten()
        });
    let forced = live
        .as_ref()
        .and_then(|doc| doc["forced_by_flag"].as_bool())
        .unwrap_or(false);
    let effective = live
        .as_ref()
        .and_then(|doc| doc["identity_headers"].as_bool())
        .unwrap_or(stored);
    // A running host knows the address it is bound to (an IPv6 loopback bind
    // is `http://[::1]:<port>`); otherwise the recorded port on 127.0.0.1.
    let url = local_url(port, live.as_ref().and_then(|doc| doc["url"].as_str()));
    if json {
        let document = json!({
            "schema_version": PROXY_DOCUMENT_SCHEMA_VERSION,
            "url": url,
            "port": port,
            "identity_headers": effective,
            "stored_identity_headers": stored,
            "forced_by_flag": forced,
        });
        println!("{}", serde_json::to_string_pretty(&document).unwrap());
        return Ok(());
    }
    proxy_card(
        ui::Look::stdout(),
        url.as_deref(),
        effective,
        stored,
        forced,
    )
    .print();
    Ok(())
}

/// `hekma proxy show` (plan PR 2.5b): one card — the address and the
/// identity-header setting in force.
fn proxy_card(
    look: ui::Look,
    url: Option<&str>,
    effective: bool,
    stored: bool,
    forced: bool,
) -> ui::card::Card {
    let address = match url {
        Some(url) => url.to_string(),
        None => "no address recorded yet (the first `hekma serve` records one)".to_string(),
    };
    let headers = if forced {
        format!(
            "{} (forced by a serve flag; the stored setting is {})",
            word(effective),
            word(stored)
        )
    } else {
        word(effective).to_string()
    };
    ui::card::Card::new(ui::card::heading(look, "Metering proxy", None)).fields(vec![
        ("ADDRESS".to_string(), address),
        ("IDENTITY HEADERS".to_string(), headers),
    ])
}

/// `hekma proxy set identity-headers <on|off> [--json]`.
pub fn set(on: bool, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let routed = route(
        "PATCH",
        "/v0/proxy",
        Some(json!({ "identity_headers": on })),
    )
    .map_err(|err| match err {
        RoutedError::Call(CallError::Coded { code, message }) => map_run_code(&code, message),
        other => other.into_diagnostic(),
    })?;
    let document = routed.value.unwrap_or(Value::Null);
    if json {
        // A proxy that is not running answers no address; fall back to the
        // recorded port, as `show` does.
        let recorded = if document["port"].is_u64() {
            None
        } else {
            open_read_only_engine()
                .ok()
                .and_then(|engine| engine.recorded_metering_port())
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&set_document(&document, recorded)).unwrap()
        );
        return Ok(());
    }
    println!("{}", set_line(on, &document));
    if let Some(note) = forced_note(on, &document) {
        crate::ui::note(note);
    }
    Ok(())
}

/// The `set --json` document: the shape `show --json` prints, so a script
/// reads one shape from both. `url` and `port` ride along from the host's
/// answer; when the proxy is not running they fall back to the recorded port
/// through [`local_url`] (what `show` prints), and are `null` only when none
/// was ever recorded.
fn set_document(answer: &Value, recorded_port: Option<u16>) -> Value {
    // The address logic `show` uses: the host's own address for the port it
    // reports (an IPv6 loopback bind is `http://[::1]:<port>`), else the
    // recorded port on 127.0.0.1.
    let reported = answer["port"].as_u64().and_then(|p| u16::try_from(p).ok());
    let port = reported.or(recorded_port);
    let url = local_url(port, answer["url"].as_str());
    let (url, port) = match (url, port) {
        (Some(url), Some(port)) => (json!(url), json!(port)),
        _ => (Value::Null, Value::Null),
    };
    json!({
        "schema_version": PROXY_DOCUMENT_SCHEMA_VERSION,
        "url": url,
        "port": port,
        "identity_headers": answer["identity_headers"],
        "stored_identity_headers": answer["stored_identity_headers"],
        "forced_by_flag": answer["forced_by_flag"],
    })
}

/// The first line of `set`: when to expect the stored change. Under a host
/// run started with a serve flag the flag keeps the setting, so the change
/// applies from the next start without it, not to the next forwarded call.
fn set_line(on: bool, answer: &Value) -> String {
    if answer["forced_by_flag"].as_bool() == Some(true) {
        format!(
            "identity-headers {}: stored; applies from the next start without the serve flag",
            word(on)
        )
    } else {
        format!(
            "identity-headers {}: applies to the next forwarded call",
            word(on)
        )
    }
}

/// The note under `set` when a serve flag keeps the setting.
fn forced_note(on: bool, answer: &Value) -> Option<String> {
    (answer["forced_by_flag"].as_bool() == Some(true)).then(|| {
        format!(
            "this host run was started with a serve flag that keeps identity headers {}; the \
             stored setting applies from the next start without it",
            word(answer["identity_headers"].as_bool().unwrap_or(on))
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_proxy_card_names_the_address_and_a_forced_setting() {
        let look = crate::ui::testing::plain();
        let text = proxy_card(look, Some("http://127.0.0.1:4693"), true, false, true)
            .render(look, 132)
            .join("\n");
        assert_eq!(
            text,
            "▸ Metering proxy\n\nADDRESS           http://127.0.0.1:4693\n\
             IDENTITY HEADERS  on (forced by a serve flag; the stored setting is off)"
        );
        let text = proxy_card(look, None, false, false, false)
            .render(look, 132)
            .join("\n");
        assert!(
            text.contains("ADDRESS           no address recorded yet"),
            "{text}"
        );
        assert!(text.ends_with("IDENTITY HEADERS  off"), "{text}");
    }

    #[test]
    fn set_says_when_the_stored_change_applies() {
        let free = json!({"identity_headers": false, "stored_identity_headers": false,
                          "forced_by_flag": false});
        assert_eq!(
            set_line(false, &free),
            "identity-headers off: applies to the next forwarded call"
        );
        assert!(forced_note(false, &free).is_none());
        // Under a serve flag the first line no longer contradicts the note.
        let forced = json!({"identity_headers": true, "stored_identity_headers": false,
                            "forced_by_flag": true});
        let line = set_line(false, &forced);
        assert!(!line.contains("next forwarded call"), "{line}");
        assert!(
            line.contains("from the next start without the serve flag"),
            "{line}"
        );
        let note = forced_note(false, &forced).unwrap();
        assert!(note.contains("keeps identity headers on"), "{note}");
        assert!(note.contains("from the next start without it"), "{note}");
    }

    #[test]
    fn set_json_carries_the_same_shape_as_show_json() {
        let answer = json!({
            "schema_version": 1,
            "running": true,
            "url": "http://127.0.0.1:4693",
            "port": 4693,
            "tls": false,
            "identity_headers": true,
            "stored_identity_headers": false,
            "forced_by_flag": true,
        });
        let set = set_document(&answer, Some(9999));
        assert_eq!(set["url"], "http://127.0.0.1:4693");
        assert_eq!(set["port"], 4693);
        assert_eq!(set["identity_headers"], true);
        assert_eq!(set["stored_identity_headers"], false);
        assert_eq!(set["forced_by_flag"], true);
        // The same keys `show --json` prints (and nothing else).
        let keys: Vec<&str> = set
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut expected = vec![
            "forced_by_flag",
            "identity_headers",
            "port",
            "schema_version",
            "stored_identity_headers",
            "url",
        ];
        let mut keys = keys;
        keys.sort_unstable();
        expected.sort_unstable();
        assert_eq!(keys, expected);
        // A proxy that is not running answers no url or port: the recorded
        // port stands in, as `show --json` prints it ...
        let down = set_document(&json!({"identity_headers": true}), Some(4693));
        assert_eq!(down["url"], "http://127.0.0.1:4693");
        assert_eq!(down["port"], 4693);
        // ... and only an address never recorded is `null`.
        let never = set_document(&json!({"identity_headers": true}), None);
        assert!(never["url"].is_null() && never["port"].is_null());
        // A running proxy bound to an IPv6 loopback address keeps its own
        // address, as `show` prints it (not a hard-coded 127.0.0.1).
        let v6 = set_document(
            &json!({"url": "http://[::1]:4693", "port": 4693, "identity_headers": true}),
            Some(4693),
        );
        assert_eq!(v6["url"], "http://[::1]:4693");
        assert_eq!(v6["port"], 4693);
        // A report for another port than the answer's own is not trusted.
        let stale = set_document(
            &json!({"url": "http://[::1]:9", "port": 4693, "identity_headers": true}),
            None,
        );
        assert_eq!(stale["url"], "http://127.0.0.1:4693");
    }

    #[test]
    fn the_local_url_is_the_hosts_own_address_for_the_recorded_port() {
        // No port was ever recorded: nothing to show, whatever a host says.
        assert_eq!(local_url(None, Some("http://[::1]:4693")), None);
        assert_eq!(local_url(None, None), None);
        // A running host's address (an IPv6 loopback bind) wins...
        assert_eq!(
            local_url(Some(4693), Some("http://[::1]:4693")).as_deref(),
            Some("http://[::1]:4693")
        );
        // ...the default bind is 127.0.0.1...
        assert_eq!(
            local_url(Some(4693), None).as_deref(),
            Some("http://127.0.0.1:4693")
        );
        // ...and a report for another port (a stale file) is not trusted.
        assert_eq!(
            local_url(Some(4693), Some("http://[::1]:9")).as_deref(),
            Some("http://127.0.0.1:4693")
        );
    }
}
