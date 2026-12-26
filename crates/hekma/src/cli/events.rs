//! `hekma events [--selector S] [--kinds K,…] [--since SEQ] [--json]` (plan
//! 3.2): a plain live tail of the running Service Host's `GET /v0/events`
//! stream, one line per event, or NDJSON with `--json`.
//!
//! * **Never starts a host.** It finds the state root's host through
//!   `control.json` ([`HostClient::find`]); with none running it exits `1`
//!   (the host-unavailable class) and says how to start one.
//! * **`--since <seq>`** resumes after that outbox position (sent as
//!   `Last-Event-ID`): the host replays what came after it, then goes live.
//!   A position the outbox no longer holds (`409 cursor-below-retention`) or
//!   one past its tail (`409 cursor-past-tail`) exits `2`, as an invalid
//!   cursor does on `hekma ps`.
//! * **NDJSON** (`--json`): one `{"schema_version":1,"seq":N,"event":{…}}`
//!   line per frame, `event` being the engine's own kind-tagged JSON exactly
//!   as the host sent it. The host's own markers ride the same records with
//!   `"seq": null`: `{"kind":"lagged","skipped":N}` (this stream fell behind
//!   and the host skipped N events), `{"kind":"filter-error","detail":…}`
//!   (a Selector read failed and one event was dropped) and
//!   `{"kind":"replay-error","detail":…}` (the `--since` replay could not
//!   continue; the command then exits `2`).
//! * **The end.** When the host shuts down it closes the stream, and the
//!   command exits `0` after a stderr note. A stream that sends nothing for
//!   45 s, not even the host's 15 s keep-alive, is a lost connection and ends
//!   the same way. An open stream keeps an
//!   auto-started host alive for at most 8 hours (since 0.13.0).
//! * **`--kinds`** asks the host to filter (`?kinds=`, since 0.13.0). An
//!   older host does not list `events-kinds` in its features and would send
//!   every kind, so the command filters what it prints itself and says so.

use std::io::{BufReader, Write};

use serde::Serialize;
use serde_json::Value;

use super::agent::state_root;
use super::host_client::{segment, CallError, HostClient};
use super::sse::{SseItem, Timed, TimedReader, SILENCE_LIMIT};
use crate::error::RunInvalid;
use crate::ui;
use crate::ui::palette::Role;
use crate::ui::Look;

/// The NDJSON record's schema version (frozen: D12).
pub(crate) const EVENTS_RECORD_SCHEMA_VERSION: u32 = 1;

/// The host's own frame kinds: a gap, a dropped event, a failed replay.
const MARKER_KINDS: [&str; 3] = ["lagged", "filter-error", "replay-error"];

/// The flags of `hekma events`.
#[derive(Clone, Debug, Default)]
pub struct EventsArgs {
    pub selector: Option<String>,
    pub kinds: Option<String>,
    pub since: Option<u64>,
    pub json: bool,
    pub no_reconnect: bool,
}

