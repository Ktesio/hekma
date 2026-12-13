//! `hekma ps` — the exception-first Run listing: the Runs that need you,
//! newest first.
//!
//! The default view lists a Run iff it carries an Anomaly (an ended Run
//! only inside the 7-day ended-Run window) or a `held`/`silent`/`stale`
//! status; healthy open Runs are counted, not listed. `--all` lists every
//! Run inside the window. `--selector` filters by label (bound or caller);
//! `--limit` with the printed `--cursor` value pages. Results go to stdout
//! (a table, or the `--json` document), the counts footer and the
//! next-page hint to stderr. A read-only open: no host is started,
//! nothing is created, nothing is written.
//!
//! Exit classes: `2` an invalid Selector/cursor/limit, `1` a store
//! failure, `0` otherwise — an empty result included (a note, not an
//! error).

use hekma_engine::{
    render_dollars_bare, ListRunsQuery, ListingView, Micros, RunListing, LISTING_DEFAULT_LIMIT,
    LISTING_MAX_LIMIT,
};

use super::agent::open_read_only_engine;
use super::run::run_error_class;
use crate::error::RunInvalid;
use crate::ui;

/// The flags of `hekma ps`.
pub struct PsArgs {
    /// Only Runs carrying every `key=value` term (bound or caller).
    pub selector: Option<String>,
    /// List every Run inside the ended-Run window, not just the exceptions.
    pub all: bool,
    /// The page size (`0` = the maximum of 1000; above it clamps, with a
    /// note).
    pub limit: Option<u64>,
    /// Continue after a previous page's cursor.
    pub cursor: Option<String>,
    /// Print the listing as one JSON document.
    pub json: bool,
    /// Show every column, whatever the terminal's width.
    pub wide: bool,
}

/// `hekma ps [--selector SEL] [--all] [--limit N] [--cursor C] [--json]`.
pub fn run(args: PsArgs) -> Result<(), Box<dyn std::error::Error>> {
    // The Selector parses BEFORE the state directory is opened (a bad
    // flag is refused first — the read discipline).
    let selector = args
        .selector
        .as_deref()
        .map(|raw| {
            raw.parse::<hekma_engine::Selector>()
                .map_err(|err| invalid(format!("--selector: {err}")))
        })
        .transpose()?;
    let limit = args.limit.unwrap_or(LISTING_DEFAULT_LIMIT as u64);
    if limit > LISTING_MAX_LIMIT as u64 {
        ui::note(format!(
            "--limit {limit} is above the page cap of {LISTING_MAX_LIMIT} — serving \
             {LISTING_MAX_LIMIT}"
        ));
    }
    let engine = open_read_only_engine()?;
    let view = if args.all {
        ListingView::All
    } else {
        ListingView::Exceptions
    };
    let listing = engine
        .blocking()
        .list_runs(ListRunsQuery {
            view,
            selector: selector.clone(),
            after: args.cursor.clone(),
            limit: limit.min(LISTING_MAX_LIMIT as u64) as usize,
        })
        .map_err(|err| run_error_class(&err, err.to_string()))?;
    let next_page = NextPage {
        all: args.all,
        selector: selector.as_ref().map(ToString::to_string),
        limit: args.limit.map(|limit| limit.min(LISTING_MAX_LIMIT as u64)),
        cursor_given: args.cursor.is_some(),
    };
    render(&listing, args.json, args.wide, view, selector, &next_page)
}

/// What the footer's next-page hint must repeat so the next page is the
/// SAME listing: the view, the Selector and the page size (the cursor
/// encodes only the last run id). `cursor_given` marks a later page (the
/// empty note's wording).
#[derive(Clone)]
struct NextPage {
    all: bool,
    selector: Option<String>,
    limit: Option<u64>,
    cursor_given: bool,
}

impl NextPage {
    /// The exact command that continues after `cursor`.
    fn command(&self, cursor: &str) -> String {
        let mut command = "hekma ps".to_string();
        if self.all {
            command.push_str(" --all");
        }
        if let Some(selector) = &self.selector {
            command.push_str(&format!(" --selector {selector}"));
        }
        if let Some(limit) = self.limit {
            command.push_str(&format!(" --limit {limit}"));
        }
        command.push_str(&format!(" --cursor {cursor}"));
        command
    }
}

