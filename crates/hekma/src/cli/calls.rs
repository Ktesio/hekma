//! `hekma calls` — the metering proxy's per-call records: `list` pages
//! them newest first with filters, `show` prints one by its id.
//!
//! A read-only open, like `hekma ps`: no host is started, nothing is
//! created, nothing is written. Results go to stdout (a table, or the
//! `--json` document, byte-shape-equal to `GET /v0/calls`), the next-page
//! command and the scan-limited note to stderr.
//!
//! Exit classes: `2` an invalid flag, cursor, call id or time; `1` a store
//! failure or an unknown call id; `0` otherwise, an empty result included
//! (a note, not an error).

use hekma_engine::{
    CallError, CallListing, CallRecord, CallView, CallsQuery, CALLS_DEFAULT_LIMIT, CALLS_MAX_LIMIT,
};

use super::agent::open_read_only_engine;
use crate::error::RunInvalid;
use crate::ui;

/// The flags of `hekma calls list`.
#[derive(Clone, Debug, Default)]
pub struct ListArgs {
    pub run: Option<String>,
    pub token_id: Option<String>,
    pub outcome: Option<String>,
    pub disposition: Option<String>,
    pub status_class: Option<String>,
    pub model: Option<String>,
    pub depth: Option<String>,
    pub binding: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    /// Only the calls that did not complete cleanly.
    pub problems: bool,
    /// The page size (`0` = the maximum; above it clamps, with a note).
    pub limit: Option<u64>,
    pub cursor: Option<String>,
    pub json: bool,
}

/// `hekma calls list [filters] [--problems] [--limit N] [--cursor C] [--json]`.
pub fn list(args: ListArgs) -> Result<(), Box<dyn std::error::Error>> {
    let limit = args.limit.unwrap_or(CALLS_DEFAULT_LIMIT as u64);
    if limit > CALLS_MAX_LIMIT as u64 {
        ui::note(format!(
            "--limit {limit} is above the page cap of {CALLS_MAX_LIMIT} — serving \
             {CALLS_MAX_LIMIT}"
        ));
    }
    let query = CallsQuery {
        run: args.run.clone(),
        token_id: args.token_id.clone(),
        outcome: args.outcome.clone(),
        disposition: args.disposition.clone(),
        status_class: args.status_class.clone(),
        model: args.model.clone(),
        depth: args.depth.clone(),
        binding: args.binding.clone(),
        from: args.from.clone(),
        to: args.to.clone(),
        view: if args.problems {
            CallView::Problems
        } else {
            CallView::All
        },
        after: args.cursor.clone(),
        limit: limit.min(CALLS_MAX_LIMIT as u64) as usize,
    };
    let filters = query.echoed_filters();
    let engine = open_read_only_engine()?;
    let listing = engine
        .blocking()
        .list_calls(query)
        .map_err(|err| call_error_class(&err))?;
    if args.json {
        let document = listing.clone().into_document(filters);
        println!("{}", serde_json::to_string_pretty(&document)?);
    } else if listing.items.is_empty() {
        ui::note(empty_note(&listing, args.cursor.is_some()));
    } else {
        print_table(&listing);
    }
    footer(&listing, &args);
    Ok(())
}

/// The note an empty page prints. A page the scan budget stopped found
/// nothing in the part it searched, not in the whole history, so it must not
/// say that no calls match; the footer names how far back it looked and the
/// command that continues.
fn empty_note(listing: &CallListing, after_cursor: bool) -> &'static str {
    if listing.scan_limited {
        "no matching calls in the part of the history searched so far"
    } else if after_cursor {
        "no more calls after this cursor"
    } else {
        "no calls match"
    }
}

/// `hekma calls show <CALL_ID> [--json]`.
pub fn show(call_id: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    if !hekma_engine::is_call_id(call_id) {
        return Err(RunInvalid {
            message: format!(
                "{call_id} is not a call id this engine records (call_ plus 26 characters)"
            ),
            ..Default::default()
        }
        .into());
    }
    let engine = open_read_only_engine()?;
    let record = engine
        .blocking()
        .call(call_id)
        .map_err(|err| call_error_class(&err))?;
    if json {
        println!("{}", serde_json::to_string_pretty(&record)?);
        return Ok(());
    }
    for (field, value) in show_lines(&record) {
        println!("{field:<14} {value}");
    }
    Ok(())
}