/// `hekma events`.
pub fn run(args: EventsArgs) -> Result<(), Box<dyn std::error::Error>> {
    // The flags are checked before the host is looked for (the read
    // discipline: a bad flag is refused first).
    let selector = args
        .selector
        .as_deref()
        .map(|raw| {
            raw.parse::<hekma_engine::Selector>()
                .map(|selector| selector.to_string())
                .map_err(|err| invalid(format!("--selector: {err}")))
        })
        .transpose()?;
    let kinds = args.kinds.as_deref().map(parse_kinds).transpose()?;
    let root = state_root()?;
    let mut host = HostClient::find(&root).ok_or_else(|| {
        CallError::host_diagnostic(
            format!(
                "no Service Host serves the state root {}; `hekma events` never starts one. \
                 Start one with: hekma serve (an agent command also starts one)",
                root.display()
            ),
            false,
        )
    })?;
    host.note_version_skew();
    let mut last_seq = args.since;
    let mut attempt: u32 = 0;
    let mut reconnect_deadline: Option<std::time::Instant> = None;
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    loop {
        let host_filters_kinds = kinds.is_none() || host_has_feature(&host, "events-kinds");
        if attempt == 0 && !host_filters_kinds {
            ui::note(format!(
                "the Service Host (hekma {}) does not filter by kind, so every event is read and \
                 only the --kinds ones are printed",
                host.hekma_version()
            ));
        }
        let path = stream_path(selector.as_deref(), kinds.as_deref(), host_filters_kinds);
        let body = match host.open_stream(&path, last_seq) {
            Ok(body) => {
                if attempt > 0 {
                    ui::note("reconnected to the Service Host event stream");
                }
                attempt = 0;
                body
            }
            Err(err) => {
                // On first connect or explicit `--no-reconnect` or typed cursor
                // refusal, surface the error directly.
                if attempt == 0 || args.no_reconnect || matches!(err, CallError::Coded { .. }) {
                    return Err(stream_refusal(err, last_seq));
                }
                let deadline = *reconnect_deadline.get_or_insert_with(|| {
                    std::time::Instant::now() + std::time::Duration::from_secs(15)
                });
                if !try_reconnect_until(&root, &mut host, &mut attempt, deadline) {
                    ui::note("the Service Host closed the event stream (it has stopped)");
                    return Ok(());
                }
                continue;
            }
        };
        let mut reader = TimedReader::spawn(BufReader::new(body), SILENCE_LIMIT);
        let disconnect_reason: Option<String> = loop {
            let item = match reader.next() {
                Timed::Item(item) => item,
                Timed::End => break None,
                // A reset or a dropped connection: the host went away or restarted.
                Timed::Broken(err) => break Some(format!("the event stream broke off: {err}")),
                // Not even a keep-alive: a half-open connection, read as a
                // host that went away.
                Timed::Silent(limit) => break Some(silent_note(limit)),
            };
            let SseItem::Frame(frame) = item else {
                continue;
            };
            if let Some(id_str) = frame.id.as_deref() {
                if let Ok(seq) = id_str.parse::<u64>() {
                    last_seq = Some(seq);
                }
            }
            let record = Record::parse(frame.id.as_deref(), &frame.data);
            if !record.is_marker() && !kinds_pass(kinds.as_deref(), record.kind()) {
                continue;
            }
            let line = if args.json {
                record.ndjson()
            } else {
                record.human()
            };
            if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
                // The reader went away (a closed pipe): nothing more to say.
                return Ok(());
            }
            if record.kind() == "replay-error" {
                return Err(invalid(format!(
                    "the replay after --since {} could not continue: {}; the outbox no longer \
                     holds those events. Start again without --since, or read the durable record \
                     with GET /v0/export",
                    last_seq.unwrap_or_default(),
                    record.detail()
                )));
            }
        };

        if args.no_reconnect {
            match disconnect_reason {
                Some(note) => ui::note(note),
                None => ui::note("the Service Host closed the event stream (it has stopped)"),
            }
            return Ok(());
        }

        let clean_eof = disconnect_reason.is_none();
        if let Some(note) = &disconnect_reason {
            ui::note(format!("{note}; attempting to reconnect ..."));
        }
        let budget = if clean_eof {
            std::time::Duration::from_millis(1_250)
        } else {
            std::time::Duration::from_secs(15)
        };
        let deadline = std::time::Instant::now() + budget;
        reconnect_deadline = Some(deadline);
        if !try_reconnect_until(&root, &mut host, &mut attempt, deadline) {
            if clean_eof {
                ui::note("the Service Host closed the event stream (it has stopped)");
            }
            return Ok(());
        }
    }
}

