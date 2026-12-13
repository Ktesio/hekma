//! `hekma binding` — endpoint bindings (the shared Metering Proxy's
//! Operator surface).
//!
//! A binding says: calls that arrive on this path prefix forward to this
//! upstream, and the Runs they are attributed to carry these labels. Reads
//! open `state.db` read-only and start no Service Host; each write is one
//! `/v0/bindings` call routed to the state root's local Service Host.
//!
//! `show` prints the CLIENT BASE URL — the proxy's recorded address with
//! the binding's prefix appended, the URL a client points at.

use hekma_engine::{BindingCredentialClass, BindingError};
use serde_json::{json, Value};

use super::agent::{open_read_only_engine, route, RoutedError};
use super::host_client::CallError;
use crate::cli::run::map_run_code;
use crate::error::RunInvalid;
use crate::ui;

/// The `--json` document's schema version (the binding family).
const BINDING_DOCUMENT_SCHEMA_VERSION: u32 = 1;

fn invalid(message: impl Into<String>) -> Box<dyn std::error::Error> {
    RunInvalid {
        message: message.into(),
        ..Default::default()
    }
    .into()
}

/// A routed refusal as the CLI's exit class.
fn routed_error(err: RoutedError) -> Box<dyn std::error::Error> {
    match err {
        RoutedError::Call(CallError::Coded { code, message }) => map_run_code(&code, message),
        other => other.into_diagnostic(),
    }
}

/// A local read's refusal as the CLI's exit class: the same code table a
/// routed write's `error.code` goes through, so the two never drift.
fn engine_error(err: BindingError) -> Box<dyn std::error::Error> {
    map_run_code(err.code(), err.to_string())
}

/// `--label k=v` values.
fn parse_label(flag: &str, raw: &str) -> Result<(String, String), Box<dyn std::error::Error>> {
    let (key, value) = raw
        .split_once('=')
        .ok_or_else(|| invalid(format!("--{flag}: `{raw}` is not key=value")))?;
    if key.is_empty() || value.is_empty() {
        return Err(invalid(format!("--{flag}: `{raw}` is not key=value")));
    }
    Ok((key.to_string(), value.to_string()))
}

/// `hekma binding create <name> --prefix <p> --upstream <url> [--label k=v]...
/// [--custodied-key secret:NAME]`.
pub struct CreateArgs {
    pub name: String,
    pub prefix: String,
    pub upstream: String,
    pub labels: Vec<String>,
    pub custodied_key: Option<String>,
    pub json: bool,
}

/// `hekma binding set <name> [--prefix] [--upstream] [--label]...
/// [--clear-labels] [--custodied-key|--clear-custodied-key]`.
pub struct SetArgs {
    pub name: String,
    pub prefix: Option<String>,
    pub upstream: Option<String>,
    pub labels: Vec<String>,
    pub clear_labels: bool,
    pub custodied_key: Option<String>,
    pub clear_custodied_key: bool,
    /// `--identity-headers on|off|inherit` (story 21-8).
    pub identity_headers: Option<String>,
    pub json: bool,
}

/// `hekma binding route add <name> <route> --upstream <url>`.
pub struct RouteArgs {
    pub name: String,
    pub route: String,
    pub upstream: String,
    pub custodied_key: Option<String>,
    pub json: bool,
}

pub fn create(args: CreateArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mut labels = Vec::new();
    for raw in &args.labels {
        labels.push(parse_label("label", raw)?);
    }
    let body = json!({
        "name": args.name,
        "prefix": args.prefix,
        "upstream": args.upstream,
        "labels": labels,
        "custodied_key": args.custodied_key,
    });
    let routed = route("POST", "/v0/bindings", Some(body)).map_err(routed_error)?;
    let binding = routed.value.unwrap_or(Value::Null)["binding"].clone();
    if args.json {
        print_document("binding", &binding);
    } else {
        // A write that happened leads with the `✓` (plan PR 2.5b).
        println!(
            "{}",
            ui::success_text(format!(
                "created binding `{}`",
                binding["name"].as_str().unwrap_or_default()
            ))
        );
        print_summary(&binding, None);
    }
    Ok(())
}

pub fn list(
    after: Option<String>,
    limit: usize,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let bindings = engine
        .blocking()
        .bindings(after.as_deref(), limit)
        .map_err(engine_error)?;
    if json {
        let document = json!({
            "schema_version": BINDING_DOCUMENT_SCHEMA_VERSION,
            "bindings": bindings,
        });
        println!("{}", serde_json::to_string_pretty(&document).unwrap());
        return Ok(());
    }
    if bindings.is_empty() {
        println!("no bindings");
        return Ok(());
    }
    for binding in &bindings {
        print_summary(&serde_json::to_value(binding).unwrap(), None);
    }
    Ok(())
}