/// A calls refusal's exit class: a request the Operator fixes on the
/// command line is `2`; an unknown id or an unreadable store is `1`.
fn call_error_class(err: &CallError) -> Box<dyn std::error::Error> {
    match err {
        CallError::InvalidCursor { .. }
        | CallError::InvalidCallId { .. }
        | CallError::InvalidRun { .. }
        | CallError::InvalidTime { .. }
        | CallError::InvalidFilter { .. } => RunInvalid {
            message: err.to_string(),
            ..Default::default()
        }
        .into(),
        CallError::NotFound { .. } => {
            format!("{err}. List the recorded calls with `hekma calls list`.").into()
        }
        CallError::Unavailable { .. } => err.to_string().into(),
    }
}

/// The widest the calls table grows on a wide terminal: its two ids and a
/// model name are long by nature.
const TABLE_MAX_WIDTH: usize = 160;

/// The calls table. The CALL and RUN ids and the STARTED time are never cut
/// (an id is copied into `--run` and `calls show`, a time into `--from`); a
/// narrow terminal takes the width from OUTCOME, MODEL and TOKENS first, and
/// a table too wide for it wraps instead of clipping an id.
fn print_table(listing: &CallListing) {
    ui::print_table_up_to(
        "Calls",
        &table_columns(),
        &table_rows(listing),
        TABLE_MAX_WIDTH,
    );
}

fn table_columns() -> [ui::TableColumn; 7] {
    [
        ui::TableColumn::new("CALL", 10, 31).keep_whole(),
        ui::TableColumn::new("RUN", 10, 30).keep_whole(),
        // 15: `refused (block)` renders whole.
        ui::TableColumn::new("OUTCOME", 15, 17),
        ui::TableColumn::new("STATUS", 6, 6),
        ui::TableColumn::new("MODEL", 5, 28),
        ui::TableColumn::new("TOKENS in/out", 6, 20),
        // `2026-11-30T09:00:00Z`: whole seconds, valid as `--from`.
        ui::TableColumn::new("STARTED", 20, 20).keep_whole(),
    ]
}

fn table_rows(listing: &CallListing) -> Vec<Vec<ui::TableCell>> {
    listing
        .items
        .iter()
        .map(|call| {
            vec![
                ui::TableCell::plain(call.call_id.clone()),
                ui::TableCell::plain(call.run_id.as_str().to_string()),
                ui::TableCell::plain(outcome_cell(call)),
                ui::TableCell::plain(
                    call.status
                        .map_or_else(|| "-".to_string(), |status| status.to_string()),
                ),
                ui::TableCell::plain(call.model.clone().unwrap_or_else(|| "-".to_string())),
                ui::TableCell::plain(tokens_cell(call)),
                ui::TableCell::plain(started_cell(&call.started_at)),
            ]
        })
        .collect()
}

/// The start time to the whole second (`2026-11-30T09:00:00Z`); `show` and
/// `--json` carry the stored microseconds.
fn started_cell(started_at: &str) -> String {
    match started_at.split_once('.') {
        Some((whole, _)) => format!("{whole}Z"),
        None => started_at.to_string(),
    }
}

/// The outcome, with the disposition when the proxy did not pass the call.
fn outcome_cell(call: &CallRecord) -> String {
    let disposition = call.disposition.as_str();
    if disposition == "pass" {
        call.outcome.as_str().to_string()
    } else {
        format!("{} ({disposition})", call.outcome.as_str())
    }
}

/// `in/out`, with `?` for an unknown count (never a made-up zero).
fn tokens_cell(call: &CallRecord) -> String {
    let count = |n: Option<u64>| n.map_or_else(|| "?".to_string(), |n| n.to_string());
    format!("{}/{}", count(call.input_tokens), count(call.output_tokens))
}

/// The footer on stderr: the scan-limited note, the skipped segments, and
/// the exact command for the next page.
fn footer(listing: &CallListing, args: &ListArgs) {
    if listing.skipped_segments > 0 {
        ui::note(format!(
            "{} calls segment{} could not be read and {} skipped: {}",
            listing.skipped_segments,
            if listing.skipped_segments == 1 {
                ""
            } else {
                "s"
            },
            if listing.skipped_segments == 1 {
                "was"
            } else {
                "were"
            },
            listing.skipped_files.join(", ")
        ));
    }
    if listing.scan_limited {
        ui::note(format!(
            "this page stopped at the scan budget before it filled{}; the next page \
             continues the search",
            listing
                .searched_back_to
                .as_deref()
                .map(|at| format!(" (searched back to {at})"))
                .unwrap_or_default()
        ));
    }
    if let Some(cursor) = &listing.next_cursor {
        ui::note(format!("next page: {}", next_command(args, cursor)));
    }
}