/// Attempt to re-discover a live Service Host with exponential backoff
/// (`250ms` → `5s`) until `deadline` expires. Shared across consecutive
/// stream-open retries so a broken host cannot spin indefinitely.
fn try_reconnect_until(
    root: &std::path::Path,
    host: &mut HostClient,
    attempt: &mut u32,
    deadline: std::time::Instant,
) -> bool {
    loop {
        let shift = (*attempt).min(5);
        let delay = std::time::Duration::from_millis((250u64 << shift).min(5_000));
        let now = std::time::Instant::now();
        if now >= deadline {
            return false;
        }
        std::thread::sleep(delay.min(deadline.saturating_duration_since(now)));
        *attempt = attempt.saturating_add(1);
        if let Some(found) = HostClient::find(root) {
            *host = found;
            return true;
        }
    }
}

/// The note for a stream that went silent: the host sends a keep-alive
/// every 15 s, so silence this long means the connection is gone.
fn silent_note(limit: std::time::Duration) -> String {
    format!(
        "the event stream sent nothing for {} s, not even the host's keep-alive (every {} s), \
         so the host is treated as gone; run the command again to reconnect",
        limit.as_secs(),
        hekma_host::SSE_KEEP_ALIVE.as_secs()
    )
}

/// `--kinds a,b`: each word one of the engine's event kinds.
fn parse_kinds(raw: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut kinds = Vec::new();
    for word in raw
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
    {
        if !hekma_engine::ENGINE_EVENT_KINDS.contains(&word) {
            return Err(invalid(format!(
                "--kinds: `{word}` is not an event kind; use any of {}",
                hekma_engine::ENGINE_EVENT_KINDS.join(", ")
            )));
        }
        if !kinds.iter().any(|kind| kind == word) {
            kinds.push(word.to_string());
        }
    }
    if kinds.is_empty() {
        return Err(invalid(format!(
            "--kinds: name at least one event kind ({})",
            hekma_engine::ENGINE_EVENT_KINDS.join(", ")
        )));
    }
    Ok(kinds)
}

/// Whether `GET /v0/version`'s `features` lists `feature` (an older host has
/// no list, so none).
pub(crate) fn host_has_feature(host: &HostClient, feature: &str) -> bool {
    host.call("GET", "/v0/version", None)
        .ok()
        .flatten()
        .is_some_and(|version| features_list(&version, feature))
}

/// Whether a version document's `features` lists `feature`.
fn features_list(version: &Value, feature: &str) -> bool {
    version["features"]
        .as_array()
        .is_some_and(|features| features.iter().any(|f| f.as_str() == Some(feature)))
}

/// The stream's path with its query.
fn stream_path(selector: Option<&str>, kinds: Option<&[String]>, send_kinds: bool) -> String {
    let mut query = Vec::new();
    if let Some(selector) = selector {
        query.push(format!("selector={}", segment(selector)));
    }
    if let (Some(kinds), true) = (kinds, send_kinds) {
        query.push(format!("kinds={}", segment(&kinds.join(","))));
    }
    if query.is_empty() {
        "/v0/events".to_string()
    } else {
        format!("/v0/events?{}", query.join("&"))
    }
}

/// Whether the kinds filter passes `kind` (always, without one).
fn kinds_pass(kinds: Option<&[String]>, kind: &str) -> bool {
    kinds.is_none_or(|kinds| kinds.iter().any(|k| k == kind))
}

/// A refused stream's diagnostic: a cursor the outbox cannot resume from,
/// or a filter the host refuses, is a usage error (exit `2`); anything else
/// is the host-unavailable class (exit `1`).
fn stream_refusal(err: CallError, since: Option<u64>) -> Box<dyn std::error::Error> {
    match err {
        // The host's own wording for the two cursor refusals is the export
        // journal's (it speaks of rotation either way), so these say it in
        // the stream's terms.
        CallError::Coded { code, message } => match code.as_str() {
            "cursor-below-retention" => invalid(format!(
                "--since {}: the outbox no longer holds the events after it (they have aged \
                 out); start again without --since to follow from now",
                since.unwrap_or_default()
            )),
            "cursor-past-tail" => invalid(format!(
                "--since {}: no event has that position yet (the newest event's seq is lower); \
                 start again without --since to follow from now",
                since.unwrap_or_default()
            )),
            "invalid-cursor" | "invalid-selector" | "invalid-kinds" => invalid(message),
            _ => CallError::host_diagnostic(message, true),
        },
        CallError::Refused(message) => CallError::host_diagnostic(message, true),
        CallError::Unavailable(message) | CallError::NotSent(message) => {
            CallError::host_diagnostic(message, false)
        }
        // An engine family the host decoded keeps its own diagnostic and
        // exit class.
        other => super::agent::RoutedError::Call(other).into_diagnostic(),
    }
}

