//! `hekma apply -f <hekma.toml> [--dry-run] [--json]` (Phase 4B / PR 4.4).
//!
//! Validates a declarative `hekma.toml` fleet config locally and reconciles it
//! idempotently against the running Service Host (`POST /v0/apply`), keeping
//! AD-20's single-writer discipline intact.

use std::path::PathBuf;

use crate::cli::host_client::{CallError, HostClient};
use crate::error::ServeOptionsInvalid;

pub fn run(
    file: PathBuf,
    dry_run: bool,
    json: bool,
    state_dir: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Validate TOML locally before contacting or auto-starting a host.
    let raw = std::fs::read_to_string(&file).map_err(|err| ServeOptionsInvalid {
        message: format!("could not read {}: {err}", file.display()),
        ..Default::default()
    })?;
    hekma_host::declarative::DeclarativeConfig::parse_toml(&raw).map_err(|message| {
        ServeOptionsInvalid {
            message,
            ..Default::default()
        }
    })?;

    let root = hekma_engine::paths::EnginePaths::new(state_dir.map(PathBuf::from))
        .map_err(|err| ServeOptionsInvalid {
            message: err.to_string(),
            ..Default::default()
        })?
        .state_base()
        .to_path_buf();
    let host = HostClient::connect(&root).map_err(|err| call_err(err))?;
    let body = serde_json::json!({
        "toml": raw,
        "dry_run": dry_run,
    });
    let resp = host
        .call("POST", "/v0/apply", Some(body))
        .map_err(|err| call_err(err))?
        .unwrap_or_else(|| serde_json::json!({ "dry_run": dry_run, "actions": [] }));

    if json {
        println!("{}", serde_json::to_string_pretty(&resp)?);
        return Ok(());
    }

    let actions = resp["actions"].as_array().cloned().unwrap_or_default();
    if actions.is_empty() {
        println!(
            "{}",
            if dry_run {
                "no declarative changes planned"
            } else {
                "no declarative resources to apply"
            }
        );
        return Ok(());
    }
    let verb = if dry_run { "plan" } else { "apply" };
    for action in &actions {
        let res = action["resource"].as_str().unwrap_or("?");
        let name = action["name"].as_str().unwrap_or("?");
        let kind = action["action"].as_str().unwrap_or("?");
        if let Some(detail) = action["detail"].as_str() {
            println!("[{verb}] {res} {name}: {kind} ({detail})");
        } else {
            println!("[{verb}] {res} {name}: {kind}");
        }
    }
    Ok(())
}

fn call_err(err: CallError) -> Box<dyn std::error::Error> {
    match err {
        CallError::Coded { message, .. }
        | CallError::Refused(message)
        | CallError::Unavailable(message)
        | CallError::NotSent(message) => Box::new(ServeOptionsInvalid {
            message,
            ..Default::default()
        }),
        CallError::Engine(e) => Box::new(e),
        CallError::EngineParked(p) => Box::new(p.0),
        CallError::Registry(e) => Box::new(e),
        CallError::Config(e) => Box::new(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_rejects_missing_or_invalid_toml_before_touching_host() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.toml");
        assert!(run(missing, true, false, Some(dir.path().display().to_string())).is_err());

        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "unknown_section = true\n").unwrap();
        assert!(run(bad, true, false, Some(dir.path().display().to_string())).is_err());
    }
}
