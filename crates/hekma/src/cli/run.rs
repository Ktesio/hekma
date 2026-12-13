//! `hekma run` — Runs as first-class entities (story 21-2, PRD FR-43 /
//! FR-49): open a child Run under a supervised Run, close it, and show any
//! Run. A child Run is a Host's unit of work inside an agent's process: its
//! usage rolls up to every ancestor, and every ancestor's ceilings apply.
//!
//! Results go to stdout (a table, or the `--json` document), diagnostics to
//! stderr (AD-12). Listing every Run is `hekma ps`'s job.
//!
//! One data-path owner (AD-20): `open` and `close` are writes, routed to the
//! state root's local Service Host (`POST /v0/runs`,
//! `POST /v0/runs/{id}/close`), found or started as every `hekma agent`
//! write is; `show` reads `state.db` read-only and starts nothing.

use hekma_engine::{BreachAction, ChildRunRequest, RunError, RunLimits, RunParent, RunView};
use serde::Serialize;
use serde_json::{json, Value};

use super::agent::{open_read_only_engine, route, RoutedError};
use super::host_client::{segment, CallError};
use crate::error::{AgentIo, AgentNotFound, AgentStore, RunInvalid, RunInvalidState, RunNotFound};
use crate::ui;

/// The `--json` document for one Run.
#[derive(Serialize)]
struct RunDocument<'a> {
    schema_version: u32,
    run: &'a RunView,
}

/// The `--json` document's schema version (the Run document family).
const RUN_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// The flags of `hekma run open`.
pub struct OpenArgs {
    pub parent: String,
    pub labels: Vec<String>,
    pub token_budget: Option<u64>,
    pub dollar_cap: Option<String>,
    pub breach_action: Option<String>,
    pub external_id: Option<String>,
    pub print_key: bool,
    pub json: bool,
}

/// `hekma run open --parent <run-id|instance> …` — open a child Run.
pub fn open(args: OpenArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mut request = open_request(&args)?;
    // A parent that is not a registered agent but is the end of one Run's
    // id is that Run (short Run ids).
    if let RunParent::Instance(name) = &request.parent {
        if let Some(run_id) = super::run_ref::agent_or_run(name)? {
            request.parent = RunParent::Run(hekma_engine::RunId::from_wire(run_id));
        }
    }
    let mut body = json!({
        "labels": request
            .labels
            .iter()
            .cloned()
            .collect::<std::collections::BTreeMap<String, String>>(),
    });
    match &request.parent {
        RunParent::Run(id) => body["parent_run_id"] = json!(id.as_str()),
        RunParent::Instance(name) => body["parent_instance"] = json!(name),
    }
    if let Some(tokens) = args.token_budget {
        body["token_budget"] = json!(tokens);
    }
    if let Some(cap) = &args.dollar_cap {
        body["dollar_cap"] = json!(cap);
    }
    if let Some(action) = request.limits.breach_action {
        body["breach_action"] = json!(action.as_str());
    }
    if let Some(external) = &args.external_id {
        body["external_id"] = json!(external);
    }
    // Story 22-1: credentials are issued only when asked for — a CLI that
    // printed them by default would leave them in terminal scrollback and
    // CI logs.
    body["issue_credentials"] = json!(args.print_key);
    let routed = route("POST", "/v0/runs", Some(body));
    let credentials = routed
        .as_ref()
        .ok()
        .and_then(|routed| routed.value.as_ref())
        .and_then(|document| document.get("credentials"))
        .cloned();
    let view = routed_run(routed)?;
    if !args.print_key {
        return render(&view, args.json, "opened");
    }
    let Some(credentials) = credentials else {
        // A retried --external-id returns the existing Run: its credentials
        // were shown when it opened and cannot be shown again.
        render(&view, args.json, "opened")?;
        ui::note(
            "No credentials were issued: the Run already existed under this external id, and its \
             credentials are shown only when it opens.",
        );
        return Ok(());
    };
    if args.json {
        let document = json!({
            "schema_version": RUN_DOCUMENT_SCHEMA_VERSION,
            "run": view,
            "credentials": credentials,
        });
        println!("{}", serde_json::to_string_pretty(&document)?);
    } else {
        print!("{}", render_text(&view, "opened"));
        let field = |name: &str| credentials.get(name).and_then(Value::as_str).unwrap_or("");
        println!("run key: {}", field("run_key"));
        println!("refresh credential: {}", field("refresh_credential"));
    }
    ui::note(
        "These credentials are shown once and are not stored. Keep them somewhere safe; \
         `hekma run revoke-keys` revokes them.",
    );
    Ok(())
}

/// The `--json` document of `hekma run keys`.
#[derive(Serialize)]
struct KeysDocument<'a> {
    schema_version: u32,
    run_id: &'a str,
    keys: &'a [hekma_engine::CredentialSummary],
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
}

/// What `hekma run keys` says for a live supervised Run with no key.
const BEFORE_RUN_KEYS: &str = "This Run started before Run Keys; it gets one at its next launch.";