fn invalid(message: String) -> Box<dyn std::error::Error> {
    RunInvalid {
        message,
        ..Default::default()
    }
    .into()
}

/// One frame, read.
struct Record {
    /// The outbox position (`None` on the host's markers).
    seq: Option<u64>,
    /// The frame's JSON (a non-JSON frame is carried as a string).
    event: Value,
    /// The frame's data as sent, when it is one line of JSON (the NDJSON
    /// record carries it verbatim).
    verbatim: Option<String>,
}

/// The NDJSON record, built when the frame cannot be carried verbatim.
#[derive(Serialize)]
struct NdjsonRecord<'a> {
    schema_version: u32,
    seq: Option<u64>,
    event: &'a Value,
}

impl Record {
    fn parse(id: Option<&str>, data: &str) -> Self {
        let parsed = serde_json::from_str::<Value>(data);
        let verbatim = (parsed.is_ok() && !data.contains('\n')).then(|| data.to_string());
        Self {
            seq: id.and_then(|id| id.trim().parse().ok()),
            event: parsed.unwrap_or_else(|_| Value::String(data.to_string())),
            verbatim,
        }
    }

    fn kind(&self) -> &str {
        self.event["kind"].as_str().unwrap_or("")
    }

    fn is_marker(&self) -> bool {
        MARKER_KINDS.contains(&self.kind())
    }

    fn detail(&self) -> String {
        self.event["detail"].as_str().unwrap_or("").to_string()
    }

    /// `{"schema_version":1,"seq":N|null,"event":{…}}`.
    fn ndjson(&self) -> String {
        let seq = self
            .seq
            .map_or_else(|| "null".to_string(), |seq| seq.to_string());
        match &self.verbatim {
            Some(data) => format!(
                "{{\"schema_version\":{EVENTS_RECORD_SCHEMA_VERSION},\"seq\":{seq},\"event\":{data}}}"
            ),
            None => serde_json::to_string(&NdjsonRecord {
                schema_version: EVENTS_RECORD_SCHEMA_VERSION,
                seq: self.seq,
                event: &self.event,
            })
            .unwrap_or_default(),
        }
    }

    /// `14:02:05Z  usage_update    research-a  in 1200 / out 300`, or a
    /// marker's `!` line.
    fn human(&self) -> String {
        let event = &self.event;
        match self.kind() {
            "lagged" => format!(
                "{} lagged: this stream fell behind and the host skipped {} event{}",
                paint(Role::Warn, "!"),
                event["skipped"].as_u64().unwrap_or(0),
                if event["skipped"].as_u64() == Some(1) {
                    ""
                } else {
                    "s"
                }
            ),
            "filter-error" => format!(
                "{} filter-error: one event was dropped because its labels could not be read: {}",
                paint(Role::Warn, "!"),
                self.detail()
            ),
            "replay-error" => format!("{} replay-error: {}", paint(Role::Bad, "✗"), self.detail()),
            kind => {
                let detail = detail_of(kind, event);
                // The kind before the subject: the kinds are few and short,
                // so the time and kind columns line up while a subject (an
                // agent's name or a whole run id) takes the width it needs.
                let line = format!(
                    "{}  {:<14}  {}{}",
                    paint(Role::Quiet, time_of(event)),
                    if kind.is_empty() { "-" } else { kind },
                    subject_of(event),
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!("  {detail}")
                    }
                );
                line.trim_end().to_string()
            }
        }
    }
}

