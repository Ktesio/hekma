//! What `hekma top` shows, as plain data: the snapshot a source reads, the
//! Run detail, the event lines, and the messages between the data thread
//! and the screen. Pure: nothing here reads a terminal, a socket or a file.

use hekma_engine::{
    CallRecord, CompactedRun, FleetEntry, LatchedSince, LogLine, PolicyRecord, RunRate, RunSummary,
    RunVerbs, RunView,
};
use serde_json::Value;

use super::action::{ActionFeed, ActionRequest};

/// One of the five tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    /// The board: every open Run, attention first.
    #[default]
    Runs,
    /// Agent Instances, registered and stopped ones included.
    Fleet,
    /// Every Policy.
    Policies,
    /// Per-call records, problems first.
    Calls,
    /// The Service Host itself.
    Host,
}

impl Tab {
    /// The tabs in key order (`1` to `5`).
    pub(crate) const ALL: [Tab; 5] = [Tab::Runs, Tab::Fleet, Tab::Policies, Tab::Calls, Tab::Host];

    /// The tab's name in the tab bar.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Tab::Runs => "Runs",
            Tab::Fleet => "Fleet",
            Tab::Policies => "Policies",
            Tab::Calls => "Calls",
            Tab::Host => "Host",
        }
    }

    /// The tab's key (`1` to `5`).
    pub(crate) fn key(self) -> char {
        match self {
            Tab::Runs => '1',
            Tab::Fleet => '2',
            Tab::Policies => '3',
            Tab::Calls => '4',
            Tab::Host => '5',
        }
    }
}

/// One board row: the listing item, and its burn rate when the source
/// reads one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RunRow {
    /// The listing item, as `hekma ps --json` prints it.
    pub(crate) summary: RunSummary,
    /// The trailing 60 s burn rate (`?include=rate`, or the engine's read),
    /// `None` with fewer than two usage records in the window or when the
    /// source cannot read one.
    pub(crate) rate: Option<RunRate>,
}

impl RunRow {
    /// The Run's id.
    pub(crate) fn run_id(&self) -> &str {
        self.summary.record.run_id.as_str()
    }
}

/// Whether the burn rate can be read at all from this source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum RateSupport {
    /// The source reads it (the engine, or a host listing `include-rate`).
    #[default]
    Available,
    /// The host does not list `include-rate` in its features (a 0.12 host):
    /// the hekma build it runs.
    Unavailable(String),
}

/// The Calls tab's records: problems first, then every other call.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CallsView {
    /// Calls with a non-`pass` disposition, a non-`completed` outcome or a
    /// status outside 2xx and 3xx.
    pub(crate) problems: Vec<CallRecord>,
    /// The newest calls (problems among them are listed once, above).
    pub(crate) recent: Vec<CallRecord>,
    /// Why the records could not be read, when they could not.
    pub(crate) error: Option<String>,
}

/// The Host tab: the documents the host serves about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HostView {
    /// `GET /v0/host`.
    pub(crate) host: Value,
    /// `GET /v0/version`.
    pub(crate) version: Value,
    /// `GET /v0/proxy`.
    pub(crate) proxy: Value,
}

/// Everything one read of the source produced.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Snapshot {
    /// The exceptions in full, then the healthy Runs paged in.
    pub(crate) runs: Vec<RunRow>,
    /// How many Runs need you (the exceptions view's count).
    pub(crate) need_you: u64,
    /// How many Runs the full view lists (open, and ended inside the 7-day
    /// ended-Run window).
    pub(crate) listed: u64,
    /// Healthy open Runs.
    pub(crate) healthy_open: u64,
    /// More healthy Runs can be paged in.
    pub(crate) more: bool,
    /// Every Agent Instance.
    pub(crate) fleet: Vec<FleetEntry>,
    /// Every Policy, when the Policies tab asked.
    pub(crate) policies: Option<Vec<PolicyRecord>>,
    /// The Calls tab's records, when it asked.
    pub(crate) calls: Option<CallsView>,
    /// The Host tab's documents, when it asked and a host serves.
    pub(crate) host: Option<HostView>,
    /// Whether the burn rate can be read.
    pub(crate) rate: RateSupport,
    /// When the read finished (`14:02:07Z`, UTC).
    pub(crate) taken_at: String,
}

/// The Run detail's own read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DetailData {
    /// The Run, as `GET /v0/runs/{id}` (or the engine) answers it.
    Open(Box<OpenDetail>),
    /// The Run was compacted past the retention window (`410`): its kept
    /// summary.
    Compacted(Box<CompactedRun>),
    /// No Run has the id any more.
    Gone,
    /// The read failed: why.
    Failed(String),
}

