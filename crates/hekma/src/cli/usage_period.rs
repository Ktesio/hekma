//! `hekma agent usage <name> --since <period> [--json]` (plan 7.2): one
//! agent's usage over a period, summed by the engine from the Usage
//! Ledger's per-update rows ([`hekma_engine::Engine::usage_for_period`]).
//! The Fleet view is cumulative and per Run only; this is what a
//! self-reported agent spent since a time. The CLI parses the period and
//! prints; the sums and the estimated cost are the engine's.
//!
//! A period is a duration back from now (`30m`, `24h`, `7d`, `2w`) or an
//! RFC 3339 time (`2026-12-12T09:00:00Z`). A read-only read: no host is
//! started (bar the older-schema case every read shares).

use serde::Serialize;

use hekma_engine::UsagePeriod;

use super::agent::open_read_only_engine;
use crate::cli::run::run_error_class;
use crate::error::RunInvalid;
use crate::ui::palette::Role;
use crate::ui::Look;

/// The `--json` document's schema version (its own family: the Fleet usage
/// documents are version 2).
pub(crate) const USAGE_PERIOD_SCHEMA_VERSION: u32 = 1;

/// The `--json` document.
#[derive(Serialize)]
struct UsagePeriodDocument<'a> {
    schema_version: u32,
    #[serde(flatten)]
    period: &'a UsagePeriod,
}

/// The width of the row labels.
const LABEL_WIDTH: usize = 8;