/// The event's time of day, in UTC (`14:02:05Z`), or `--:--:--Z`.
pub(crate) fn time_of(event: &Value) -> String {
    let at = event["at"]
        .as_str()
        .or_else(|| event["occurred_at"].as_str())
        .or_else(|| event["event"]["occurred_at"].as_str())
        .unwrap_or("");
    match at.get(11..19) {
        Some(time) if at.as_bytes().get(10) == Some(&b'T') => format!("{time}Z"),
        _ => "--:--:--Z".to_string(),
    }
}

/// What the event is about: its agent, else its Run, else what it names
/// (the metering proxy, for a proxy setting).
pub(crate) fn subject_of(event: &Value) -> String {
    if event["kind"] == "proxy_setting" {
        return "proxy".to_string();
    }
    for key in ["instance", "run_id", "name", "binding"] {
        if let Some(subject) = event[key].as_str() {
            return subject.to_string();
        }
    }
    event["event"]["run_id"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| "-".to_string())
}

/// The few words that say what happened, by kind, with each state word in
/// its colour.
fn detail_of(kind: &str, event: &Value) -> String {
    detail_with(kind, event, ui::status::state_word)
}

/// [`detail_of`] with the state words drawn by `word` (`hekma top` draws
/// its own colour, so it passes them through plain).
pub(crate) fn detail_with(kind: &str, event: &Value, word: impl Fn(&str) -> String) -> String {
    let text = |key: &str| event[key].as_str().unwrap_or("").to_string();
    match kind {
        "transition" => format!("{} → {}", text("prior_state"), word(&text("new_state"))),
        "budget_breach" => format!(
            "{} {} · {}",
            text("dimension"),
            text("scope"),
            text("action")
        ),
        "usage_update" => {
            let usage = &event["event"];
            format!(
                "in {} / out {}",
                usage["input_tokens"].as_u64().unwrap_or(0),
                usage["output_tokens"].as_u64().unwrap_or(0)
            )
        }
        "run" => match event["prior_status"].as_str() {
            Some(prior) => format!("{} · {prior} → {}", text("change"), word(&text("status"))),
            None => format!("{} · {}", text("change"), word(&text("status"))),
        },
        "proxy_setting" => format!("{} {}", text("setting"), text("value")),
        _ => text("change"),
    }
}