/// Render one page: the `--json` document on stdout, or the human table on
/// stdout with the counts footer and next-page hint on stderr.
fn render(
    listing: &RunListing,
    json: bool,
    wide: bool,
    view: ListingView,
    selector: Option<hekma_engine::Selector>,
    next_page: &NextPage,
) -> Result<(), Box<dyn std::error::Error>> {
    let all = view == ListingView::All;
    if json {
        let document = listing.clone().into_document(view, selector);
        println!("{}", serde_json::to_string_pretty(&document)?);
        footer(listing, all, next_page);
        return Ok(());
    }
    if listing.items.is_empty() {
        // The note, then the footer: the counts (the healthy open Runs
        // above all) still show on an empty page.
        ui::note(empty_note(all, next_page));
        footer(listing, all, next_page);
        return Ok(());
    }
    let look = ui::Look::stdout();
    let columns = table_columns();
    let rows = table_rows(look, &listing.items);
    ui::Table {
        title: "Runs",
        counts: title_counts(listing, look.glyphs.dot()),
        columns: &columns,
        rows: &rows,
        wide,
    }
    .print();
    for item in &listing.items {
        for note in bypass_notes(item.record.run_id.as_str(), item.bypass.as_ref()) {
            ui::note(note);
        }
        if let Some(note) = silent_note(item) {
            ui::note(note);
        }
    }
    footer(listing, all, next_page);
    Ok(())
}

/// The `ps` columns, by priority (plan PR 2.4b): RUN and STATUS are
/// essential; ANOMALIES, the BUDGET meter, CONTROL, the HEADROOM amounts,
/// LABELS and USAGE drop in reverse order on a narrow terminal (`--wide`
/// shows them all). Every money header keeps its `est. $` qualifier and a
/// header is never cut, so a dollar figure always sits under its label
/// (AI-45's rule); only LABELS, free text, may be cut with `…`.
fn table_columns() -> [ui::TableColumn; 8] {
    [
        ui::TableColumn::new("RUN", 3, 64).priority(0),
        // `supervised · custody off (no-held-key)` renders whole.
        ui::TableColumn::new("CONTROL", 7, 48).priority(4),
        // `held (3 calls, oldest 12s)` renders whole: the parked count and the
        // oldest wait are the point of the cell.
        ui::TableColumn::new("STATUS", 6, 48).priority(0),
        ui::TableColumn::new("ANOMALIES", 9, 48).priority(2),
        ui::TableColumn::new("BUDGET (tok, est. $)", 17, 48).priority(3),
        ui::TableColumn::new("HEADROOM (tok, est. $)", 12, 64).priority(5),
        ui::TableColumn::new("LABELS", 6, 32).priority(6).clip(),
        ui::TableColumn::new("USAGE (tok, est. $)", 8, 32).priority(7),
    ]
}

fn table_rows(look: ui::Look, items: &[hekma_engine::RunSummary]) -> Vec<Vec<ui::TableCell>> {
    items
        .iter()
        .map(|item| {
            vec![
                ui::TableCell::plain(run_cell(item)),
                ui::TableCell::plain(control_cell(
                    &item
                        .record
                        .control_depth
                        .display_with_wire(item.record.wire_path),
                    item.custody.as_ref(),
                )),
                ui::TableCell::status(status_cell(item)),
                anomalies_table_cell(look, item),
                budget_meter_cell(look, item),
                ui::TableCell::plain(headroom_cell(item)),
                ui::TableCell::plain(labels_cell(item)),
                ui::TableCell::plain(usage_cell(item)),
            ]
        })
        .collect()
}

/// The title's counts (D11: the stderr footer stays as it was, and the
/// title carries the counts too): `2 listed · 2 healthy open Runs`.
fn title_counts(listing: &RunListing, dot: &str) -> String {
    let counts = &listing.counts;
    format!(
        "{} listed {dot} {} healthy open Run{}",
        counts.listed,
        counts.healthy_open,
        if counts.healthy_open == 1 { "" } else { "s" },
    )
}

/// The ANOMALIES cell in the table: the `▴` mark and the Anomalies in the
/// bad colour, or the honest `—`.
fn anomalies_table_cell(look: ui::Look, item: &hekma_engine::RunSummary) -> ui::TableCell {
    let text = anomalies_cell(item);
    if item.record.anomalies.is_empty() {
        return ui::TableCell::plain(text);
    }
    let mark = look.glyphs.mark(ui::marks::Mark::Anomaly);
    ui::TableCell::plain(look.paint(ui::palette::Role::Bad, format!("{mark} {text}")))
}

/// The BUDGET cell (plan PR 2.3b): the meter of the tightest resolved
/// limit, picked by the engine against the Run's real totals (its subtree,
/// and its instance's lifetime on process-owning rows) so an overrun shows,
/// then what is left (`620 left`, `over 40`) and `+N` for the other limits.
/// A resolved action with no ceiling shows the action; nothing resolved is
/// the honest `—`.
fn budget_meter_cell(look: ui::Look, item: &hekma_engine::RunSummary) -> ui::TableCell {
    let Some(budget) = &item.budget else {
        return ui::TableCell::muted("—");
    };
    let usage = hekma_engine::ScopeUsage::of_run(&item.usage, item.cumulative_usage.as_ref());
    let uses = budget.view.limit_uses_with(&usage);
    match super::limits::meter_cell(look, &uses) {
        Some(cell) => ui::TableCell::plain(cell),
        None => ui::TableCell::plain(format!("({})", budget.view.breach_action.as_str())),
    }
}