pub fn show(name: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let binding = engine
        .blocking()
        .binding(name)
        .map_err(engine_error)?
        .ok_or_else(|| crate::error::RunNotFound {
            message: format!("no binding is named `{name}`"),
            ..Default::default()
        })?;
    // The client base URL: the recorded proxy address + the prefix. Without
    // a recorded port (no host ever served this directory) the honest line
    // names the remediation instead of guessing.
    let port = engine.recorded_metering_port();
    let discovery = super::agent::state_root()
        .ok()
        .and_then(|root| hekma_host::read_discovery(&root).ok());
    // A running host records the address it is bound to (`http://[::1]:4693`
    // for an IPv6 loopback bind); without one, the recorded port on 127.0.0.1.
    let base = super::proxy::local_url(
        port,
        discovery
            .as_ref()
            .and_then(|discovery| discovery.metering_proxy_url.as_deref()),
    )
    .map(|url| format!("{url}{}", binding.prefix));
    // Story 22-5: a running host bound beyond loopback records the address
    // clients on other machines use (`https://`, its public host).
    let remote = discovery
        .and_then(|discovery| discovery.metering_proxy_public_url)
        .map(|url| format!("{url}{}", binding.prefix));
    let value = serde_json::to_value(&binding).unwrap();
    if json {
        let mut document = json!({
            "schema_version": BINDING_DOCUMENT_SCHEMA_VERSION,
            "binding": value,
            "client_base_url": base,
        });
        if let Some(remote) = &remote {
            document["remote_base_url"] = json!(remote);
        }
        println!("{}", serde_json::to_string_pretty(&document).unwrap());
        return Ok(());
    }
    let routes: Vec<(String, String)> = binding
        .routes
        .iter()
        .map(|route| {
            (
                route.name.clone(),
                format!(
                    "{}{}",
                    route.upstream,
                    route
                        .custodied_key
                        .as_ref()
                        .map(|key| format!(" (custodied key {key})"))
                        .unwrap_or_default()
                ),
            )
        })
        .collect();
    binding_card(
        ui::Look::stdout(),
        &value,
        base.as_deref(),
        remote.as_deref(),
        &routes,
    )
    .print();
    Ok(())
}

/// `hekma binding show` (plan PR 2.5b): one card — where the binding
/// forwards, its labels, the client base URL (or how to get one), the
/// address for other machines and each named route.
fn binding_card(
    look: ui::Look,
    binding: &Value,
    base_url: Option<&str>,
    remote: Option<&str>,
    routes: &[(String, String)],
) -> ui::card::Card {
    let text = |key: &str| binding[key].as_str().unwrap_or_default().to_string();
    let labels = labels_text(binding);
    let mut fields = vec![
        ("PREFIX".to_string(), text("prefix")),
        ("UPSTREAM".to_string(), text("upstream")),
        (
            "LABELS".to_string(),
            if labels.is_empty() {
                look.paint(ui::palette::Role::Quiet, look.glyphs.dash())
            } else {
                labels.join(", ")
            },
        ),
    ];
    // Story 21-8: a binding's own identity-header override, when it has one.
    if let Some(on) = binding["identity_headers"].as_bool() {
        fields.push((
            "IDENTITY HEADERS".to_string(),
            if on { "on" } else { "off" }.to_string(),
        ));
    }
    fields.push((
        "CLIENT BASE URL".to_string(),
        match base_url {
            Some(url) => url.to_string(),
            None => "no metering proxy port is recorded for this state directory yet — start \
                     the Service Host (`hekma serve`) and the client base URL appears here"
                .to_string(),
        },
    ));
    if let Some(remote) = remote {
        fields.push((
            "FROM OTHER MACHINES".to_string(),
            format!("{remote} (with its proxy-access credential)"),
        ));
    }
    for (name, target) in routes {
        fields.push((format!("ROUTE {name}"), target.clone()));
    }
    ui::card::Card::new(ui::card::heading(
        look,
        &format!("Binding {}", text("name")),
        None,
    ))
    .fields(fields)
}