/// `text` in `role`'s colour on stdout (plain with colour off).
fn paint(role: Role, text: impl std::fmt::Display) -> String {
    Look::stdout().paint(role, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> String {
        console::strip_ansi_codes(text).into_owned()
    }

    #[test]
    fn a_silent_stream_says_how_long_and_why() {
        let note = silent_note(std::time::Duration::from_secs(45));
        assert!(note.contains("nothing for 45 s"), "{note}");
        assert!(note.contains("keep-alive (every 15 s)"), "{note}");
        assert!(note.contains("run the command again"), "{note}");
    }

    #[test]
    fn kinds_parse_against_the_engine_vocabulary_without_repeats() {
        assert_eq!(
            parse_kinds("run, transition,run").unwrap(),
            vec!["run".to_string(), "transition".to_string()]
        );
        let err = parse_kinds("run,nope").unwrap_err();
        assert!(
            err.to_string().contains("`nope` is not an event kind"),
            "{err}"
        );
        assert_eq!(
            crate::exit_code::classify(err.as_ref()),
            crate::exit_code::ExitCode::Usage
        );
        assert!(parse_kinds(" , ").is_err());
    }

    #[test]
    fn the_stream_path_carries_the_filters_it_is_given() {
        assert_eq!(stream_path(None, None, true), "/v0/events");
        let kinds = vec!["run".to_string(), "transition".to_string()];
        assert_eq!(
            stream_path(Some("env=prod"), Some(&kinds), true),
            "/v0/events?selector=env%3Dprod&kinds=run%2Ctransition"
        );
        // An older host gets no kinds (it would ignore them anyway).
        assert_eq!(stream_path(None, Some(&kinds), false), "/v0/events");
        assert!(kinds_pass(Some(&kinds), "run"));
        assert!(!kinds_pass(Some(&kinds), "usage_update"));
        assert!(kinds_pass(None, "usage_update"));
    }

    #[test]
    fn features_are_read_from_the_version_document() {
        let version = serde_json::json!({"features": ["events-kinds", "sse-holds-host"]});
        assert!(features_list(&version, "events-kinds"));
        assert!(!features_list(&version, "runs-resolve"));
        assert!(!features_list(&serde_json::json!({}), "events-kinds"));
    }

    #[test]
    fn an_event_is_carried_verbatim_with_its_seq() {
        let data = r#"{"kind":"usage_update","schema_version":1,"event":{"run_id":"run_x","input_tokens":1200,"output_tokens":300,"occurred_at":"2026-12-12T23:12:32.453261Z"}}"#;
        let record = Record::parse(Some("8"), data);
        assert_eq!(
            record.ndjson(),
            format!(r#"{{"schema_version":1,"seq":8,"event":{data}}}"#)
        );
        let line: Value = serde_json::from_str(&record.ndjson()).unwrap();
        assert_eq!(line["event"]["kind"], "usage_update");
        assert_eq!(
            plain(&record.human()),
            "23:12:32Z  usage_update    run_x  in 1200 / out 300"
        );
    }

    #[test]
    fn markers_are_records_with_a_null_seq() {
        let lagged = Record::parse(None, r#"{"kind":"lagged","skipped":3}"#);
        assert!(lagged.is_marker());
        assert_eq!(
            lagged.ndjson(),
            r#"{"schema_version":1,"seq":null,"event":{"kind":"lagged","skipped":3}}"#
        );
        assert_eq!(
            plain(&lagged.human()),
            "! lagged: this stream fell behind and the host skipped 3 events"
        );
        let one = Record::parse(None, r#"{"kind":"lagged","skipped":1}"#);
        assert!(plain(&one.human()).ends_with("skipped 1 event"));
        let filter = Record::parse(None, r#"{"kind":"filter-error","detail":"db busy"}"#);
        assert!(filter.is_marker());
        assert!(plain(&filter.human()).ends_with("could not be read: db busy"));
        let replay = Record::parse(None, r#"{"kind":"replay-error","detail":"floor moved"}"#);
        assert_eq!(replay.detail(), "floor moved");
        assert_eq!(plain(&replay.human()), "✗ replay-error: floor moved");
    }

    #[test]
    fn a_frame_that_is_not_one_line_of_json_is_still_one_record() {
        let multi = Record::parse(Some("2"), "{\"kind\":\"run\",\n\"run_id\":\"r\"}");
        let line: Value = serde_json::from_str(&multi.ndjson()).unwrap();
        assert_eq!(line["seq"], 2);
        assert_eq!(line["event"]["run_id"], "r");
        let garbage = Record::parse(Some("nope"), "not json");
        let line: Value = serde_json::from_str(&garbage.ndjson()).unwrap();
        assert_eq!(line["seq"], Value::Null);
        assert_eq!(line["event"], "not json");
        assert_eq!(plain(&garbage.human()), "--:--:--Z  -               -");
    }

    #[test]
    fn each_kind_says_what_happened() {
        let human = |json: Value| plain(&Record::parse(Some("1"), &json.to_string()).human());
        assert_eq!(
            human(serde_json::json!({
                "kind": "transition", "instance": "docs-writer", "prior_state": "running",
                "new_state": "paused", "at": "2026-12-12T13:52:10Z"
            })),
            "13:52:10Z  transition      docs-writer  running → paused"
        );
        assert_eq!(
            human(serde_json::json!({
                "kind": "budget_breach", "run_id": "run_r", "instance": "research-a",
                "dimension": "tokens", "scope": "per-run", "action": "warn",
                "at": "2026-12-12T13:58:41Z"
            })),
            "13:58:41Z  budget_breach   research-a  tokens per-run · warn"
        );
        assert_eq!(
            human(serde_json::json!({
                "kind": "run", "run_id": "run_01", "change": "status-changed",
                "prior_status": "active", "status": "held", "at": "2026-12-12T13:41:10Z"
            })),
            "13:41:10Z  run             run_01  status-changed · active → held"
        );
        assert_eq!(
            human(serde_json::json!({
                "kind": "run", "run_id": "run_01", "change": "created", "status": "active",
                "at": "2026-12-12T13:41:10Z"
            })),
            "13:41:10Z  run             run_01  created · active"
        );
        assert_eq!(
            human(serde_json::json!({
                "kind": "proxy_setting", "setting": "identity-headers", "value": "off",
                "at": "2026-12-12T13:41:10Z"
            })),
            "13:41:10Z  proxy_setting   proxy  identity-headers off"
        );
        assert_eq!(
            human(serde_json::json!({
                "kind": "policy", "name": "fleet-prod", "change": "created",
                "at": "2026-12-12T13:41:10Z"
            })),
            "13:41:10Z  policy          fleet-prod  created"
        );
    }

    #[test]
    fn a_refused_stream_maps_onto_the_exit_classes() {
        use crate::exit_code::{classify, ExitCode};
        let coded = |code: &str| CallError::Coded {
            code: code.to_string(),
            message: "m".to_string(),
        };
        let below = stream_refusal(coded("cursor-below-retention"), Some(3));
        assert_eq!(classify(below.as_ref()), ExitCode::Usage);
        assert!(below
            .to_string()
            .contains("--since 3: the outbox no longer holds"));
        let past = stream_refusal(coded("cursor-past-tail"), Some(99));
        assert_eq!(classify(past.as_ref()), ExitCode::Usage);
        assert!(past.to_string().contains("no event has that position yet"));
        for code in ["invalid-cursor", "invalid-selector", "invalid-kinds"] {
            assert_eq!(
                classify(stream_refusal(coded(code), None).as_ref()),
                ExitCode::Usage
            );
        }
        assert_eq!(
            classify(stream_refusal(coded("internal"), None).as_ref()),
            ExitCode::General
        );
        for err in [
            CallError::Refused("r".into()),
            CallError::Unavailable("u".into()),
            CallError::NotSent("n".into()),
        ] {
            assert_eq!(
                classify(stream_refusal(err, None).as_ref()),
                ExitCode::General
            );
        }
        // An engine family the host decoded keeps its own exit class.
        let engine = stream_refusal(
            CallError::Engine(hekma_engine::EngineError::NotFound { name: "w".into() }),
            None,
        );
        assert_eq!(classify(engine.as_ref()), ExitCode::NotFound);

        // silent_note & try_reconnect_until deadline expiry.
        assert!(silent_note(std::time::Duration::from_secs(45)).contains("45 s"));
        let dir = tempfile::tempdir().unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = std::thread::spawn(move || {
            use std::io::{Read, Write};
            for stream in listener.incoming().take(2) {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let body = r#"{"api":"hekma-control-api","version":"0.2.0","hekma_version":"0.13.0","features":[]}"#;
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        std::fs::write(
            dir.path().join("control.json"),
            serde_json::json!({
                "schema_version": 1,
                "pid": std::process::id(),
                "addr": addr.to_string(),
                "token": "tok",
                "hekma_version": env!("CARGO_PKG_VERSION"),
                "autostarted": false
            })
            .to_string(),
        )
        .unwrap();
        let mut host = HostClient::find(dir.path()).expect("initial host");
        let mut attempt = 0u32;
        assert!(try_reconnect_until(
            dir.path(),
            &mut host,
            &mut attempt,
            std::time::Instant::now() + std::time::Duration::from_secs(2),
        ));
        assert!(attempt >= 1);
        let empty = tempfile::tempdir().unwrap();
        let mut attempt2 = 0u32;
        assert!(!try_reconnect_until(
            empty.path(),
            &mut host,
            &mut attempt2,
            std::time::Instant::now(),
        ));
        let _ = srv.join();
    }
}