/// The CONTROL cell (story 22-2): the depth, then the custody of a Run that
/// owns a process (`supervised · custody on`, `supervised · custody off
/// (opted-out)`).
fn control_cell(depth: &str, custody: Option<&hekma_engine::CustodyView>) -> String {
    match custody {
        Some(view) => format!("{depth} · custody {}", custody_cell(Some(view))),
        None => depth.to_string(),
    }
}

/// A Run's custody (story 22-2): `on`, `off (<reason>)`, or `-` for a Run
/// that owns no process.
pub(crate) fn custody_cell(custody: Option<&hekma_engine::CustodyView>) -> String {
    match custody {
        Some(view) if view.state == "on" => "on".to_string(),
        Some(view) => format!("{} ({})", view.state, view.reason),
        None => "-".to_string(),
    }
}

/// The empty page's note, worded for what was asked: a later page, a
/// Selector, the `--all` view or the exceptions view.
fn empty_note(all: bool, next_page: &NextPage) -> String {
    if next_page.cursor_given {
        return "no more Runs after this cursor".to_string();
    }
    if let Some(selector) = &next_page.selector {
        return if all {
            format!(
                "no Runs carry {selector} — none open and none ended inside the 7-day \
                 ended-Run window"
            )
        } else {
            format!("no Runs carrying {selector} need attention")
        };
    }
    if all {
        "no Runs to list — none open and none ended inside the 7-day ended-Run window".to_string()
    } else {
        "no Runs need attention — no Anomalies and no held, silent or stale statuses".to_string()
    }
}

/// The counts footer and the exact next-page hint (stderr; stdout stays
/// parseable).
fn footer(listing: &RunListing, all: bool, next_page: &NextPage) {
    // In the ASCII set its separators fold too, as the title's do.
    ui::note(
        ui::Look::stderr()
            .glyphs
            .fold(&footer_text(listing, all, next_page)),
    );
}

/// The footer's text (one construction site, unit-testable).
fn footer_text(listing: &RunListing, all: bool, next_page: &NextPage) -> String {
    let RunListing {
        counts,
        next_cursor,
        ..
    } = listing;
    let mut note = format!(
        "{} listed · {} healthy open Run{}",
        counts.listed,
        counts.healthy_open,
        if counts.healthy_open == 1 { "" } else { "s" },
    );
    if !all {
        note.push_str(" not shown (--all lists them)");
    }
    if let Some(cursor) = next_cursor {
        note.push_str(&format!(" · next page: {}", next_page.command(cursor)));
    }
    note
}

/// The RUN cell: the instance name on process-owning rows (the grain an
/// operator acts on), a wire Run's identity (`unattributed`,
/// `binding <name>`, the external id — story 23-1), else the run id (a
/// child Run inside a process).
fn run_cell(item: &hekma_engine::RunSummary) -> String {
    let cell = identity_cell(item).unwrap_or_else(|| {
        match (&item.record.instance, item.record.process_owner) {
            (Some(instance), true) => instance.clone(),
            _ => item.record.run_id.as_str().to_string(),
        }
    });
    // The legacy root route's Run is an adopted agent's (it has an
    // instance), so the note rides whatever the cell names.
    if item.before_shared_proxy {
        format!("{cell} (started before the shared proxy)")
    } else {
        cell
    }
}

/// A wire Run's rendered identity, when it has one: the unattributed Run,
/// a binding's Run, a split Run or a hint child (story 23-1). Instanceless
/// Runs without an identity fall back to their id.
pub(crate) fn identity_cell(item: &hekma_engine::RunSummary) -> Option<String> {
    if item.record.instance.is_some() {
        return None;
    }
    let (namespace, external) = item.identity.as_ref()?;
    let rendered = match namespace.as_str() {
        // The unattributed Run (proxy/unattributed).
        "proxy" => "unattributed".to_string(),
        // A binding's own Run (binding/<name>).
        "binding" => format!("binding {external}"),
        // A split Run (binding:<name>/<external>) or a hint child
        // (run:<parent>/<external>): the external id names the grain.
        _ => external.clone(),
    };
    Some(rendered)
}