/// The exact command that continues after `cursor`: every filter and the
/// page size repeat, so the next page is the SAME listing.
fn next_command(args: &ListArgs, cursor: &str) -> String {
    let mut command = "hekma calls list".to_string();
    let flags = [
        ("--run", &args.run),
        ("--token-id", &args.token_id),
        ("--outcome", &args.outcome),
        ("--disposition", &args.disposition),
        ("--status-class", &args.status_class),
        ("--model", &args.model),
        ("--depth", &args.depth),
        ("--binding", &args.binding),
        ("--from", &args.from),
        ("--to", &args.to),
    ];
    for (flag, value) in flags {
        if let Some(value) = value {
            command.push_str(&format!(" {flag} {}", shell_word(value)));
        }
    }
    if args.problems {
        command.push_str(" --problems");
    }
    if let Some(limit) = args.limit {
        command.push_str(&format!(" --limit {}", limit.min(CALLS_MAX_LIMIT as u64)));
    }
    command.push_str(&format!(" --cursor {cursor}"));
    command
}

/// A flag value quoted when the shell would split or expand it.
fn shell_word(value: &str) -> String {
    if !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:+/=@".contains(&b))
    {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}

/// One record as `field value` lines (`hekma calls show`).
fn show_lines(call: &CallRecord) -> Vec<(&'static str, String)> {
    let opt = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".to_string());
    let count = |n: Option<u64>| n.map_or_else(|| "unknown".to_string(), |n| n.to_string());
    vec![
        ("call", call.call_id.clone()),
        ("run", call.run_id.as_str().to_string()),
        ("token id", opt(&call.token_id)),
        ("control", call.control_depth.clone()),
        ("binding", opt(&call.binding)),
        ("disposition", call.disposition.as_str().to_string()),
        ("outcome", call.outcome.as_str().to_string()),
        (
            "status",
            call.status
                .map_or_else(|| "-".to_string(), |status| status.to_string()),
        ),
        ("status class", call.status_class.as_str().to_string()),
        ("model", opt(&call.model)),
        ("input tokens", count(call.input_tokens)),
        ("output tokens", count(call.output_tokens)),
        ("cached tokens", count(call.cached_tokens)),
        ("started", call.started_at.clone()),
        ("ended", call.ended_at.clone()),
        ("latency", format!("{} µs", call.latency_us)),
        (
            "upstream",
            call.upstream_us
                .map_or_else(|| "-".to_string(), |us| format!("{us} µs")),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T";
    const CALL: &str = "call_01JZ6Q9G3S8V2X7K4M1N5P0R2V";

    fn record(model: Option<&str>, started_at: &str) -> CallRecord {
        serde_json::from_value(serde_json::json!({
            "call_id": CALL,
            "run_id": RUN,
            "token_id": null,
            "control_depth": "wire",
            "binding": null,
            "disposition": "block",
            "hold_end": null,
            "outcome": "refused",
            "status": 429,
            "status_class": "refused",
            "model": model,
            "input_tokens": 1200,
            "output_tokens": null,
            "cached_tokens": null,
            "started_at": started_at,
            "ended_at": started_at,
            "latency_us": 1500,
            "upstream_us": null,
        }))
        .unwrap()
    }

    fn page(items: Vec<CallRecord>) -> CallListing {
        CallListing {
            items,
            next_cursor: None,
            scan_limited: false,
            searched_back_to: None,
            skipped_segments: 0,
            skipped_files: Vec::new(),
        }
    }

    fn render(listing: &CallListing, width: usize) -> Vec<String> {
        ui::render_table("Calls", &table_columns(), &table_rows(listing), width)
    }

    #[test]
    fn the_table_never_cuts_a_call_id_a_run_id_or_a_start_time() {
        let listing = page(vec![record(
            Some("claude-sonnet-4-5-20250929"),
            "2026-11-30T09:00:00.123456Z",
        )]);
        // At every width the ids and the time print whole: the table gives
        // OUTCOME, MODEL and TOKENS the squeeze (and wraps below ~100
        // columns rather than clip an id).
        for width in [60, 80, 100, 120, 132, 160] {
            let lines = render(&listing, width);
            let row = &lines[3];
            assert!(row.contains(CALL), "{width}: {row}");
            assert!(row.contains(RUN), "{width}: {row}");
            assert!(row.contains("2026-11-30T09:00:00Z"), "{width}: {row}");
            assert!(!row.contains("2026-11-30T09:00:00.1"), "{width}: {row}");
        }
        // Wide enough, the model is whole too and nothing is clipped.
        let wide = render(&listing, TABLE_MAX_WIDTH);
        assert!(
            wide[3].contains("claude-sonnet-4-5-20250929") && !wide[3].contains('…'),
            "{}",
            wide[3]
        );
        // A model name past the column's 28 characters is cut with `…`; the
        // ids and the time still print whole.
        let long = page(vec![record(
            Some("claude-sonnet-4-5-20250929-with-a-long-suffix"),
            "2026-11-30T09:00:00.123456Z",
        )]);
        let lines = render(&long, TABLE_MAX_WIDTH);
        assert!(
            lines[3].contains("claude-sonnet-4-5-20250929-…"),
            "{}",
            lines[3]
        );
        assert!(
            lines[3].contains(CALL) && lines[3].contains(RUN),
            "{}",
            lines[3]
        );
        // At the common 132 columns the row fits without wrapping.
        let standard = render(&listing, 132);
        assert!(
            console::measure_text_width(&standard[3]) <= 132,
            "{}",
            standard[3]
        );
        // The header names the columns; the count line counts the rows.
        assert!(standard[0].contains("1 row"));
        assert!(standard[1].contains("TOKENS in/out"), "{}", standard[1]);
    }

    #[test]
    fn the_started_cell_is_the_whole_second_and_a_valid_from() {
        assert_eq!(
            started_cell("2026-11-30T09:00:00.123456Z"),
            "2026-11-30T09:00:00Z"
        );
        assert_eq!(started_cell("2026-11-30T09:00:00Z"), "2026-11-30T09:00:00Z");
        assert!(hekma_engine::parse_rfc3339(&started_cell("2026-11-30T09:00:00.5Z")).is_some());
    }

    #[test]
    fn an_empty_page_the_scan_budget_stopped_does_not_say_no_call_matches() {
        let mut listing = page(Vec::new());
        assert_eq!(empty_note(&listing, false), "no calls match");
        assert_eq!(
            empty_note(&listing, true),
            "no more calls after this cursor"
        );
        listing.scan_limited = true;
        listing.searched_back_to = Some("2026-11-01T00:00:00Z".to_string());
        for after_cursor in [false, true] {
            let note = empty_note(&listing, after_cursor);
            assert!(!note.contains("no calls match"), "{note}");
            assert!(note.contains("searched so far"), "{note}");
        }
    }

    #[test]
    fn the_next_page_command_repeats_every_filter_and_quotes_what_the_shell_would_split() {
        let args = ListArgs {
            run: Some("run_01ARZ3NDEKTSV4RRFFQ69G5FAV".to_string()),
            model: Some("gpt 4o's".to_string()),
            from: Some("2026-11-13T00:00:00Z".to_string()),
            problems: true,
            limit: Some(5_000),
            ..ListArgs::default()
        };
        assert_eq!(
            next_command(&args, "v1:abc"),
            "hekma calls list --run run_01ARZ3NDEKTSV4RRFFQ69G5FAV --model 'gpt 4o'\\''s' \
             --from 2026-11-13T00:00:00Z --problems --limit 1000 --cursor v1:abc"
        );
    }

    #[test]
    fn refusals_map_to_their_exit_classes() {
        let invalid = call_error_class(&CallError::InvalidTime {
            detail: "bad".to_string(),
        });
        assert!(invalid.is::<RunInvalid>());
        let missing = call_error_class(&CallError::NotFound {
            call_id: "call_x".to_string(),
        });
        assert!(!missing.is::<RunInvalid>());
        assert!(missing.to_string().contains("hekma calls list"));
        let down = call_error_class(&CallError::Unavailable {
            detail: "disk".to_string(),
        });
        assert!(!down.is::<RunInvalid>());
    }
}