/// An open (or recently ended) Run's detail.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OpenDetail {
    /// The Run's document.
    pub(crate) view: RunView,
    /// Its burn rate, when one could be read.
    pub(crate) rate: Option<RunRate>,
    /// Each latched breach with when it latched, when the source reads it
    /// (`None` from a host that does not list `include-latched`).
    pub(crate) latched_since: Option<Vec<LatchedSince>>,
    /// The agent's log, read from this machine's disk (`None`: no log
    /// read, `--read-only`, or a Run that owns no process).
    pub(crate) log: Option<LogPane>,
    /// Which verbs the Run takes now, each refused one with the host's own
    /// reason (`?include=verbs`, or the engine's read); `None` when the
    /// source does not say.
    pub(crate) verbs: Option<RunVerbs>,
}

/// The log pane's lines.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LogPane {
    /// The last lines of the agent's log.
    Lines(Vec<LogLine>),
    /// The log could not be read: why.
    Unreadable(String),
}

/// The detail for one Run id.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Detail {
    /// The Run it is for.
    pub(crate) run_id: String,
    /// What was read.
    pub(crate) data: DetailData,
}

/// Where the data comes from right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum SourceState {
    /// Nothing read yet.
    #[default]
    Starting,
    /// No Service Host: the state directory, read-only, every 2 s.
    ReadOnly {
        /// Why the state could not be read, when it could not (a schema
        /// that needs a migration, a store failure).
        problem: Option<String>,
    },
    /// A host's `control.json` was found; its first read has not finished.
    Connecting {
        /// `127.0.0.1:<port>`.
        addr: String,
        /// The host's process id.
        pid: u32,
    },
    /// A host serves the data, with its event stream.
    Live {
        /// `127.0.0.1:<port>`.
        addr: String,
        /// The hekma build the host runs.
        version: String,
        /// The event stream is open (`false` while it reconnects).
        streaming: bool,
    },
    /// The host stopped answering: the rows show the last data.
    Lost {
        /// When it stopped answering (`14:02:07Z`).
        since: String,
        /// How old the shown data is, in seconds, as of the last attempt.
        data_age_secs: u64,
        /// The attempt about to run.
        attempt: u32,
        /// Seconds until it runs.
        retry_in_secs: u64,
        /// What failed.
        reason: String,
    },
}

impl SourceState {
    /// Whether a host serves the data.
    pub(crate) fn is_live(&self) -> bool {
        matches!(self, SourceState::Live { .. })
    }
}

/// One line of the events tail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EventLine {
    /// The outbox position.
    pub(crate) seq: Option<u64>,
    /// `14:02:05Z`, or `--:--:--Z`.
    pub(crate) time: String,
    /// The event's kind (`usage_update`, `transition`, …).
    pub(crate) kind: String,
    /// The Run it names, when it names one.
    pub(crate) run_id: Option<String>,
    /// The agent it names, when it names one.
    pub(crate) instance: Option<String>,
    /// What it is about, for the line (an agent, a Run, a binding).
    pub(crate) subject: String,
    /// The few words that say what happened.
    pub(crate) detail: String,
}

impl EventLine {
    /// Read one event frame's JSON (the engine's kind-tagged event).
    pub(crate) fn parse(seq: Option<u64>, event: &Value) -> Self {
        let kind = event["kind"].as_str().unwrap_or("").to_string();
        let run_id = event["run_id"]
            .as_str()
            .or_else(|| event["event"]["run_id"].as_str())
            .map(str::to_string);
        let instance = event["instance"]
            .as_str()
            .or_else(|| event["event"]["instance"].as_str())
            .map(str::to_string);
        Self {
            seq,
            time: crate::cli::events::time_of(event),
            subject: crate::cli::events::subject_of(event),
            detail: crate::cli::events::detail_with(&kind, event, |word| word.to_string()),
            kind,
            run_id,
            instance,
        }
    }
}

/// A message from the data thread to the screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Feed {
    /// The source changed (read-only, connecting, live, lost).
    Source(SourceState),
    /// A fresh read.
    Snapshot(Box<Snapshot>),
    /// The open Run's detail.
    Detail(Box<Detail>),
    /// One live event.
    Event(EventLine),
    /// The stream fell behind and the host skipped this many events; a
    /// full read follows.
    Lagged(u64),
    /// Something the screen should say once (a refused Selector).
    Notice(String),
    /// An action thread's plan or result.
    Action(Box<ActionFeed>),
}