/// `hekma agent usage <name> --since <period> [--json]`.
pub fn run(name: Option<&str>, since: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let Some(name) = name else {
        return Err(invalid(
            "--since needs an agent name: the period read is per agent (hekma agent usage \
             <name> --since 24h)"
                .to_string(),
        ));
    };
    let from = period_start(since, hekma_engine::now_unix_secs())?;
    let engine = open_read_only_engine()?;
    let period = engine
        .blocking()
        .usage_for_period(name, &from, None)
        .map_err(|err| run_error_class(&err, err.to_string()))?;
    if json {
        let document = UsagePeriodDocument {
            schema_version: USAGE_PERIOD_SCHEMA_VERSION,
            period: &period,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    for line in render(&period, since) {
        println!("{line}");
    }
    Ok(())
}

/// The RFC 3339 start of `raw`: a time as given, or `now` minus a duration
/// (`<N>m`, `<N>h`, `<N>d`, `<N>w`).
fn period_start(raw: &str, now: u64) -> Result<String, Box<dyn std::error::Error>> {
    let raw = raw.trim();
    if hekma_engine::parse_rfc3339(raw).is_some() {
        return Ok(raw.to_string());
    }
    let unit_secs = match raw.chars().last() {
        Some('m') => 60,
        Some('h') => 3_600,
        Some('d') => 86_400,
        Some('w') => 604_800,
        _ => return Err(bad_period(raw)),
    };
    let count: u64 = raw[..raw.len() - 1]
        .parse()
        .ok()
        .filter(|count| *count > 0)
        .ok_or_else(|| bad_period(raw))?;
    let back = count
        .checked_mul(unit_secs)
        .filter(|back| *back <= now)
        .ok_or_else(|| bad_period(raw))?;
    Ok(hekma_engine::format_rfc3339(now - back))
}

fn bad_period(raw: &str) -> Box<dyn std::error::Error> {
    invalid(format!(
        "--since `{raw}` is not a period: give a duration back from now (30m, 24h, 7d, 2w) or \
         an RFC 3339 time (2026-12-12T09:00:00Z)"
    ))
}

fn invalid(message: String) -> Box<dyn std::error::Error> {
    RunInvalid {
        message,
        ..Default::default()
    }
    .into()
}

fn row(label: &str, text: impl std::fmt::Display) -> String {
    format!(
        "{}{text}",
        paint(Role::Quiet, format!("{label:<LABEL_WIDTH$}"))
    )
}

/// The human card.
fn render(period: &UsagePeriod, since: &str) -> Vec<String> {
    let mut lines = vec![format!(
        "Usage for {} since {}",
        crate::ui::skill_name(&period.instance),
        period.from
    )];
    if since.trim() != period.from {
        lines[0].push_str(&paint(Role::Quiet, format!(" ({since})")));
    }
    lines.push(String::new());
    lines.push(row(
        "RECORDS",
        format!(
            "{} usage record{}",
            period.events,
            if period.events == 1 { "" } else { "s" }
        ),
    ));
    let cached = period
        .cached_tokens
        .map_or_else(|| "unknown".to_string(), |cached| cached.to_string());
    lines.push(row(
        "TOKENS",
        format!(
            "in {} / out {} · cached {cached}",
            period.input_tokens, period.output_tokens
        ),
    ));
    let mut cost = match (period.cost_micros, period.estimate_label) {
        (Some(micros), Some(label)) => hekma_engine::render_dollars(micros, label),
        _ => "— (no Rate priced these records)".to_string(),
    };
    if period.unpriced_events > 0 && period.cost_micros.is_some() {
        cost.push_str(&format!(
            " · {} record{} unpriced",
            period.unpriced_events,
            if period.unpriced_events == 1 { "" } else { "s" }
        ));
    }
    lines.push(row("COST", cost));
    lines
}

/// `text` in `role`'s colour on stdout (plain with colour off).
fn paint(role: Role, text: impl std::fmt::Display) -> String {
    Look::stdout().paint(role, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_765_533_600; // 2025-12-12T10:00:00Z

    fn plain(lines: Vec<String>) -> String {
        lines
            .iter()
            .map(|line| console::strip_ansi_codes(line).into_owned())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_period_is_a_duration_back_from_now_or_a_time() {
        assert_eq!(period_start("30m", NOW).unwrap(), "2025-12-12T09:30:00Z");
        assert_eq!(period_start("24h", NOW).unwrap(), "2025-12-11T10:00:00Z");
        assert_eq!(period_start("7d", NOW).unwrap(), "2025-12-05T10:00:00Z");
        assert_eq!(period_start("2w", NOW).unwrap(), "2025-11-28T10:00:00Z");
        assert_eq!(
            period_start(" 2026-12-12T09:00:00Z ", NOW).unwrap(),
            "2026-12-12T09:00:00Z"
        );
        for bad in [
            "",
            "h",
            "0h",
            "-1h",
            "1y",
            "1.5h",
            "99999999999999999w",
            "yesterday",
        ] {
            let err = period_start(bad, NOW).unwrap_err();
            assert_eq!(
                crate::exit_code::classify(err.as_ref()),
                crate::exit_code::ExitCode::Usage,
                "{bad}"
            );
            assert!(err.to_string().contains("is not a period"), "{err}");
        }
    }

    #[test]
    fn the_card_names_the_period_tokens_and_the_estimated_cost() {
        let priced: UsagePeriod = serde_json::from_value(serde_json::json!({
            "instance": "pay-triage", "from": "2026-12-12T09:00:00Z", "events": 3,
            "input_tokens": 1000, "output_tokens": 500, "cached_tokens": 0,
            "cost_micros": 6000, "estimate_label": "estimated", "unpriced_events": 1
        }))
        .unwrap();
        assert_eq!(
            plain(render(&priced, "24h")),
            "Usage for pay-triage since 2026-12-12T09:00:00Z (24h)\n\
             \n\
             RECORDS 3 usage records\n\
             TOKENS  in 1000 / out 500 · cached 0\n\
             COST    $0.01 (estimated) · 1 record unpriced"
        );
        let unpriced: UsagePeriod = serde_json::from_value(serde_json::json!({
            "instance": "echo1", "from": "2026-12-12T09:00:00Z", "events": 1,
            "input_tokens": 1, "output_tokens": 2, "cached_tokens": null,
            "cost_micros": null, "unpriced_events": 1
        }))
        .unwrap();
        let text = plain(render(&unpriced, "2026-12-12T09:00:00Z"));
        assert!(
            text.starts_with("Usage for echo1 since 2026-12-12T09:00:00Z\n"),
            "{text}"
        );
        assert!(text.contains("RECORDS 1 usage record\n"), "{text}");
        assert!(text.contains("cached unknown"), "{text}");
        assert!(
            text.ends_with("COST    — (no Rate priced these records)"),
            "{text}"
        );
    }

    #[test]
    fn since_without_a_name_is_a_usage_error() {
        let err = run(None, "24h", false).unwrap_err();
        assert_eq!(
            crate::exit_code::classify(err.as_ref()),
            crate::exit_code::ExitCode::Usage
        );
    }
}
