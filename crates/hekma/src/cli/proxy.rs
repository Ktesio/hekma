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

/// The `--json` document's schema version (the proxy family).
const PROXY_DOCUMENT_SCHEMA_VERSION: u32 = 1;

fn word(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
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
    let url = port.map(|port| format!("http://127.0.0.1:{port}"));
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
    match &url {
        Some(url) => println!("metering proxy {url}"),
        None => println!(
            "metering proxy: no address recorded yet (the first `hekma serve` records one)"
        ),
    }
    if forced {
        println!(
            "identity-headers {} (forced by a serve flag; the stored setting is {})",
            word(effective),
            word(stored)
        );
    } else {
        println!("identity-headers {}", word(effective));
    }
    Ok(())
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
/// (what `show` prints), and are `null` only when none was ever recorded.
fn set_document(answer: &Value, recorded_port: Option<u16>) -> Value {
    let (url, port) = match (answer["port"].as_u64(), recorded_port) {
        (Some(_), _) => (answer["url"].clone(), answer["port"].clone()),
        (None, Some(port)) => (json!(format!("http://127.0.0.1:{port}")), json!(port)),
        (None, None) => (Value::Null, Value::Null),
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
    }
}