/// The ANOMALIES cell: `breach[block]` — the breach Anomaly with each
/// latched action — beside every other Anomaly, or the honest `—`.
pub(crate) fn anomalies_cell(item: &hekma_engine::RunSummary) -> String {
    if item.record.anomalies.is_empty() {
        return "—".to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    for anomaly in &item.record.anomalies {
        if *anomaly == hekma_engine::Anomaly::Breach {
            let actions: Vec<&str> = item
                .latched
                .iter()
                .map(|latched| latched.action.as_str())
                .collect();
            if actions.is_empty() {
                parts.push("breach".to_string());
            } else {
                let mut unique = actions;
                unique.sort_unstable();
                unique.dedup();
                parts.push(format!("breach[{}]", unique.join(",")));
            }
        } else if *anomaly == hekma_engine::Anomaly::Bypass {
            // Story 22-4: the Anomaly names the host(s) it reached.
            let hosts = item
                .bypass
                .as_ref()
                .map(|bypass| bypass.hosts.join(","))
                .unwrap_or_default();
            if hosts.is_empty() {
                parts.push("bypass".to_string());
            } else {
                parts.push(format!("bypass[{hosts}]"));
            }
        } else {
            parts.push(anomaly.as_str().to_string());
        }
    }
    parts.join(",")
}

/// The note a `silent` Run earns: when it ends if nothing renews it (the
/// `going-silent` Anomaly's time; the cell is too narrow to carry it).
pub(crate) fn silent_note(item: &hekma_engine::RunSummary) -> Option<String> {
    let ends = item.silent_ends_at.as_deref()?;
    Some(format!(
        "{} is silent and ends at {ends} unless it shows activity first (a call or a heartbeat)",
        item.record.run_id
    ))
}

/// Story 22-4: the note lines a Run's bypass slice earns — hosts reached
/// directly that are expected (why, by name), and detection that could not
/// run (why). A Run with the `bypass` Anomaly is named in its cell instead;
/// `active` with no hosts and `unreported` add nothing here (`run show` and
/// `--json` carry every state).
pub(crate) fn bypass_notes(run_id: &str, bypass: Option<&hekma_engine::BypassView>) -> Vec<String> {
    let Some(bypass) = bypass else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    if let Some(why) = bypass.informational.as_deref() {
        let hosts = bypass.hosts.join(", ");
        let reason = match why {
            "no-wire" => {
                "this Run has no wire path (its agent holds its own provider key), so that is \
                 expected until key custody is turned on"
            }
            _ => "key custody is off for this Run, so that is expected",
        };
        notes.push(format!("{run_id} reached {hosts} directly; {reason}"));
    }
    if bypass.detection == "unavailable" {
        let reason = bypass
            .reason
            .as_deref()
            .map(|reason| format!(": {reason}"))
            .unwrap_or_default();
        notes.push(format!(
            "bypass detection is unavailable for {run_id}{reason}"
        ));
    }
    notes
}

/// Story 22-4: a Run's bypass slice on one line (`run show`): the state,
/// the reason, and the hosts with why they are informational.
pub(crate) fn bypass_cell(bypass: &hekma_engine::BypassView) -> String {
    let mut out = bypass.detection.clone();
    if let Some(reason) = &bypass.reason {
        out.push_str(&format!(" ({reason})"));
    }
    if !bypass.hosts.is_empty() {
        out.push_str(&format!(" · reached {}", bypass.hosts.join(", ")));
        if let Some(why) = &bypass.informational {
            out.push_str(&format!(" (informational: {why})"));
        }
    }
    out
}

/// The LABELS cell: `k=v`, a Caller label suffixed `(caller)`.
fn labels_cell(item: &hekma_engine::RunSummary) -> String {
    if item.labels.is_empty() {
        return "—".to_string();
    }
    item.labels
        .iter()
        .map(|label| {
            if label.source == hekma_engine::LabelSource::Caller {
                format!("{}={} (caller)", label.key, label.value)
            } else {
                format!("{}={}", label.key, label.value)
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The USAGE cell: the subtree tokens plus the derived dollars (the
/// estimate qualifier lives in the column header). A Run with no usage
/// shows an honest zero token count, never a fabricated `$0.00` — the
/// dollar figure rides only when the derivation priced one.
fn usage_cell(item: &hekma_engine::RunSummary) -> String {
    let tokens = item
        .usage
        .input_tokens
        .saturating_add(item.usage.output_tokens);
    let dollars = if item.usage.cost_micros.0 > 0 {
        format!(" · {}", render_dollars_bare(item.usage.cost_micros))
    } else {
        String::new()
    };
    format!("{tokens} tok{dollars}")
}

/// The HEADROOM cell: the per-run tokens and dollars remaining against the
/// RESOLVED ceilings, `policy:<name>` suffixed when a Policy sourced them,
/// and — on process-owning rows with a cumulative ceiling — the cumulative
/// token headroom appended (`· cum N tok`). The honest `—` when nothing is
/// resolved.
fn headroom_cell(item: &hekma_engine::RunSummary) -> String {
    let Some(budget) = &item.budget else {
        return "—".to_string();
    };
    let mut parts: Vec<String> = Vec::new();
    if let (Some(_limit), Some(remaining)) =
        (budget.view.per_run_limit, budget.view.per_run_remaining)
    {
        parts.push(format!("{remaining} tok"));
    }
    if let Some(remaining) = budget.view.per_run_dollars_remaining {
        parts.push(render_dollars_bare(Micros(remaining.0.max(0))).to_string());
    }
    if parts.is_empty() {
        // A resolved action with no ceiling: show the action honestly
        // rather than an empty cell.
        return format!("({})", budget.view.breach_action.as_str());
    }
    let mut cell = parts.join(" · ");
    match &budget.sources.tokens_per_run {
        hekma_engine::LimitSource::Policy(name) => {
            cell.push_str(&format!(" policy:{name}"));
        }
        hekma_engine::LimitSource::Default => cell.push_str(" policy:default"),
        _ => {}
    }
    if let (Some(_limit), Some(remaining)) = (
        budget.view.cumulative_limit,
        budget.view.cumulative_remaining,
    ) {
        cell.push_str(&format!(" · cum {remaining} tok"));
    }
    cell
}

/// A request that cannot be honored as given (exit `2`).
fn invalid(message: String) -> Box<dyn std::error::Error> {
    RunInvalid {
        message,
        ..Default::default()
    }
    .into()
}

/// The STATUS cell (story 23-4): a held Run with parked calls shows how
/// many and how long the oldest has waited.
pub(crate) fn status_cell(item: &hekma_engine::RunSummary) -> String {
    let status = item.record.status.as_str();
    if item.held_calls == 0 {
        return status.to_string();
    }
    match item.oldest_held_age_secs {
        Some(age) => format!("{status} ({} calls, oldest {age}s)", item.held_calls),
        None => format!("{status} ({} calls)", item.held_calls),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hekma_engine::{
        Anomaly, BreachAction, BreachDimension, BreachScope, BudgetView, Label, LabelSource,
        LatchedBreach, ListingCounts, RunRecord, RunStatus, RunUsage,
    };

    fn summary(run_id: &str, owner: bool) -> hekma_engine::RunSummary {
        hekma_engine::RunSummary {
            record: RunRecord {
                run_id: hekma_engine::RunId::from_wire(run_id),
                control_depth: hekma_engine::ControlDepth::Supervised,
                wire_path: false,
                status: RunStatus::Active,
                anomalies: Vec::new(),
                parent_run_id: None,
                instance: Some("demo".to_string()),
                process_owner: owner,
                end_cause: None,
                created_at: "t".into(),
                updated_at: "t".into(),
                ended_at: None,
            },
            labels: Vec::new(),
            usage: RunUsage::default(),
            cumulative_usage: None,
            latched: Vec::new(),
            budget: None,
            kept_on_pause: false,
            identity: None,
            before_shared_proxy: false,
            custody: None,
            bypass: None,
            dispositions: Vec::new(),
            silent_ends_at: None,
            held_calls: 0,
            oldest_held_age_secs: None,
            last_hold_end: None,
        }
    }

    fn budgetted(budget: hekma_engine::RunBudgetView) -> hekma_engine::RunSummary {
        let mut item = summary("run_X", true);
        item.budget = Some(budget);
        item
    }

    #[test]
    fn the_run_cell_names_the_instance_on_owner_rows_and_the_id_on_children() {
        let owner = summary("run_OWNER", true);
        assert_eq!(run_cell(&owner), "demo");
        let child = summary("run_CHILD", false);
        assert_eq!(run_cell(&child), "run_CHILD");
    }

    #[test]
    fn the_run_cell_renders_wire_identities_and_the_legacy_route_note() {
        let wire = |namespace: &str, external: &str| {
            let mut item = summary("run_W", false);
            item.record.instance = None;
            item.identity = Some((namespace.to_string(), external.to_string()));
            item
        };
        assert_eq!(run_cell(&wire("proxy", "unattributed")), "unattributed");
        assert_eq!(run_cell(&wire("binding", "openai")), "binding openai");
        assert_eq!(run_cell(&wire("binding:openai", "team-a")), "team-a");
        // An instance's own Run keeps its name even when it has an identity.
        let mut owned = wire("binding", "openai");
        owned.record.instance = Some("demo".to_string());
        owned.record.process_owner = true;
        assert_eq!(run_cell(&owned), "demo");
        // The legacy root route's Run is an adopted agent's (it has an
        // instance), and the note still shows.
        let mut legacy = summary("run_L", true);
        legacy.before_shared_proxy = true;
        assert_eq!(run_cell(&legacy), "demo (started before the shared proxy)");
    }

    #[test]
    fn a_silent_run_lists_going_silent_and_names_when_it_ends_in_a_note() {
        let mut item = summary("run_Q", false);
        item.record.status = RunStatus::Silent;
        item.record.anomalies = vec![Anomaly::GoingSilent];
        assert_eq!(anomalies_cell(&item), "going-silent");
        assert_eq!(silent_note(&item), None, "no end time, no note");
        item.silent_ends_at = Some("2026-12-01T11:00:00Z".to_string());
        let note = silent_note(&item).unwrap();
        assert!(
            note.contains("run_Q is silent and ends at 2026-12-01T11:00:00Z")
                && note.contains("unless it shows activity first"),
            "{note}"
        );
    }

    #[test]
    fn the_anomalies_cell_renders_each_latched_action_on_the_breach() {
        let mut fenced = summary("run_F", true);
        fenced.record.anomalies = vec![Anomaly::Breach, Anomaly::Failed];
        fenced.latched = vec![LatchedBreach {
            dimension: BreachDimension::Tokens,
            scope: BreachScope::PerRun,
            action: BreachAction::Block,
        }];
        assert_eq!(anomalies_cell(&fenced), "breach[block],failed");
        // A breach with no latch renders bare (an unpriced cap keeps the
        // Anomaly and never invents an action).
        let mut bare = summary("run_B", true);
        bare.record.anomalies = vec![Anomaly::Breach];
        assert_eq!(anomalies_cell(&bare), "breach");
        let clean = summary("run_C", true);
        assert_eq!(anomalies_cell(&clean), "—");
    }

    #[test]
    fn the_labels_cell_marks_caller_labels() {
        let mut labeled = summary("run_L", false);
        labeled.labels = vec![
            Label::bound("team", "core"),
            Label::caller("flow", "triage"),
        ];
        assert_eq!(labels_cell(&labeled), "team=core,flow=triage (caller)");
        assert_eq!(labels_cell(&summary("run_N", false)), "—");
    }

    #[test]
    fn the_usage_cell_renders_subtree_tokens_and_only_priced_dollars() {
        let mut used = summary("run_U", true);
        used.usage = RunUsage {
            input_tokens: 100,
            output_tokens: 50,
            cached_tokens: None,
            cost_micros: Micros(50_000),
            estimate: hekma_engine::EstimateLabel::Estimated,
        };
        assert_eq!(usage_cell(&used), "150 tok · $0.05");
        // Unpriced: tokens only, never a fabricated $0.00.
        let mut unpriced = used.clone();
        unpriced.usage.cost_micros = Micros(0);
        assert_eq!(usage_cell(&unpriced), "150 tok");
    }

    #[test]
    fn the_headroom_cell_names_the_policy_and_the_cumulative_scope() {
        use hekma_engine::{BudgetView, LimitSource, LimitSources};
        let sources = |tokens_per_run: LimitSource| LimitSources {
            tokens_per_run,
            tokens_cumulative: LimitSource::Unset,
            dollars_per_run: LimitSource::Unset,
            dollars_cumulative: LimitSource::Unset,
            breach_action: LimitSource::Default,
            scent_check: LimitSource::Default,
            rate: LimitSource::Unset,
        };
        let budget = hekma_engine::RunBudgetView {
            view: BudgetView {
                per_run_limit: Some(1_000),
                per_run_remaining: Some(500),
                cumulative_limit: Some(5_000),
                cumulative_remaining: Some(1_200),
                per_run_dollars_remaining: Some(Micros(400_000)),
                breach_action: BreachAction::Warn,
                ..empty_view()
            },
            sources: sources(LimitSource::Policy("tight".to_string())),
            effective_action: BreachAction::Warn,
        };
        let item = budgetted(budget.clone());
        assert_eq!(
            headroom_cell(&item),
            "500 tok · $0.40 policy:tight · cum 1200 tok"
        );
        // The default Policy names itself too; a child row carries no
        // cumulative block at all.
        let budget = hekma_engine::RunBudgetView {
            view: BudgetView {
                per_run_limit: Some(1_000),
                per_run_remaining: Some(500),
                per_run_dollars_remaining: Some(Micros(400_000)),
                breach_action: BreachAction::Warn,
                ..empty_view()
            },
            sources: sources(LimitSource::Default),
            effective_action: BreachAction::Warn,
        };
        let item = budgetted(budget);
        assert_eq!(headroom_cell(&item), "500 tok · $0.40 policy:default");
        // An instance-configured ceiling carries no Policy suffix.
        let budget = hekma_engine::RunBudgetView {
            view: BudgetView {
                per_run_limit: Some(1_000),
                per_run_remaining: Some(0),
                breach_action: BreachAction::Pause,
                ..empty_view()
            },
            sources: sources(LimitSource::Instance),
            effective_action: BreachAction::Pause,
        };
        let item = budgetted(budget);
        assert_eq!(headroom_cell(&item), "0 tok");
        // Nothing resolved: the honest absence.
        assert_eq!(headroom_cell(&summary("run_Z", true)), "—");
        let _ = LabelSource::Bound;
    }

    /// An all-absent [`BudgetView`] base for the cell tests.
    fn empty_view() -> BudgetView {
        BudgetView {
            per_run_limit: None,
            per_run_remaining: None,
            cumulative_limit: None,
            cumulative_remaining: None,
            per_run_cost_cap: None,
            per_run_dollars_remaining: None,
            cumulative_cost_cap: None,
            cumulative_dollars_remaining: None,
            estimate_label: None,
            breach_action: BreachAction::Warn,
            policies: Vec::new(),
        }
    }

    #[test]
    fn the_footer_names_the_counts_and_the_exact_next_page() {
        let mut listing = RunListing {
            items: Vec::new(),
            next_cursor: None,
            counts: ListingCounts {
                listed: 3,
                healthy_open: 212,
            },
        };
        let plain = NextPage {
            all: false,
            selector: None,
            limit: None,
            cursor_given: false,
        };
        assert_eq!(
            footer_text(&listing, false, &plain),
            "3 listed · 212 healthy open Runs not shown (--all lists them)"
        );
        listing.next_cursor = Some("dnVuXzE".to_string());
        assert_eq!(
            footer_text(&listing, false, &plain),
            "3 listed · 212 healthy open Runs not shown (--all lists them) · next page: \
             hekma ps --cursor dnVuXzE"
        );
        listing.counts.healthy_open = 1;
        let all = NextPage { all: true, ..plain };
        assert_eq!(
            footer_text(&listing, true, &all),
            "3 listed · 1 healthy open Run · next page: hekma ps --all --cursor dnVuXzE"
        );
    }

    #[test]
    fn the_next_page_hint_repeats_the_view_the_selector_and_the_limit() {
        // The cursor encodes only the last run id: the hint must carry the
        // rest, or the copied command pages a DIFFERENT listing.
        let next = NextPage {
            all: true,
            selector: Some("team=core,env=prod".to_string()),
            limit: Some(100),
            cursor_given: true,
        };
        assert_eq!(
            next.command("dnVuXzE"),
            "hekma ps --all --selector team=core,env=prod --limit 100 --cursor dnVuXzE"
        );
        let next = NextPage {
            all: false,
            selector: None,
            limit: Some(0),
            cursor_given: false,
        };
        assert_eq!(next.command("c"), "hekma ps --limit 0 --cursor c");
    }

    #[test]
    fn the_empty_note_names_what_was_asked() {
        let base = NextPage {
            all: false,
            selector: None,
            limit: None,
            cursor_given: false,
        };
        assert_eq!(
            empty_note(false, &base),
            "no Runs need attention — no Anomalies and no held, silent or stale statuses"
        );
        assert!(empty_note(
            true,
            &NextPage {
                all: true,
                ..base.clone()
            }
        )
        .contains("none open and none ended inside the 7-day ended-Run window"));
        let selected = NextPage {
            selector: Some("team=core".to_string()),
            ..base.clone()
        };
        assert_eq!(
            empty_note(false, &selected),
            "no Runs carrying team=core need attention"
        );
        assert!(empty_note(true, &selected).starts_with("no Runs carry team=core"));
        let later = NextPage {
            cursor_given: true,
            ..base
        };
        assert_eq!(empty_note(false, &later), "no more Runs after this cursor");
    }

    #[test]
    fn a_malformed_selector_is_refused_before_the_state_directory_opens() {
        let err = run(PsArgs {
            selector: Some("no-equals".to_string()),
            all: false,
            limit: None,
            cursor: None,
            json: false,
            wide: false,
        })
        .unwrap_err();
        assert!(err.is::<RunInvalid>(), "{err}");
        assert!(err.to_string().contains("no-equals"), "{err}");
    }

    #[test]
    fn a_held_run_shows_its_parked_calls_and_the_oldest_age() {
        let mut item = summary("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T", false);
        item.record.status = hekma_engine::RunStatus::Held;
        assert_eq!(status_cell(&item), "held");
        item.held_calls = 3;
        assert_eq!(status_cell(&item), "held (3 calls)");
        item.oldest_held_age_secs = Some(12);
        assert_eq!(status_cell(&item), "held (3 calls, oldest 12s)");
    }

    #[test]
    fn the_rendered_table_shows_the_parked_count_and_the_oldest_wait_whole() {
        // The unit above checks the cell; this checks the TABLE keeps it: the
        // STATUS column is essential and never cut.
        let look = crate::ui::testing::plain();
        let mut held = summary("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T", false);
        held.record.status = hekma_engine::RunStatus::Held;
        held.held_calls = 3;
        held.oldest_held_age_secs = Some(12);
        let quiet = summary("run_01JZ6Q9G3S8V2X7K4M1N5P0R2V", false);
        let rows = table_rows(look, &[held, quiet]);
        let columns = table_columns();
        let table = |rows: &[Vec<ui::TableCell>], width| {
            ui::Table {
                title: "Runs",
                counts: String::new(),
                columns: &columns,
                rows,
                wide: false,
            }
            .render(look, width)
        };
        for width in [132, 120, 100, 80, 60] {
            let rendered = table(&rows, width);
            assert!(!rendered.cards, "{width}");
            let lines = rendered.lines;
            assert!(
                lines
                    .iter()
                    .any(|line| line.contains("‖ held (3 calls, oldest 12s)")),
                "{width}: {lines:#?}"
            );
            assert!(lines
                .iter()
                .any(|line| line.contains("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T")));
            assert!(!lines.iter().any(|line| line.contains('…')), "{width}");
        }
        // Narrower than the floor, each Run is a card.
        assert!(table(&rows, 40).cards);
        let plain = table_rows(look, &[summary("run_01JZ6Q9G3S8V2X7K4M1N5P0R2V", false)]);
        let lines = table(&plain, 132).lines;
        assert!(lines[3].contains("● active"), "{}", lines[3]);
    }

    #[test]
    fn the_title_counts_and_the_anomaly_and_budget_cells() {
        let look = crate::ui::testing::plain();
        let listing = RunListing {
            items: Vec::new(),
            next_cursor: None,
            counts: ListingCounts {
                listed: 2,
                healthy_open: 1,
            },
        };
        assert_eq!(title_counts(&listing, "·"), "2 listed · 1 healthy open Run");
        let mut item = summary("run_A", true);
        assert_eq!(anomalies_table_cell(look, &item).styled_text(look), "—");
        item.record.anomalies = vec![Anomaly::Breach];
        assert_eq!(
            anomalies_table_cell(look, &item).styled_text(look),
            "▴ breach"
        );
        assert_eq!(budget_meter_cell(look, &item).styled_text(look), "—");
        let mut view = empty_view();
        view.per_run_limit = Some(100);
        view.per_run_remaining = Some(0);
        item.usage.input_tokens = 104;
        let budgeted = budgetted(hekma_engine::RunBudgetView {
            view,
            sources: hekma_engine::LimitSources {
                tokens_per_run: hekma_engine::LimitSource::Run,
                tokens_cumulative: hekma_engine::LimitSource::Unset,
                dollars_per_run: hekma_engine::LimitSource::Unset,
                dollars_cumulative: hekma_engine::LimitSource::Unset,
                breach_action: hekma_engine::LimitSource::Unset,
                scent_check: hekma_engine::LimitSource::Unset,
                rate: hekma_engine::LimitSource::Unset,
            },
            effective_action: BreachAction::Warn,
        });
        item.budget = budgeted.budget;
        assert_eq!(
            budget_meter_cell(look, &item).styled_text(look),
            "██████████│█ 104%  over 4"
        );
        item.budget.as_mut().unwrap().view.per_run_limit = None;
        assert_eq!(budget_meter_cell(look, &item).styled_text(look), "(warn)");
    }

    #[test]
    fn a_bypass_names_its_hosts_and_expected_or_unchecked_ones_are_notes() {
        let mut item = summary("run_B", true);
        item.record.anomalies = vec![Anomaly::Bypass];
        item.bypass = Some(hekma_engine::BypassView {
            detection: "active".into(),
            reason: None,
            hosts: vec!["api.x.com".into(), "api.y.com".into()],
            informational: None,
        });
        assert_eq!(anomalies_cell(&item), "bypass[api.x.com,api.y.com]");
        assert!(bypass_notes("run_B", item.bypass.as_ref()).is_empty());
        assert_eq!(
            bypass_cell(item.bypass.as_ref().unwrap()),
            "active · reached api.x.com, api.y.com"
        );
        item.bypass = None;
        assert_eq!(anomalies_cell(&item), "bypass");

        let expected = hekma_engine::BypassView {
            detection: "active".into(),
            reason: None,
            hosts: vec!["api.x.com".into()],
            informational: Some("no-wire".into()),
        };
        assert_eq!(
            bypass_notes("run_N", Some(&expected)),
            vec![
                "run_N reached api.x.com directly; this Run has no wire path (its agent holds \
                 its own provider key), so that is expected until key custody is turned on"
                    .to_string()
            ]
        );
        assert_eq!(
            bypass_cell(&expected),
            "active · reached api.x.com (informational: no-wire)"
        );
        let off = hekma_engine::BypassView {
            informational: Some("custody-off".into()),
            ..expected.clone()
        };
        assert!(bypass_notes("run_O", Some(&off))[0]
            .ends_with("key custody is off for this Run, so that is expected"));
        let unavailable = hekma_engine::BypassView {
            detection: "unavailable".into(),
            reason: Some("the tree could not be read".into()),
            hosts: Vec::new(),
            informational: None,
        };
        assert_eq!(
            bypass_notes("run_U", Some(&unavailable)),
            vec![
                "bypass detection is unavailable for run_U: the tree could not be read".to_string()
            ]
        );
        assert_eq!(
            bypass_cell(&unavailable),
            "unavailable (the tree could not be read)"
        );
        let unreported = hekma_engine::BypassView {
            detection: "unreported".into(),
            reason: None,
            hosts: Vec::new(),
            informational: None,
        };
        assert!(bypass_notes("run_R", Some(&unreported)).is_empty());
        assert_eq!(bypass_cell(&unreported), "unreported");
        assert!(bypass_notes("run_X", None).is_empty());
    }
}