/// A request from the screen to the data thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    /// The tab on screen (which documents to read).
    Tab(Tab),
    /// The Run whose detail is open, or none.
    Detail(Option<String>),
    /// The Selector to read under (sent to the host), or none.
    Selector(Option<String>),
    /// Page in more healthy Runs.
    More,
    /// Read (and reconnect) now.
    Retry,
    /// Plan, do or look something up on an action thread (never the data
    /// thread's: a 30 s stop must not hold the reads up).
    Action(Box<ActionRequest>),
}

/// What the data thread reads, as the screen last asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Want {
    /// The tab on screen.
    pub(crate) tab: Tab,
    /// The open Run detail.
    pub(crate) detail: Option<String>,
    /// The Selector.
    pub(crate) selector: Option<String>,
    /// How many pages of healthy Runs to read.
    pub(crate) pages: usize,
}

impl Want {
    /// Apply one request; `true` when it changes what is read (so a read
    /// should run now).
    pub(crate) fn apply(&mut self, request: &Request) -> bool {
        match request {
            Request::Tab(tab) => {
                let changed = self.tab != *tab;
                self.tab = *tab;
                changed
            }
            Request::Detail(detail) => {
                let changed = self.detail != *detail;
                self.detail.clone_from(detail);
                changed
            }
            Request::Selector(selector) => {
                let changed = self.selector != *selector;
                if changed {
                    self.pages = 1;
                }
                self.selector.clone_from(selector);
                changed
            }
            Request::More => {
                self.pages = self.pages.saturating_add(1);
                true
            }
            Request::Retry => true,
            Request::Action(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_have_keys_and_names_in_order() {
        let keys: String = Tab::ALL.iter().map(|tab| tab.key()).collect();
        assert_eq!(keys, "12345");
        let names: Vec<&str> = Tab::ALL.iter().map(|tab| tab.name()).collect();
        assert_eq!(names, ["Runs", "Fleet", "Policies", "Calls", "Host"]);
    }

    #[test]
    fn an_event_line_reads_its_run_agent_time_and_words() {
        let usage = serde_json::json!({
            "kind": "usage_update",
            "instance": "pay-triage",
            "event": {"run_id": "run_01ABC", "occurred_at": "2026-12-13T14:02:05Z",
                      "input_tokens": 12, "output_tokens": 3}
        });
        let line = EventLine::parse(Some(8), &usage);
        assert_eq!(line.seq, Some(8));
        assert_eq!(line.time, "14:02:05Z");
        assert_eq!(line.kind, "usage_update");
        assert_eq!(line.run_id.as_deref(), Some("run_01ABC"));
        assert_eq!(line.instance.as_deref(), Some("pay-triage"));
        assert_eq!(line.subject, "pay-triage");
        assert_eq!(line.detail, "in 12 / out 3");
        let transition = serde_json::json!({
            "kind": "transition", "instance": "w", "prior_state": "running",
            "new_state": "paused", "at": "2026-12-13T13:52:10Z"
        });
        let line = EventLine::parse(Some(9), &transition);
        assert_eq!(line.run_id, None);
        assert_eq!(line.detail, "running → paused");
        let odd = EventLine::parse(None, &serde_json::json!({}));
        assert_eq!(odd.time, "--:--:--Z");
        assert_eq!(odd.subject, "-");
    }

    #[test]
    fn a_want_changes_only_on_a_real_change() {
        let mut want = Want {
            pages: 1,
            ..Want::default()
        };
        assert!(!want.apply(&Request::Tab(Tab::Runs)));
        assert!(want.apply(&Request::Tab(Tab::Host)));
        assert!(want.apply(&Request::Detail(Some("run_1".into()))));
        assert!(!want.apply(&Request::Detail(Some("run_1".into()))));
        assert!(want.apply(&Request::More));
        assert_eq!(want.pages, 2);
        // A new Selector reads from the first page again.
        assert!(want.apply(&Request::Selector(Some("env=prod".into()))));
        assert_eq!(want.pages, 1);
        assert!(!want.apply(&Request::Selector(Some("env=prod".into()))));
        assert!(want.apply(&Request::Retry));
    }

    #[test]
    fn only_a_live_source_is_live() {
        assert!(SourceState::Live {
            addr: "a".into(),
            version: "v".into(),
            streaming: true
        }
        .is_live());
        assert!(!SourceState::Starting.is_live());
        assert!(!SourceState::ReadOnly { problem: None }.is_live());
    }
}