/// `hekma run keys <run-id>` — a Run's credentials, read-only: token ids,
/// classes, states and causes, never a key. Starts nothing.
pub fn keys(run_id: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let run_id = &super::run_ref::run_id_arg(run_id)?;
    let engine = open_read_only_engine()?;
    let blocking = engine.blocking();
    let keys = blocking.run_keys(run_id).map_err(map_run_error)?;
    let view = blocking.run(run_id).map_err(map_run_error)?;
    let note = (keys.is_empty() && view.record.process_owner && !view.record.is_ended())
        .then_some(BEFORE_RUN_KEYS);
    if json {
        let document = KeysDocument {
            schema_version: RUN_DOCUMENT_SCHEMA_VERSION,
            run_id,
            keys: &keys,
            note,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    print!("{}", render_keys(run_id, &keys, note));
    Ok(())
}

/// The human rendering of a Run's credentials (plan PR 2.5b): a card
/// headed by the Run and its count, the note when there is one, then one
/// grid row per credential.
fn render_keys(
    run_id: &str,
    keys: &[hekma_engine::CredentialSummary],
    note: Option<&str>,
) -> String {
    let look = ui::Look::stdout();
    let mut out = keys_card(look, run_id, keys, note)
        .render(look, ui::display_width())
        .join("\n");
    out.push('\n');
    out
}

/// The card [`render_keys`] prints.
fn keys_card(
    look: ui::Look,
    run_id: &str,
    keys: &[hekma_engine::CredentialSummary],
    note: Option<&str>,
) -> ui::card::Card {
    let heading = format!(
        "{}  {}",
        ui::card::heading(look, &format!("Run {run_id}"), None),
        look.paint(
            ui::palette::Role::Quiet,
            format!("{} credential(s)", keys.len())
        )
    );
    let columns = [
        ui::TableColumn::new("TOKEN ID", 1, 40),
        ui::TableColumn::new("CLASS", 1, 20),
        ui::TableColumn::new("STATE", 1, 20),
        ui::TableColumn::new("GEN", 1, 10).right(),
        ui::TableColumn::new("ISSUED BY", 1, 40),
        ui::TableColumn::new("ISSUED", 1, 40),
        ui::TableColumn::new("CAUSE", 1, 60),
    ];
    let dash = || ui::TableCell::plain("—");
    let rows: Vec<Vec<ui::TableCell>> = keys
        .iter()
        .map(|key| {
            vec![
                ui::TableCell::plain(key.token_id.clone()),
                ui::TableCell::plain(key.class.as_str()),
                ui::TableCell::plain(key.state.as_str()),
                key.launch_generation
                    .map(|g| ui::TableCell::plain(g.to_string()))
                    .unwrap_or_else(dash),
                key.issued_by
                    .clone()
                    .map(ui::TableCell::plain)
                    .unwrap_or_else(dash),
                ui::TableCell::plain(key.issued_at.clone()),
                key.revoke_cause
                    .clone()
                    .map(ui::TableCell::plain)
                    .unwrap_or_else(dash),
            ]
        })
        .collect();
    let mut card = ui::card::Card::new(heading);
    if let Some(note) = note {
        card = card.lines(vec![note.to_string()]);
    }
    if !rows.is_empty() {
        card = card.lines(ui::card::grid(look, &columns, &rows));
    }
    card
}

/// `hekma run revoke-keys <run-id> [--no-cascade]` — revoke a Run's
/// credentials (routed through the Service Host: the revocation is
/// committed and published before the host answers).
pub fn revoke_keys(
    run_id: &str,
    cascade: bool,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let run_id = &super::run_ref::run_id_arg(run_id)?;
    let routed = match route(
        "POST",
        &format!("/v0/runs/{}/revoke-keys", segment(run_id)),
        Some(json!({ "cascade": cascade })),
    ) {
        Ok(routed) => routed,
        Err(RoutedError::Call(CallError::Coded { code, message })) => {
            return Err(map_run_code(&code, message))
        }
        Err(err) => return Err(err.into_diagnostic()),
    };
    let Some(document) = routed.value else {
        return Err(AgentIo {
            message: format!(
                "The local Service Host (pid {}) applied the revocation but sent no report; \
                 check it with: hekma run keys {run_id}",
                routed.host_pid
            ),
            ..Default::default()
        }
        .into());
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    print!("{}", render_revoked(run_id, &document));
    Ok(())
}

/// The human rendering of a revocation report.
fn render_revoked(run_id: &str, document: &Value) -> String {
    let rows = document
        .get("revoked")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let cascaded = |row: &Value| row.get("cascaded").and_then(Value::as_bool) == Some(true);
    let own = rows.iter().filter(|row| !cascaded(row)).count();
    let under = rows.len() - own;
    let mut out = ui::success_text(format!(
        "Revoked {own} credential(s) for {run_id} and {under} under its child Runs; calls \
         presenting them are refused from now on."
    ));
    out.push('\n');
    let text = |row: &Value, field: &str| {
        row.get(field)
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string()
    };
    for row in &rows {
        out.push_str(&format!(
            "  {}  {}  {}\n",
            text(row, "run_id"),
            text(row, "class"),
            text(row, "token_id")
        ));
    }
    if document.get("reuse_cleared").and_then(Value::as_bool) == Some(true) {
        out.push_str("The Run's credential-reuse Anomaly is cleared.\n");
    }
    out
}

/// `hekma run close <run-id>` — close a child Run.
pub fn close(run_id: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let view = routed_run(route(
        "POST",
        &format!("/v0/runs/{}/close", segment(run_id)),
        None,
    ))?;
    render(&view, json, "closed")
}

/// `hekma run show <run-id>` — one Run, read-only. A Run compacted past
/// the retention window answers its summary (story 24-4), never a bare
/// not-found.
pub fn show(run_id: &str, json: bool) -> Result<(), Box<dyn std::error::Error>> {
    let run_id = &super::run_ref::run_id_arg(run_id)?;
    let engine = open_read_only_engine()?;
    let view = match engine.blocking().run(run_id) {
        Ok(view) => view,
        Err(RunError::NotFound { .. }) => match engine.blocking().compacted_run(run_id) {
            Ok(Some(compacted)) => return render_compacted(&compacted, json),
            Ok(None) => {
                return Err(map_run_error(RunError::NotFound {
                    run_id: run_id.to_string(),
                }))
            }
            // A failed read of the summary is not "not found": say so.
            Err(err) => return Err(map_run_error(RunError::Store(err))),
        },
        Err(err) => return Err(map_run_error(err)),
    };
    render(&view, json, "")
}

/// The flags of `hekma run reconcile`.
pub struct ReconcileArgs {
    pub run_id: String,
    pub input: u64,
    pub output: u64,
    pub cached: Option<u64>,
    pub dollars: Option<String>,
    pub source: String,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub json: bool,
}

/// `hekma run reconcile` (story 19-5): submit a Run's confirmed usage
/// through the local Service Host (`POST /v0/runs/{id}/reconciliation`).
pub fn reconcile(mut args: ReconcileArgs) -> Result<(), Box<dyn std::error::Error>> {
    if hekma_engine::ReconcileSource::from_wire(&args.source).is_none() {
        return Err(invalid(format!(
            "--source must be `provider` or `host` (got `{}`)",
            args.source
        )));
    }
    let cost_micros = match &args.dollars {
        Some(raw) => Some(
            hekma_engine::parse_dollars_to_micros(raw)
                .map_err(|err| invalid(format!("--dollars: {err}")))?
                .get(),
        ),
        None => None,
    };
    args.run_id = super::run_ref::run_id_arg(&args.run_id)?;
    // Without --ref the submission names itself from every field a replay
    // compares, so an identical retry is a replay and a corrected one (other
    // figures, source or note) is a new submission.
    let reference = args
        .reference
        .clone()
        .unwrap_or_else(|| automatic_reference(&args, cost_micros));
    let routed = route(
        "POST",
        &format!("/v0/runs/{}/reconciliation", segment(&args.run_id)),
        Some(json!({
            "reference": reference,
            "source": args.source,
            "input_tokens": args.input,
            "output_tokens": args.output,
            "cached_tokens": args.cached,
            "cost_micros": cost_micros,
            "note": args.note,
        })),
    )
    .map_err(|err| match err {
        RoutedError::Call(CallError::Coded { code, message }) => map_run_code(&code, message),
        other => other.into_diagnostic(),
    })?;
    let document = routed.value.unwrap_or(Value::Null);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    let replayed = document["replayed"].as_bool().unwrap_or(false);
    if replayed {
        println!(
            "Run {} already has this reconciliation ({}); nothing changed",
            args.run_id, reference
        );
    } else {
        println!(
            "{}",
            ui::success_text(format!(
                "Run {} reconciled: {} in / {} out{} ({}, reference {})",
                args.run_id,
                args.input,
                args.output,
                cost_micros
                    .map(|micros| format!(
                        ", {}",
                        hekma_engine::render_dollars(
                            hekma_engine::Micros(micros),
                            hekma_engine::EstimateLabel::Reconciled
                        )
                    ))
                    .unwrap_or_default(),
                args.source,
                reference
            ))
        );
        println!("  Show the drift with: hekma run show {}", args.run_id);
    }
    Ok(())
}

/// The reference `hekma run reconcile` builds without `--ref`: the four
/// figures, plus a short digest of the source and note whenever either is
/// not the default (`host`, no note). Reconciliation is unreleased, so no
/// shipped release built the unsuffixed form; keeping it for the default
/// case only spares `state.db` files written by pre-release builds.
fn automatic_reference(args: &ReconcileArgs, cost_micros: Option<i64>) -> String {
    use sha2::{Digest, Sha256};
    let figure = |value: Option<String>| value.unwrap_or_else(|| "x".into());
    let mut reference = format!(
        "cli-{}-{}-{}-{}",
        args.input,
        args.output,
        figure(args.cached.map(|c| c.to_string())),
        figure(cost_micros.map(|c| c.to_string()))
    );
    let note = args.note.as_deref();
    if args.source != "host" || note.is_some() {
        let mut digest = Sha256::new();
        digest.update(args.source.as_bytes());
        digest.update([0]);
        digest.update(note.unwrap_or_default().as_bytes());
        // A note of "" differs from no note: tell them apart.
        digest.update([u8::from(note.is_some())]);
        let hex: String = digest
            .finalize()
            .iter()
            .take(6)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        reference.push('-');
        reference.push_str(&hex);
    }
    reference
}

/// The RECONCILED line of `hekma run show` (story 19-5).
fn reconciled_value(view: &hekma_engine::ReconciledView) -> String {
    let figures = &view.current.figures;
    let signed = |value: i64| {
        if value > 0 {
            format!("+{value}")
        } else {
            value.to_string()
        }
    };
    let cost = figures
        .cost_micros
        .map(|cost| {
            format!(
                ", {}",
                hekma_engine::render_dollars(cost, hekma_engine::EstimateLabel::Reconciled)
            )
        })
        .unwrap_or_default();
    let mut drift = format!(
        "{} in / {} out",
        signed(view.drift.input_tokens),
        signed(view.drift.output_tokens)
    );
    if let Some(cost) = view.drift.cost_micros {
        let sign = if cost >= 0 { "+" } else { "-" };
        drift.push_str(&format!(
            ", {sign}{}",
            hekma_engine::render_dollars_bare(hekma_engine::Micros(cost.abs()))
        ));
    }
    format!(
        "{} tokens ({} in / {} out){cost} — {}, {}; drift {drift}{}",
        figures.input_tokens + figures.output_tokens,
        figures.input_tokens,
        figures.output_tokens,
        figures.source.as_str(),
        figures.reference,
        if view.submissions > 1 {
            format!(" ({} submissions)", view.submissions)
        } else {
            String::new()
        }
    )
}

/// The `--json` document for a compacted Run.
#[derive(Serialize)]
struct CompactedDocument<'a> {
    schema_version: u32,
    compacted_run: &'a hekma_engine::CompactedRun,
}

fn render_compacted(
    run: &hekma_engine::CompactedRun,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if json {
        let document = CompactedDocument {
            schema_version: RUN_DOCUMENT_SCHEMA_VERSION,
            compacted_run: run,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    print!("{}", render_compacted_text(run));
    Ok(())
}

fn render_compacted_text(run: &hekma_engine::CompactedRun) -> String {
    let mut out = format!(
        "run {} (compacted)\n  This Run was compacted: its usage totals, labels and end cause \
         are kept. Its other detail was removed after the retention window.\n",
        run.run_id
    );
    out.push_str(&format!("  depth      {}\n", run.control_depth));
    out.push_str(&format!("  created    {}\n", run.created_at));
    out.push_str(&format!(
        "  ended      {} ({})\n",
        run.ended_at,
        if run.end_cause.is_empty() {
            "no cause recorded"
        } else {
            run.end_cause.as_str()
        }
    ));
    out.push_str(&format!("  compacted  {}\n", run.compacted_at));
    // An unpriced Run shows the honest `—`, as it did while live.
    let dollars = match run.cost_micros {
        Some(cost) => hekma_engine::render_dollars(
            hekma_engine::Micros(cost),
            hekma_engine::EstimateLabel::Estimated,
        ),
        None => "—".to_string(),
    };
    out.push_str(&format!(
        "  usage      {} in / {} out / cached {}, {dollars}\n",
        run.input_tokens, run.output_tokens, run.cached_tokens,
    ));
    // Whether the Run was priced was not recorded (compacted before schema
    // 31, or its Policy resolution was unreadable): say so beside the cost.
    if !run.pricing_known {
        out.push_str(
            "  note       whether this Run was priced is not known: a zero cost here may be an \
             unpriced Run\n",
        );
    }
    if run.labels.is_empty() {
        out.push_str("  labels     none\n");
    } else {
        let labels: Vec<String> = run
            .labels
            .iter()
            .map(|label| format!("{}={}", label.key, label.value))
            .collect();
        out.push_str(&format!("  labels     {}\n", labels.join(", ")));
    }
    out
}

/// The `--json` document for the retention settings.
#[derive(Serialize)]
struct RetentionDocument<'a> {
    schema_version: u32,
    settings: &'a hekma_engine::RetentionSettings,
    compaction: &'a hekma_engine::CompactionState,
}

/// `hekma run retention [--runs N] [--calls N] [--json]` (story 24-4): with
/// no window, read the state directory (nothing starts); with one, a
/// `PUT /v0/retention` routed to the local Service Host.
pub fn retention(
    runs: Option<u32>,
    calls: Option<u32>,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let view = if runs.is_none() && calls.is_none() {
        let engine = open_read_only_engine()?;
        engine.blocking().retention().map_err(|err| {
            Box::new(AgentStore {
                message: format!("the retention settings could not be read: {err}"),
                ..Default::default()
            }) as Box<dyn std::error::Error>
        })?
    } else {
        let routed = route(
            "PUT",
            "/v0/retention",
            Some(json!({
                "run_retention_days": runs,
                "calls_retention_days": calls,
            })),
        )
        .map_err(|err| match err {
            RoutedError::Call(CallError::Coded { code, message }) => map_run_code(&code, message),
            other => other.into_diagnostic(),
        })?;
        let document = routed.value.unwrap_or(Value::Null);
        hekma_engine::RetentionView {
            settings: serde_json::from_value(document["settings"].clone())?,
            compaction: serde_json::from_value(document["compaction"].clone())?,
        }
    };
    if json {
        let document = RetentionDocument {
            schema_version: RUN_DOCUMENT_SCHEMA_VERSION,
            settings: &view.settings,
            compaction: &view.compaction,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    print!("{}", render_retention_text(&view));
    Ok(())
}

/// The human rendering of the retention settings (plan PR 2.5b): one card.
fn render_retention_text(view: &hekma_engine::RetentionView) -> String {
    let look = ui::Look::stdout();
    let mut out = retention_card(look, view)
        .render(look, ui::display_width())
        .join("\n");
    out.push('\n');
    out
}

/// The card [`render_retention_text`] prints.
fn retention_card(look: ui::Look, view: &hekma_engine::RetentionView) -> ui::card::Card {
    let settings = &view.settings;
    let compaction = &view.compaction;
    let pass = match &compaction.last_pass_at {
        Some(at) => format!(
            "last pass {at}; {} Run(s) compacted and {} file(s) deleted so far",
            compaction.runs_compacted, compaction.segments_dropped
        ),
        // A pass cut short (a shutdown) counts its Runs batch by batch but
        // never notes its end: show the count, never "no pass yet".
        None if compaction.runs_compacted > 0 || compaction.segments_dropped > 0 => format!(
            "no pass has finished yet; {} Run(s) compacted and {} file(s) deleted so far (a \
             pass was cut short; the Service Host runs one when it starts, then daily)",
            compaction.runs_compacted, compaction.segments_dropped
        ),
        None => "no pass yet (the Service Host runs one when it starts, then daily)".to_string(),
    };
    ui::card::Card::new(ui::card::heading(look, "Retention", None)).fields(vec![
        (
            "ENDED RUNS".to_string(),
            format!(
                "kept in full for {} day(s), then reduced to their totals, labels and end cause",
                settings.run_retention_days
            ),
        ),
        (
            "PER-CALL RECORDS".to_string(),
            format!(
                "kept for {} day(s), then their file is deleted whole",
                settings.calls_retention_days
            ),
        ),
        ("COMPACTION".to_string(), pass),
    ])
}

/// The `--json` document for the sweep settings.
#[derive(Serialize)]
struct SweepDocument<'a> {
    schema_version: u32,
    #[serde(flatten)]
    settings: &'a hekma_engine::LeaseSettings,
}

/// `hekma run sweep [--scope S] [--idle-secs N] [--silent-secs N] [--json]`:
/// with no option, read the state directory (nothing starts); with one, a
/// `PATCH /v0/sweep` routed to the local Service Host, whose sweeper reads
/// the stored settings at its next tick.
pub fn sweep(
    scope: Option<String>,
    idle_secs: Option<u64>,
    silent_secs: Option<u64>,
    json: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let changing = scope.is_some() || idle_secs.is_some() || silent_secs.is_some();
    let settings = if !changing {
        let engine = open_read_only_engine()?;
        engine.blocking().lease_settings().map_err(|err| {
            Box::new(AgentStore {
                message: format!("the sweep settings could not be read: {err}"),
                ..Default::default()
            }) as Box<dyn std::error::Error>
        })?
    } else {
        let routed = route(
            "PATCH",
            "/v0/sweep",
            Some(json!({
                "sweep_scope": scope,
                "wire_inactivity_secs": idle_secs,
                "silent_window_secs": silent_secs,
            })),
        )
        .map_err(|err| match err {
            RoutedError::Call(CallError::Coded { code, message }) => map_run_code(&code, message),
            other => other.into_diagnostic(),
        })?;
        serde_json::from_value(routed.value.unwrap_or(Value::Null))?
    };
    if json {
        let document = SweepDocument {
            schema_version: RUN_DOCUMENT_SCHEMA_VERSION,
            settings: &settings,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    print!("{}", render_sweep_text(&settings));
    if changing {
        println!(
            "applies at the next sweep tick (within {} seconds)",
            settings.sweep_interval_secs
        );
    }
    Ok(())
}

/// A window as seconds with its natural unit beside it.
fn window_text(secs: u64) -> String {
    let (unit, size) = if secs.is_multiple_of(86_400) {
        ("day", 86_400)
    } else if secs.is_multiple_of(3_600) {
        ("hour", 3_600)
    } else if secs.is_multiple_of(60) {
        ("minute", 60)
    } else {
        return format!("{secs} s");
    };
    let count = secs / size;
    format!(
        "{secs} s ({count} {unit}{})",
        if count == 1 { "" } else { "s" }
    )
}

/// The human rendering of the sweep settings (plan PR 2.5b): one card.
fn render_sweep_text(settings: &hekma_engine::LeaseSettings) -> String {
    let look = ui::Look::stdout();
    let mut out = sweep_card(look, settings)
        .render(look, ui::display_width())
        .join("\n");
    out.push('\n');
    out
}

/// The card [`render_sweep_text`] prints.
fn sweep_card(look: ui::Look, settings: &hekma_engine::LeaseSettings) -> ui::card::Card {
    let scope = match settings.sweep_scope {
        hekma_engine::SweepScope::Wire => {
            "wire (wire Runs only; Runs opened with `hekma run open` are not swept)"
        }
        hekma_engine::SweepScope::WireAndChildren => {
            "wire-and-children (wire Runs, and opened Runs that hold no Lease)"
        }
    };
    ui::card::Card::new(ui::card::heading(look, "Sweep", None)).fields(vec![
        (
            "IDLE WINDOW".to_string(),
            format!(
                "{}: a Run with no Lease and no traffic for this long is marked silent",
                window_text(settings.wire_inactivity_secs)
            ),
        ),
        (
            "SILENT WINDOW".to_string(),
            format!(
                "{}: a Run silent for this long ends (cause silent-window)",
                window_text(settings.silent_window_secs)
            ),
        ),
        ("SCOPE".to_string(), scope.to_string()),
        (
            "SWEEP INTERVAL".to_string(),
            format!(
                "{} s (the Service Host checks this often)",
                settings.sweep_interval_secs
            ),
        ),
        (
            "LAST CHANGED".to_string(),
            settings
                .updated_at
                .clone()
                .unwrap_or_else(|| "never (these are the defaults)".to_string()),
        ),
    ])
}

/// The Run in a routed write's answer (`{"run": …}`), or the refusal mapped
/// onto the documented exit classes.
fn routed_run(
    routed: Result<super::agent::Routed, RoutedError>,
) -> Result<RunView, Box<dyn std::error::Error>> {
    let routed = match routed {
        Ok(routed) => routed,
        Err(RoutedError::Call(CallError::Coded { code, message })) => {
            return Err(map_run_code(&code, message))
        }
        Err(err) => return Err(err.into_diagnostic()),
    };
    routed
        .value
        .as_ref()
        .and_then(|document| document.get("run"))
        .cloned()
        .and_then(|run: Value| serde_json::from_value(run).ok())
        .ok_or_else(|| {
            AgentIo {
                message: format!(
                    "The local Service Host (pid {}) applied the command but sent no Run in \
                     its answer; check it with: hekma run show <run-id>",
                    routed.host_pid
                ),
                ..Default::default()
            }
            .into()
        })
}

/// Map a Run route's `error.code` onto the exit classes [`map_run_error`]
/// uses in-process (shared by `hekma run` and `hekma label`).
pub(crate) fn map_run_code(code: &str, message: String) -> Box<dyn std::error::Error> {
    match code {
        "run-not-found" => RunNotFound {
            message: format!("{message}. Check the id with `hekma run show <run-id>`."),
            ..Default::default()
        }
        .into(),
        "instance-not-found" => instance_not_found(message),
        // Story 21-3.
        "policy-not-found" => RunNotFound {
            message: format!("{message}. List them with `hekma policy list`."),
            ..Default::default()
        }
        .into(),
        "policy-exists" => RunInvalid { message, ..Default::default() }.into(),
        // Story 23-1: the endpoint bindings.
        "binding-not-found" | "binding-route-not-found" => RunNotFound {
            message: format!("{message}. List them with `hekma binding list`."),
            ..Default::default()
        }
        .into(),
        "binding-invalid" | "binding-exists" | "binding-prefix-taken" | "binding-limit"
        | "binding-legacy-route" => RunInvalid { message, ..Default::default() }.into(),
        // Story 21-3: the default Policy's reserved shape is an Operator
        // refusal (2).
        "policy-default" => RunInvalid { message, ..Default::default() }.into(),
        "nesting-too-deep" | "action-unavailable" | "invalid-request" | "too-many-runs"
        // Story 21-6.
        | "scope-unavailable"
        // Story 22-1.
        | "run-out-of-scope" | "credential-revoked" | "unauthorized" | "too-many-children" => {
            RunInvalid { message, ..Default::default() }.into()
        }
        // The sweep settings (a window out of range, an empty change).
        "invalid-sweep" => RunInvalid { message, ..Default::default() }.into(),
        "no-open-run" | "parent-ended" | "owns-process" | "run-ended" | "label-from-config"
        | "label-not-bound" | "label-bound"
        // Story 21-6.
        | "verb-unavailable" | "raise-forbidden"
        // Story 19-5.
        | "reconciliation-conflict" | "run-compacted" => RunInvalidState { message, ..Default::default() }.into(),
        _ => AgentStore { message, ..Default::default() }.into(),
    }
}

/// No agent has the name (exit `3`, the not-found class).
fn instance_not_found(message: String) -> Box<dyn std::error::Error> {
    AgentNotFound {
        message: format!("{message}. List the agents with: hekma agent list"),
        ..Default::default()
    }
    .into()
}

/// Build the engine request from the flags (no engine needed, so a bad flag
/// is refused before the state directory is opened).
fn open_request(args: &OpenArgs) -> Result<ChildRunRequest, Box<dyn std::error::Error>> {
    // A run id names a Run; anything else names an instance's open Run.
    // Instance names may start with `run-`, so only the two run-id shapes
    // count: `run_` + a ULID, or the legacy `run-<nanos>-<nonce>`.
    let parent = if looks_like_run_id(&args.parent) {
        RunParent::Run(hekma_engine::RunId::from_wire(args.parent.clone()))
    } else {
        RunParent::Instance(args.parent.clone())
    };
    let mut labels = Vec::with_capacity(args.labels.len());
    for raw in &args.labels {
        let Some((key, value)) = raw.split_once('=') else {
            return Err(invalid(format!(
                "--label `{raw}` must be key=value (for example --label team=payments)"
            )));
        };
        labels.push((key.to_string(), value.to_string()));
    }
    let breach_action = args
        .breach_action
        .as_deref()
        .map(str::parse::<BreachAction>)
        .transpose()
        .map_err(|err| invalid(format!("--breach-action: {err}")))?;
    let dollar_per_run_micros = args
        .dollar_cap
        .as_deref()
        .map(hekma_engine::parse_dollars_to_micros)
        .transpose()
        .map_err(|reason| invalid(format!("--dollar-cap: {reason}")))?;
    Ok(ChildRunRequest {
        parent,
        labels,
        limits: RunLimits {
            token_per_run: args.token_budget,
            dollar_per_run_micros,
            breach_action,
            ..RunLimits::default()
        },
        external_id: args.external_id.clone(),
        issue_credentials: args.print_key,
    })
}

/// Whether `raw` has a run id's shape (a ULID id, or a legacy id).
pub(crate) fn looks_like_run_id(raw: &str) -> bool {
    if hekma_engine::RunId::from_wire(raw).is_ulid() {
        return true;
    }
    raw.strip_prefix("run-").is_some_and(|rest| {
        let mut parts = rest.split('-');
        let digits = |part: Option<&str>| {
            part.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        };
        digits(parts.next()) && digits(parts.next()) && parts.next().is_none()
    })
}

fn invalid(message: String) -> Box<dyn std::error::Error> {
    RunInvalid {
        message,
        ..Default::default()
    }
    .into()
}

/// Map a [`RunError`] to the documented exit classes: not found `3`, a
/// request that cannot be honored `2`, a state that forbids it `4`, a store
/// failure `1`.
fn map_run_error(err: RunError) -> Box<dyn std::error::Error> {
    let message = err.to_string();
    run_error_class(&err, message)
}

/// The diagnostic carrying `err`'s exit class with `message`: not found `3`,
/// a request that cannot be honored `2`, a state that forbids it `4`, a
/// store failure `1`. Shared by `hekma run` and `hekma label` (which reports
/// a partial failure under its first failure's class).
pub(crate) fn run_error_class(err: &RunError, message: String) -> Box<dyn std::error::Error> {
    match err {
        RunError::NotFound { .. } => RunNotFound {
            message: format!("{message}. Check the id with `hekma run show <run-id>`."),
            ..Default::default()
        }
        .into(),
        RunError::InstanceNotFound { .. } => instance_not_found(message),
        // Story 21-3: an unknown Policy is not found (3); a taken name is a
        // request that cannot be honored (2).
        RunError::PolicyNotFound { .. } => RunNotFound {
            message: format!("{message}. List them with `hekma policy list`."),
            ..Default::default()
        }
        .into(),
        RunError::PolicyExists { .. } => RunInvalid { message, ..Default::default() }.into(),
        // Story 21-3: the default Policy's reserved shape is a refusal the
        // Operator fixes on the command line (2).
        RunError::PolicyDefault { .. } => RunInvalid { message, ..Default::default() }.into(),
        RunError::NestingTooDeep { .. }
        | RunError::ActionUnavailable { .. }
        | RunError::TooManyRuns { .. }
        // Story 21-5: a listing cursor that is not the codec's form.
        | RunError::InvalidCursor { .. }
        | RunError::Invalid { .. } => RunInvalid { message, ..Default::default() }.into(),
        RunError::NoOpenRun { .. }
        | RunError::ParentEnded { .. }
        | RunError::OwnsProcess { .. }
        | RunError::RunEnded { .. }
        | RunError::LabelFromConfig { .. }
        | RunError::LabelNotBound { .. }
        | RunError::LabelBound { .. }
        // Story 21-6: the Run's depth does not serve the verb yet, and a
        // Caller may only tighten (the Run's state forbids the change).
        | RunError::VerbUnavailable { .. }
        | RunError::RaiseForbidden { .. }
        // Story 19-5: the reference is already stored with other figures.
        | RunError::ReconciliationConflict { .. }
        // A compacted Run can no longer be reconciled.
        | RunError::RunCompacted { .. } => RunInvalidState { message, ..Default::default() }.into(),
        // Story 21-6: a limit scope the Run cannot carry (the request).
        RunError::ScopeUnavailable { .. } => RunInvalid { message, ..Default::default() }.into(),
        // Story 22-1: a credential refusal or the Caller breadth cap is a
        // request that cannot be honored (2); no credential could be issued
        // (the random source failed) is a system failure (1).
        RunError::RunOutOfScope { .. }
        | RunError::CredentialRevoked
        | RunError::CredentialUnknown
        | RunError::TooManyChildren { .. }
        | RunError::TooManyCallerRuns { .. } => RunInvalid { message, ..Default::default() }.into(),
        RunError::CredentialUnavailable { .. } => AgentStore { message, ..Default::default() }.into(),
        RunError::Store(_) => AgentStore { message, ..Default::default() }.into(),
    }
}

fn render(view: &RunView, json: bool, verb: &str) -> Result<(), Box<dyn std::error::Error>> {
    if json {
        let document = RunDocument {
            schema_version: RUN_DOCUMENT_SCHEMA_VERSION,
            run: view,
        };
        println!("{}", serde_json::to_string_pretty(&document)?);
        return Ok(());
    }
    print!("{}", render_text(view, verb));
    Ok(())
}

/// The human rendering (plan PR 2.5a): one label/value card. `run show`
/// heads it with the Run and its state mark (`▸ Run run_X  ● running`); a
/// verb heads it with its `✓` line (`✓ Run run_X opened`) and keeps the
/// STATUS field.
fn render_text(view: &RunView, verb: &str) -> String {
    let look = ui::Look::stdout();
    let mut out = run_card(look, view, verb)
        .render(look, ui::display_width())
        .join("\n");
    out.push('\n');
    out
}

/// The card [`render_text`] prints.
fn run_card(look: ui::Look, view: &RunView, verb: &str) -> ui::card::Card {
    let record = &view.record;
    let heading = if verb.is_empty() {
        ui::card::heading(
            look,
            &format!("Run {}", record.run_id),
            Some(record.status.as_str()),
        )
    } else {
        ui::success_text_on(look, format!("Run {} {verb}", record.run_id))
    };
    let dash = || "—".to_string();
    let mut fields: Vec<(String, String)> = Vec::new();
    let mut row = |label: &str, value: String| fields.push((label.to_string(), value));
    row(
        "CONTROL",
        record.control_depth.display_with_wire(record.wire_path),
    );
    if let Some(custody) = &view.custody {
        row("CUSTODY", crate::cli::ps::custody_cell(Some(custody)));
    }
    // Story 22-4: the bypass detection slice of a Run that owns a process.
    if let Some(bypass) = &view.bypass {
        row("BYPASS", crate::cli::ps::bypass_cell(bypass));
    }
    if !verb.is_empty() {
        row(
            "STATUS",
            ui::status::status_text(look, record.status.as_str()),
        );
    }
    // Story 23-2: the Lease (announced or heartbeated Runs) and the last
    // sign of life, when the Run has them.
    if let Some(lease) = &view.lease_expires_at {
        row("LEASE", format!("until {lease}"));
    }
    if let Some(activity) = &view.last_activity_at {
        row("LAST SEEN", activity.clone());
    }
    // The `going-silent` Anomaly's time: when a silent Run ends unless it
    // shows activity first.
    if let Some(ends) = &view.silent_ends_at {
        row("ENDS", format!("{ends} unless it shows activity first"));
    }
    row(
        "ANOMALIES",
        if record.anomalies.is_empty() {
            dash()
        } else {
            let names = record
                .anomalies
                .iter()
                .map(|a| a.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            look.paint(
                ui::palette::Role::Bad,
                format!("{} {names}", look.glyphs.mark(ui::marks::Mark::Anomaly)),
            )
        },
    );
    row(
        "PARENT",
        record
            .parent_run_id
            .as_ref()
            .map(ToString::to_string)
            .unwrap_or_else(dash),
    );
    row("INSTANCE", record.instance.clone().unwrap_or_else(dash));
    row("LABELS", crate::cli::label::render_labels(&view.labels));
    row("LIMITS", render_limits(&view.limits));
    row("USAGE", usage_cell(view));
    row("CHILDREN", format!("{} open", view.open_children));
    if let Some(cause) = &record.end_cause {
        row("ENDED", cause.clone());
    }
    // Story 19-5: the confirmed figure beside the estimated one.
    if let Some(reconciled) = &view.reconciled {
        row("RECONCILED", reconciled_value(reconciled));
    }
    let dim_dash = |value: String| {
        if value == "—" {
            look.paint(ui::palette::Role::Quiet, look.glyphs.dash())
        } else {
            value
        }
    };
    let fields = fields
        .into_iter()
        .map(|(label, value)| (label, dim_dash(value)))
        .collect();
    ui::card::Card::new(heading).fields(fields)
}

/// The USAGE row: the subtree tokens, then the derived dollars. A Run that
/// resolved no Rate and has no cost shows the honest `—` for the dollars,
/// never a fabricated `$0.00 (estimated)`; a zero beside a resolved Rate is
/// a true one and keeps its label.
fn usage_cell(view: &RunView) -> String {
    let dollars = if view.priced() {
        hekma_engine::render_dollars(view.usage.cost_micros, view.usage.estimate)
    } else {
        "—".to_string()
    };
    format!(
        "{} tokens ({} in / {} out), {dollars}",
        view.usage
            .input_tokens
            .saturating_add(view.usage.output_tokens),
        view.usage.input_tokens,
        view.usage.output_tokens,
    )
}

fn render_limits(limits: &RunLimits) -> String {
    let mut parts = Vec::new();
    if let Some(tokens) = limits.token_per_run {
        parts.push(format!("{tokens} tokens per run"));
    }
    if let Some(cap) = limits.dollar_per_run_micros {
        parts.push(format!(
            "{} per run",
            hekma_engine::render_dollars_bare(cap)
        ));
    }
    if parts.is_empty() {
        return "—".to_string();
    }
    format!("{} ({})", parts.join(", "), limits.action().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card `run show` prints, in plain Unicode at 132 columns, with
    /// each label's padding folded to two spaces so a pin reads
    /// `LABEL  value` whatever the card's label width.
    fn render_text(view: &RunView, verb: &str) -> String {
        let look = ui::testing::plain();
        run_card(look, view, verb)
            .render(look, 132)
            .iter()
            .map(|line| match line.split_once("  ") {
                Some((label, value)) if !label.is_empty() => {
                    format!("{label}  {}", value.trim_start())
                }
                _ => line.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn compacted(cost_micros: Option<i64>, pricing_known: bool) -> hekma_engine::CompactedRun {
        hekma_engine::CompactedRun {
            run_id: "run_OLD".to_string(),
            input_tokens: 120,
            output_tokens: 30,
            cached_tokens: 0,
            cost_micros,
            pricing_known,
            labels: Vec::new(),
            end_cause: String::new(),
            control_depth: "announced".to_string(),
            created_at: "t".to_string(),
            ended_at: "t".to_string(),
            compacted_at: "t".to_string(),
        }
    }

    #[test]
    fn a_compacted_summary_shows_a_dash_when_unpriced_and_says_when_pricing_is_unknown() {
        let usage = |text: &str| {
            text.lines()
                .find(|line| line.trim_start().starts_with("usage"))
                .unwrap()
                .to_string()
        };
        let unpriced = render_compacted_text(&compacted(None, true));
        assert!(usage(&unpriced).ends_with(", —"), "{unpriced}");
        assert!(!unpriced.contains("note"), "{unpriced}");
        // A true zero renders through the one currency module.
        let zero = hekma_engine::render_dollars(
            hekma_engine::Micros(0),
            hekma_engine::EstimateLabel::Estimated,
        );
        let free = render_compacted_text(&compacted(Some(0), true));
        assert!(usage(&free).ends_with(&zero), "{free}");
        assert!(!free.contains("note"), "{free}");
        let unknown = render_compacted_text(&compacted(Some(0), false));
        assert!(usage(&unknown).ends_with(&zero), "{unknown}");
        assert!(unknown.contains("may be an unpriced Run"), "{unknown}");
        // Any summary that does not know its pricing says so, whatever its
        // cost (a pre-31 negative cost stays unknown too).
        let negative = render_compacted_text(&compacted(Some(-5), false));
        assert!(negative.contains("may be an unpriced Run"), "{negative}");
    }

    fn args(parent: &str) -> OpenArgs {
        OpenArgs {
            parent: parent.to_string(),
            labels: vec!["task=review".to_string()],
            token_budget: Some(500),
            dollar_cap: Some("1.50".to_string()),
            breach_action: Some("warn".to_string()),
            external_id: Some("job-1".to_string()),
            print_key: false,
            json: false,
        }
    }

    #[test]
    fn the_parent_flag_names_a_run_or_an_instance() {
        let request = open_request(&args("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T")).unwrap();
        assert!(matches!(request.parent, RunParent::Run(_)));
        let request = open_request(&args("run-1730000000000000000-7")).unwrap();
        assert!(matches!(request.parent, RunParent::Run(_)));
        // An instance may be named like a run id prefix.
        for name in ["run-bot", "run_short", "run-12-ab"] {
            let request = open_request(&args(name)).unwrap();
            assert_eq!(request.parent, RunParent::Instance(name.to_string()));
        }
        let request = open_request(&args("my-agent")).unwrap();
        assert_eq!(request.parent, RunParent::Instance("my-agent".to_string()));
        assert_eq!(request.labels, vec![("task".into(), "review".into())]);
        assert_eq!(request.limits.token_per_run, Some(500));
        assert_eq!(
            request.limits.dollar_per_run_micros,
            Some(hekma_engine::Micros(1_500_000))
        );
        assert_eq!(request.limits.breach_action, Some(BreachAction::Warn));
        assert_eq!(request.external_id.as_deref(), Some("job-1"));
    }

    #[test]
    fn malformed_flags_are_usage_errors() {
        let mut bad = args("a");
        bad.labels = vec!["no-equals".to_string()];
        assert!(open_request(&bad).unwrap_err().is::<RunInvalid>());
        let mut bad = args("a");
        bad.breach_action = Some("explode".to_string());
        assert!(open_request(&bad).unwrap_err().is::<RunInvalid>());
        let mut bad = args("a");
        bad.dollar_cap = Some("-1".to_string());
        assert!(open_request(&bad).unwrap_err().is::<RunInvalid>());
    }

    #[test]
    fn host_codes_map_like_the_engine_errors() {
        assert!(map_run_code("run-not-found", "x".into()).is::<RunNotFound>());
        for code in ["nesting-too-deep", "action-unavailable", "invalid-request"] {
            assert!(map_run_code(code, "x".into()).is::<RunInvalid>(), "{code}");
        }
        for code in ["no-open-run", "parent-ended", "owns-process"] {
            assert!(
                map_run_code(code, "x".into()).is::<RunInvalidState>(),
                "{code}"
            );
        }
        assert!(map_run_code("run-compacted", "x".into()).is::<RunInvalidState>());
        assert!(map_run_code("store", "x".into()).is::<AgentStore>());
        let missing = routed_run(Ok(super::super::agent::Routed {
            value: Some(json!({"schema_version": 1})),
            host_pid: 7,
        }));
        assert!(missing.unwrap_err().is::<AgentIo>());
        let coded = routed_run(Err(RoutedError::Call(CallError::Coded {
            code: "parent-ended".into(),
            message: "ended".into(),
        })));
        assert!(coded.unwrap_err().is::<RunInvalidState>());
    }

    #[test]
    fn an_unknown_agent_code_names_the_listing_and_a_host_failure_keeps_exit_one() {
        let missing = map_run_code("instance-not-found", "no agent `ghost`".into());
        assert!(missing.is::<AgentNotFound>());
        assert!(
            missing.to_string().contains("hekma agent list"),
            "{missing}"
        );
        // A failure that is not a Run code (the host went away) is the host
        // diagnostic, never a Run refusal.
        let gone = routed_run(Err(RoutedError::Call(CallError::Unavailable(
            "the local Service Host stopped answering".into(),
        ))))
        .unwrap_err();
        assert!(gone.is::<crate::error::ServiceHostUnavailable>(), "{gone}");
        assert!(gone.to_string().contains("stopped answering"), "{gone}");
    }

    fn sample_view() -> RunView {
        RunView {
            record: hekma_engine::RunRecord {
                run_id: hekma_engine::RunId::from_wire("run_01JZ6Q9G3S8V2X7K4M1N5P0R2T"),
                control_depth: hekma_engine::ControlDepth::Supervised,
                wire_path: false,
                status: hekma_engine::RunStatus::Active,
                anomalies: Vec::new(),
                parent_run_id: None,
                instance: Some("worker".to_string()),
                process_owner: true,
                end_cause: None,
                created_at: "2026-01-01T00:00:00Z".to_string(),
                updated_at: "2026-01-01T00:00:00Z".to_string(),
                ended_at: None,
            },
            labels: Vec::new(),
            limits: RunLimits::default(),
            policy: None,
            usage: hekma_engine::RunUsage::default(),
            open_children: 0,
            custody: None,
            last_activity_at: None,
            silent_ends_at: None,
            lease_expires_at: None,
            reconciled: None,
            bypass: None,
            dispositions: Vec::new(),
            held_calls: 0,
            oldest_held_at: None,
            last_hold_end: None,
        }
    }

    #[test]
    fn a_silent_run_shows_when_it_ends() {
        let mut view = sample_view();
        view.record.status = hekma_engine::RunStatus::Silent;
        view.record.anomalies = vec![hekma_engine::Anomaly::GoingSilent];
        assert!(!render_text(&view, "").contains("ENDS"));
        view.silent_ends_at = Some("2026-12-01T11:00:00Z".to_string());
        let text = render_text(&view, "");
        assert!(
            text.contains("ENDS  2026-12-01T11:00:00Z unless it shows activity first"),
            "{text}"
        );
        assert!(text.contains("ANOMALIES  ▴ going-silent"), "{text}");
    }

    #[test]
    fn the_sweep_settings_render_their_windows_in_natural_units() {
        assert_eq!(window_text(900), "900 s (15 minutes)");
        assert_eq!(window_text(3_600), "3600 s (1 hour)");
        assert_eq!(window_text(172_800), "172800 s (2 days)");
        assert_eq!(window_text(61), "61 s");
        let mut settings = hekma_engine::LeaseSettings {
            wire_inactivity_secs: 900,
            silent_window_secs: 3_600,
            sweep_scope: hekma_engine::SweepScope::WireAndChildren,
            sweep_interval_secs: 5,
            updated_at: Some("2026-12-01T09:00:00Z".to_string()),
        };
        let look = ui::testing::plain();
        let text = sweep_card(look, &settings).render(look, 132).join("\n");
        assert!(text.starts_with("▸ Sweep"), "{text}");
        assert!(
            text.contains("SCOPE           wire-and-children (wire Runs, and opened Runs"),
            "{text}"
        );
        assert!(
            text.contains("LAST CHANGED    2026-12-01T09:00:00Z"),
            "{text}"
        );
        settings.updated_at = None;
        assert!(sweep_card(look, &settings)
            .render(look, 132)
            .join("\n")
            .contains("LAST CHANGED    never (these are the defaults)"));
    }

    #[test]
    fn the_keys_card_heads_the_count_and_grids_each_credential() {
        let look = ui::testing::plain();
        let none = keys_card(look, "run_A", &[], Some("no key yet"))
            .render(look, 132)
            .join("\n");
        assert_eq!(none, "▸ Run run_A  0 credential(s)\n\nno key yet");
        let key = hekma_engine::CredentialSummary {
            token_id: "tok_1".to_string(),
            class: hekma_engine::TokenClass::RunKey,
            state: hekma_engine::TokenState::Active,
            launch_generation: Some(2),
            issued_by: None,
            issued_at: "2026-12-01T09:00:00Z".to_string(),
            revoked_at: None,
            revoke_cause: None,
        };
        let text = keys_card(look, "run_A", &[key], None)
            .render(look, 132)
            .join("\n");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "▸ Run run_A  1 credential(s)");
        assert!(lines[2].starts_with("TOKEN ID  CLASS"), "{text}");
        assert!(lines[3].starts_with("tok_1"), "{text}");
        assert!(
            lines[3].contains("run-key") || lines[3].contains("active"),
            "{text}"
        );
        assert!(lines[3].contains("2026-12-01T09:00:00Z"), "{text}");
    }

    #[test]
    fn the_retention_card_counts_a_pass_cut_short() {
        let look = ui::testing::plain();
        let mut view = hekma_engine::RetentionView::default();
        view.settings.run_retention_days = 7;
        view.settings.calls_retention_days = 30;
        let text = retention_card(look, &view).render(look, 132).join("\n");
        assert!(text.starts_with("▸ Retention"), "{text}");
        assert!(
            text.contains("ENDED RUNS        kept in full for 7 day(s)"),
            "{text}"
        );
        assert!(text.contains("COMPACTION        no pass yet"), "{text}");
        view.compaction.runs_compacted = 3;
        let text = retention_card(look, &view).render(look, 132).join("\n");
        assert!(
            text.contains("no pass has finished yet; 3 Run(s)"),
            "{text}"
        );
        view.compaction.last_pass_at = Some("2026-12-01T09:00:00Z".to_string());
        let text = retention_card(look, &view).render(look, 132).join("\n");
        assert!(
            text.contains("last pass 2026-12-01T09:00:00Z; 3 Run(s) compacted"),
            "{text}"
        );
    }

    #[test]
    fn a_verb_heads_the_run_card_with_its_check_line_and_keeps_status() {
        let look = ui::testing::plain();
        let text = run_card(look, &sample_view(), "opened")
            .render(look, 132)
            .join("\n");
        assert!(text.starts_with("✓ Run run_"), "{text}");
        assert!(text.lines().next().unwrap().ends_with(" opened"), "{text}");
        assert!(text.contains("STATUS"), "{text}");
    }

    #[test]
    fn a_run_with_anomalies_and_a_dollar_cap_shows_both() {
        let mut view = sample_view();
        view.record.anomalies = vec![
            hekma_engine::Anomaly::Breach,
            hekma_engine::Anomaly::DepthFallback,
        ];
        view.limits = RunLimits {
            token_per_run: Some(500),
            dollar_per_run_micros: Some(hekma_engine::Micros(1_500_000)),
            breach_action: Some(BreachAction::Warn),
            ..Default::default()
        };
        let text = render_text(&view, "opened");
        assert!(
            text.contains("ANOMALIES  ▴ breach, depth-fallback"),
            "{text}"
        );
        assert!(
            text.contains("LIMITS  500 tokens per run, $1.50 per run (warn)"),
            "{text}"
        );
        // A dollar cap alone still names the action, its figure rendered by
        // the one currency module.
        let cap = hekma_engine::Micros(250_000);
        assert_eq!(
            render_limits(&RunLimits {
                token_per_run: None,
                dollar_per_run_micros: Some(cap),
                breach_action: None,
                ..Default::default()
            }),
            format!("{} per run (warn)", hekma_engine::render_dollars_bare(cap))
        );
        // No anomaly is the dash.
        let calm = render_text(&sample_view(), "");
        assert!(calm.contains("ANOMALIES  —"), "{calm}");
    }

    #[test]
    fn run_errors_map_to_the_documented_exit_classes() {
        let not_found = map_run_error(RunError::NotFound {
            run_id: "run_X".into(),
        });
        assert!(not_found.is::<RunNotFound>());
        let invalid = map_run_error(RunError::NestingTooDeep {
            parent: "p".into(),
            depth: 9,
            max: 8,
        });
        assert!(invalid.is::<RunInvalid>());
        let state = map_run_error(RunError::ParentEnded { run_id: "p".into() });
        assert!(state.is::<RunInvalidState>());
        let store = map_run_error(RunError::Store(hekma_engine::ports::StoreError::Backend(
            "x".into(),
        )));
        assert!(store.is::<AgentStore>());
    }

    #[test]
    fn run_show_renders_a_lease_and_the_last_sign_of_life_only_when_present() {
        // Story 23-2: an announced Run shows its Lease and last activity; a
        // Run without either shows neither line.
        let view = |lease: bool| -> RunView {
            let mut doc = serde_json::json!({
                "run_id": "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
                "control_depth": "observed",
                "wire_path": false,
                "status": "silent",
                "anomalies": [],
                "process_owner": false,
                "created_at": "2026-11-13T00:00:00Z",
                "updated_at": "2026-11-13T00:00:00Z",
                "labels": [],
                "limits": {},
                "usage": {"input_tokens": 0, "output_tokens": 0, "cost_micros": 0,
                          "estimate": "estimated"},
                "open_children": 0,
            });
            if lease {
                doc["lease_expires_at"] = "2026-11-13T00:01:00Z".into();
                doc["last_activity_at"] = "2026-11-13T00:00:00Z".into();
            }
            serde_json::from_value(doc).unwrap()
        };
        let text = render_text(&view(true), "");
        assert!(text.contains("LEASE  until 2026-11-13T00:01:00Z"), "{text}");
        assert!(text.contains("LAST SEEN  2026-11-13T00:00:00Z"), "{text}");
        assert!(text.starts_with("▸ Run run_"), "{text}");
        assert!(text.lines().next().unwrap().ends_with("silent"), "{text}");
        assert!(
            !text.contains("STATUS"),
            "show carries the state in its heading: {text}"
        );
        let text = render_text(&view(false), "");
        assert!(
            !text.contains("LEASE") && !text.contains("LAST SEEN"),
            "{text}"
        );
    }

    #[test]
    fn run_show_prints_an_honest_dash_for_the_cost_of_a_run_with_no_rate() {
        // No Rate resolved and nothing priced: the dollars are absent, not a
        // `$0.00 (estimated)` that reads as a measured zero.
        let mut view = sample_view();
        let text = render_text(&view, "");
        assert!(text.contains("USAGE  0 tokens (0 in / 0 out), —"), "{text}");
        assert!(!text.contains("$0.00"), "{text}");
        // Tokens with no price still show their count and the dash.
        view.usage.input_tokens = 120;
        view.usage.output_tokens = 30;
        let text = render_text(&view, "");
        assert!(
            text.contains("USAGE  150 tokens (120 in / 30 out), —"),
            "{text}"
        );
        // A priced Run keeps its labelled figure.
        view.usage.cost_micros = hekma_engine::Micros(300_000);
        let text = render_text(&view, "");
        assert!(
            text.contains("150 tokens (120 in / 30 out), $0.30 (estimated)"),
            "{text}"
        );
        // A zero beside a resolved Rate is a true zero and stays labelled.
        let mut view = sample_view();
        view.policy = Some(hekma_engine::PolicyResolution {
            tokens: hekma_engine::TokenBudget::none(),
            dollars: hekma_engine::CostCap::none(),
            action: BreachAction::Warn,
            effective_action: BreachAction::Warn,
            scent_check: hekma_engine::ScentCheckMode::Off,
            rate: Some(hekma_engine::Rate {
                input_micros_per_1m: 2_000_000,
                output_micros_per_1m: 8_000_000,
                cached_micros_per_1m: None,
            }),
            sources: hekma_engine::LimitSources {
                tokens_per_run: hekma_engine::LimitSource::Unset,
                tokens_cumulative: hekma_engine::LimitSource::Unset,
                dollars_per_run: hekma_engine::LimitSource::Unset,
                dollars_cumulative: hekma_engine::LimitSource::Unset,
                breach_action: hekma_engine::LimitSource::Default,
                scent_check: hekma_engine::LimitSource::Default,
                rate: hekma_engine::LimitSource::Default,
            },
            fallback: None,
            unpriced: None,
            fail_closed: None,
        });
        let text = render_text(&view, "");
        assert!(
            text.contains("USAGE  0 tokens (0 in / 0 out), $0.00 (estimated)"),
            "{text}"
        );
    }

    #[test]
    fn run_show_always_prints_its_labels_row_with_a_dash_for_a_run_with_none() {
        let view = sample_view();
        assert!(view.labels.is_empty());
        let text = render_text(&view, "");
        assert!(text.contains("LABELS  —"), "{text}");
    }

    #[test]
    fn run_show_renders_the_bypass_slice_of_a_process_owning_run() {
        let doc = serde_json::json!({
            "run_id": "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T",
            "control_depth": "supervised",
            "wire_path": true,
            "status": "active",
            "anomalies": ["bypass"],
            "process_owner": true,
            "created_at": "2026-11-13T00:00:00Z",
            "updated_at": "2026-11-13T00:00:00Z",
            "labels": [],
            "limits": {},
            "usage": {"input_tokens": 0, "output_tokens": 0, "cost_micros": 0,
                      "estimate": "estimated"},
            "open_children": 0,
            "bypass": {"detection": "active", "hosts": ["api.x.com"]},
        });
        let view: RunView = serde_json::from_value(doc).unwrap();
        let text = render_text(&view, "");
        assert!(
            text.contains("BYPASS  active · reached api.x.com"),
            "{text}"
        );
        assert!(text.contains("ANOMALIES  ▴ bypass"), "{text}");
    }

    fn reconcile_args(source: &str, note: Option<&str>) -> ReconcileArgs {
        ReconcileArgs {
            run_id: "run_R".to_string(),
            input: 1000,
            output: 200,
            cached: None,
            dollars: None,
            source: source.to_string(),
            reference: None,
            note: note.map(str::to_string),
            json: false,
        }
    }

    #[test]
    fn the_automatic_reference_covers_every_field_a_replay_compares() {
        // The default source and no note keep the form earlier releases built.
        assert_eq!(
            automatic_reference(&reconcile_args("host", None), Some(10_000)),
            "cli-1000-200-x-10000"
        );
        let base = automatic_reference(&reconcile_args("provider", None), Some(10_000));
        let noted = automatic_reference(&reconcile_args("provider", Some("Nov")), Some(10_000));
        let other_note =
            automatic_reference(&reconcile_args("provider", Some("Dec")), Some(10_000));
        let empty_note = automatic_reference(&reconcile_args("provider", Some("")), Some(10_000));
        let host_noted = automatic_reference(&reconcile_args("host", Some("Nov")), Some(10_000));
        let all = [&base, &noted, &other_note, &empty_note, &host_noted];
        for (i, a) in all.iter().enumerate() {
            assert!(a.starts_with("cli-1000-200-x-10000-"), "{a}");
            assert!(a.len() <= hekma_engine::RECONCILE_REFERENCE_MAX, "{a}");
            for b in &all[i + 1..] {
                assert_ne!(a, b, "two different submissions share a reference");
            }
        }
        // The same fields always name the same submission.
        assert_eq!(
            noted,
            automatic_reference(&reconcile_args("provider", Some("Nov")), Some(10_000))
        );
        // A source with a note ending the way another begins cannot collide.
        assert_ne!(
            automatic_reference(&reconcile_args("provider", Some("a")), None),
            automatic_reference(&reconcile_args("provide", Some("ra")), None)
        );
    }
}