/// A binding's labels as `key=value` pairs.
fn labels_text(binding: &Value) -> Vec<String> {
    binding["labels"]
        .as_array()
        .map(|labels| {
            labels
                .iter()
                .map(|pair| {
                    let key = pair[0].as_str().unwrap_or_default();
                    let value = pair[1].as_str().unwrap_or_default();
                    format!("{key}={value}")
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

pub fn set(args: SetArgs) -> Result<(), Box<dyn std::error::Error>> {
    if !args.clear_labels
        && args.prefix.is_none()
        && args.upstream.is_none()
        && args.labels.is_empty()
        && args.custodied_key.is_none()
        && !args.clear_custodied_key
        && args.identity_headers.is_none()
    {
        return Err(invalid(
            "nothing to set: pass --prefix, --upstream, --label, --clear-labels, \
             --custodied-key or --identity-headers",
        ));
    }
    let mut patch = json!({});
    if let Some(prefix) = args.prefix {
        patch["prefix"] = json!(prefix);
    }
    if let Some(upstream) = args.upstream {
        patch["upstream"] = json!(upstream);
    }
    if !args.labels.is_empty() {
        let mut labels = Vec::new();
        for raw in &args.labels {
            labels.push(parse_label("label", raw)?);
        }
        patch["labels"] = json!(labels);
    }
    if args.clear_labels {
        patch["labels"] = json!([]);
    }
    if let Some(key) = args.custodied_key {
        patch["custodied_key"] = json!(key);
    }
    if args.clear_custodied_key {
        patch["custodied_key"] = Value::Null;
    }
    // Story 21-8: `inherit` (null) returns the binding to the proxy setting.
    match args.identity_headers.as_deref() {
        Some("on") => patch["identity_headers"] = json!(true),
        Some("off") => patch["identity_headers"] = json!(false),
        Some(_) => patch["identity_headers"] = Value::Null,
        None => {}
    }
    let path = format!("/v0/bindings/{}", args.name);
    let routed = route("PATCH", &path, Some(patch)).map_err(routed_error)?;
    let binding = routed.value.unwrap_or(Value::Null)["binding"].clone();
    if args.json {
        print_document("binding", &binding);
    } else {
        print_summary(&binding, None);
        println!("updated");
    }
    Ok(())
}

pub fn delete(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/v0/bindings/{name}");
    route("DELETE", &path, None).map_err(routed_error)?;
    println!(
        "{name} deleted (its own, split and announced Runs ended with cause binding-removed, \
         and every Run beneath them ended too)"
    );
    Ok(())
}

pub fn route_add(args: RouteArgs) -> Result<(), Box<dyn std::error::Error>> {
    let body = json!({
        "name": args.route,
        "upstream": args.upstream,
        "custodied_key": args.custodied_key,
    });
    let path = format!("/v0/bindings/{}/routes/{}", args.name, args.route);
    let routed = route("PUT", &path, Some(body)).map_err(routed_error)?;
    let binding = routed.value.unwrap_or(Value::Null)["binding"].clone();
    if args.json {
        print_document("binding", &binding);
    } else {
        print_summary(&binding, None);
        println!(
            "route {route} set (send a Run's calls to it with `hekma reroute RUN_ID --via {name}/{route}`)",
            route = args.route,
            name = args.name
        );
    }
    Ok(())
}

pub fn route_remove(
    name: &str,
    route_name: &str,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/v0/bindings/{name}/routes/{route_name}");
    let routed = route("DELETE", &path, None).map_err(routed_error)?;
    let binding = routed.value.unwrap_or(Value::Null)["binding"].clone();
    if json {
        print_document("binding", &binding);
    } else {
        print_summary(&binding, None);
        println!("route {route_name} removed");
    }
    Ok(())
}

pub fn credential_issue(
    name: &str,
    class: &str,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let parsed = BindingCredentialClass::from_wire(class).ok_or_else(|| {
        invalid(format!(
            "`{class}` is not a credential class (announce, proxy-access)"
        ))
    })?;
    let wire = parsed.as_str();
    let path = format!("/v0/bindings/{name}/credentials");
    let routed = route("POST", &path, Some(json!({ "class": wire }))).map_err(routed_error)?;
    let answer = routed.value.unwrap_or(Value::Null);
    if json {
        let mut document = answer.clone();
        document["schema_version"] = json!(BINDING_DOCUMENT_SCHEMA_VERSION);
        println!("{}", serde_json::to_string_pretty(&document).unwrap());
        return Ok(());
    }
    // The token's one delivery: stdout, with the never-again note on stderr.
    println!("{}", answer["token"].as_str().unwrap_or_default());
    match parsed {
        BindingCredentialClass::Announce => eprintln!(
            "This credential is shown once and is not stored. It announces Runs beneath binding \
             `{name}` on POST /v0/runs/announce, heartbeats or closes the Runs it creates, and \
             posts OpenTelemetry metrics for them to POST /v1/metrics."
        ),
        BindingCredentialClass::ProxyAccess => eprintln!(
            "This credential is shown once and is not stored. Clients on other machines send it \
             as their API key to the metering proxy bound beyond loopback (--metering-listen \
             with --proxy-tls-cert and --proxy-tls-key), on binding `{name}`'s prefix only."
        ),
    }
    Ok(())
}

pub fn credential_revoke(name: &str, class: &str) -> Result<(), Box<dyn std::error::Error>> {
    let wire = BindingCredentialClass::from_wire(class)
        .ok_or_else(|| {
            invalid(format!(
                "`{class}` is not a credential class (announce, proxy-access)"
            ))
        })?
        .as_str();
    let path = format!("/v0/bindings/{name}/credentials/revoke");
    route("POST", &path, Some(json!({ "class": wire }))).map_err(routed_error)?;
    println!("{name}: {wire} credential revoked");
    Ok(())
}

pub fn credential_list(name: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let engine = open_read_only_engine()?;
    let credentials = engine
        .blocking()
        .binding_credentials(name)
        .map_err(engine_error)?;
    if json {
        let document = json!({
            "schema_version": BINDING_DOCUMENT_SCHEMA_VERSION,
            "credentials": credentials,
        });
        println!("{}", serde_json::to_string_pretty(&document).unwrap());
        return Ok(());
    }
    if credentials.is_empty() {
        println!("{name}: no credentials issued");
        return Ok(());
    }
    for credential in &credentials {
        println!(
            "{name}: {} {} ({}, issued {}{})",
            credential.token_id,
            credential.class.as_str(),
            credential.state,
            credential.issued_at,
            credential
                .revoked_at
                .as_ref()
                .map(|at| format!(", revoked {at}"))
                .unwrap_or_default(),
        );
    }
    println!("no token is shown again; revoke by class with `credential revoke`");
    Ok(())
}

/// One binding's human line (shared by every subcommand).
fn print_summary(binding: &Value, base_url: Option<&str>) {
    let name = binding["name"].as_str().unwrap_or_default();
    let prefix = binding["prefix"].as_str().unwrap_or_default();
    let upstream = binding["upstream"].as_str().unwrap_or_default();
    let labels = labels_text(binding);
    let labels = if labels.is_empty() {
        String::new()
    } else {
        format!(" [{}]", labels.join(","))
    };
    let base = base_url
        .map(|url| format!("  client base URL {url}"))
        .unwrap_or_default();
    // Story 21-8: a binding's own identity-header override, when it has one.
    let headers = match binding["identity_headers"].as_bool() {
        Some(true) => "  identity headers on",
        Some(false) => "  identity headers off",
        None => "",
    };
    println!("{name}: {prefix} -> {upstream}{labels}{base}{headers}");
}

fn print_document(key: &str, value: &Value) {
    let document = json!({
        "schema_version": BINDING_DOCUMENT_SCHEMA_VERSION,
        key: value,
    });
    println!("{}", serde_json::to_string_pretty(&document).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_binding_card_names_its_url_its_routes_or_how_to_get_a_url() {
        let look = crate::ui::testing::plain();
        let binding = json!({
            "name": "openai",
            "prefix": "/openai",
            "upstream": "https://api.example.com/v1",
            "labels": [["team", "core"]],
            "identity_headers": false,
        });
        let routes = [(
            "backup".to_string(),
            "https://b.example.com (custodied key secret:B)".to_string(),
        )];
        let text = binding_card(
            look,
            &binding,
            Some("http://127.0.0.1:4693/openai"),
            Some("https://proxy.example:8400/openai"),
            &routes,
        )
        .render(look, 132)
        .join("\n");
        assert!(text.starts_with("▸ Binding openai"), "{text}");
        assert!(text.contains("LABELS               team=core"), "{text}");
        assert!(text.contains("IDENTITY HEADERS     off"), "{text}");
        assert!(
            text.contains("CLIENT BASE URL      http://127.0.0.1:4693/openai"),
            "{text}"
        );
        assert!(
            text.contains("FROM OTHER MACHINES  https://proxy.example:8400/openai (with"),
            "{text}"
        );
        assert!(
            text.contains("ROUTE backup         https://b.example.com (custodied key secret:B)"),
            "{text}"
        );
        let bare = json!({"name": "x", "prefix": "/x", "upstream": "https://x"});
        let text = binding_card(look, &bare, None, None, &[])
            .render(look, 132)
            .join("\n");
        assert!(text.contains("LABELS           —"), "{text}");
        assert!(
            text.contains("CLIENT BASE URL  no metering proxy port is recorded"),
            "{text}"
        );
        assert!(!text.contains("IDENTITY HEADERS"), "{text}");
    }
}
