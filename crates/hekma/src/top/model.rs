//! `hekma top`'s state and how it changes: a pure function of the keys
//! pressed and the data that arrived. Nothing here draws or reads; the view
//! draws a [`Model`], and the requests [`Model::update`] returns tell the
//! data thread what to read.
//!
//! The selection is a Run id, never a row index: the board re-sorts as data
//! arrives (attention first, a read every 2 s, a re-read when an event names
//! a Run), and the row under the cursor stays the Run that was selected.
//!
//! Actions (C6) bind to the Run ids they were pressed on, never a row: the
//! board's order freezes while a dialog or a mark is open, and the action
//! carries its ids to the host whatever the board does next.

use std::collections::{BTreeSet, VecDeque};

use hekma_engine::{LimitUse, RunStatus, RunSummary, ScopeUsage};

use super::action::{
    parse_budget, parse_labels, step_window, Action as Act, ActionFeed, ActionRequest, Payload,
    Plan, RunRef, Target, Verb, BREACH_CHOICES, BUDGET_FIELDS, DEFAULT_STOP_WINDOW,
};
use super::data::{Detail, EventLine, Feed, Request, RunRow, Snapshot, SourceState, Tab};
use super::input::Action;

/// How many events the tail keeps.
pub(crate) const EVENT_TAIL: usize = 500;

/// How close to the last loaded row the selection gets before more
/// healthy Runs are paged in.
const PAGE_AHEAD: usize = 3;

/// The board's sort orders, in the order `s` cycles through them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SortKey {
    /// Anomalies, then held, silent and stale, then active, ended last;
    /// fullest budget first within each.
    #[default]
    Attention,
    /// The tightest limit's share used, fullest first.
    Percent,
    /// The burn rate, fastest first.
    Rate,
    /// The newest Run first.
    Newest,
    /// By name.
    Name,
}

impl SortKey {
    /// The next order `s` picks.
    fn next(self) -> Self {
        match self {
            SortKey::Attention => SortKey::Percent,
            SortKey::Percent => SortKey::Rate,
            SortKey::Rate => SortKey::Newest,
            SortKey::Newest => SortKey::Name,
            SortKey::Name => SortKey::Attention,
        }
    }

    /// The order's words in the board's rule.
    pub(crate) fn words(self) -> &'static str {
        match self {
            SortKey::Attention => "attention first",
            SortKey::Percent => "fullest budget first",
            SortKey::Rate => "fastest burn first",
            SortKey::Newest => "newest first",
            SortKey::Name => "by name",
        }
    }
}

/// What the keyboard is typing into, if anything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Typing {
    /// Keys are commands.
    #[default]
    Nothing,
    /// `f`: a name or id to find among the loaded rows.
    Find,
    /// `/`: a Selector, sent to the host (or the engine) as `--selector` is.
    Selector,
}

/// A dialog over the screen. Each defaults to no: only `y` confirms, and
/// `enter` never does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Dialog {
    /// The first action with no host running: `This starts a Service Host
    /// on <state dir>. Continue? [y/N]`.
    StartHost { action: Act },
    /// The host is asked for the action's plan.
    Planning { action: Act },
    /// The host's plan, its blast radius and the matching CLI command.
    Confirm {
        action: Act,
        plan: Plan,
        /// Why the plan was made again (the Runs changed, the set token
        /// expired), when it was.
        changed: Option<String>,
        /// `enter` was pressed: say that only `y` confirms.
        enter_hint: bool,
    },
    /// The budget editor.
    Budget(BudgetEditor),
    /// A line to type: a label edit (`e`) or a route (`v`).
    Text {
        verb: Verb,
        run: RunRef,
        text: String,
        error: Option<String>,
    },
    /// Something could not be planned or done: why.
    Failed { title: String, message: String },
    /// `q` with actions still in flight.
    Quit,
}

/// The budget editor's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BudgetEditor {
    /// The Run, as bound.
    pub(crate) run: RunRef,
    /// What is typed into each limit field.
    pub(crate) fields: [String; 4],
    /// The breach action picked (an index into [`BREACH_CHOICES`]).
    pub(crate) breach: usize,
    /// The field with the cursor (`4` is the breach action).
    pub(crate) focus: usize,
    /// The Run's limits as the board read them.
    pub(crate) uses: Vec<LimitUse>,
    /// Why the typed values were refused, when they were.
    pub(crate) error: Option<String>,
}

/// An action the host is working on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InFlight {
    /// The action.
    pub(crate) action: Act,
    /// When it was sent (`14:02:07Z`).
    pub(crate) since: String,
}

impl InFlight {
    /// `stopping pay-triage since 14:02:07Z (up to 30 s)`.
    pub(crate) fn words(&self) -> String {
        let mut text = format!(
            "{} {} since {}",
            self.action.verb.gerund(),
            self.action.target.words(),
            self.since
        );
        if let Payload::Stop { window_secs } = self.action.payload {
            text.push_str(&format!(" (up to {window_secs} s)"));
        }
        text
    }
}

/// The whole screen's state.
#[derive(Clone, Debug, Default)]
pub(crate) struct Model {
    /// `--read-only`: the log pane stays hidden (agents print secrets).
    pub(crate) read_only: bool,
    /// The mouse is captured (`--mouse`, or `m`).
    pub(crate) mouse: bool,
    /// The tab on screen.
    pub(crate) tab: Tab,
    /// Where the data comes from.
    pub(crate) source: SourceState,
    /// The last read; `None` until the first one arrives (`loading…`).
    pub(crate) snapshot: Option<Snapshot>,
    /// The live events, newest first.
    pub(crate) events: VecDeque<EventLine>,
    /// The selected Run.
    pub(crate) selected: Option<String>,
    /// Where the selection last sat, so a Run that vanishes leaves the
    /// cursor on its neighbour.
    selected_index: usize,
    /// The first board row on screen.
    pub(crate) offset: usize,
    /// How many board rows fit on screen.
    pub(crate) page: usize,
    /// The first row of a list tab (Fleet, Policies, Calls) on screen.
    pub(crate) list_offset: usize,
    /// The board's order.
    pub(crate) sort: SortKey,
    /// `x`: only the Runs that need you.
    pub(crate) exceptions_only: bool,
    /// `Z`: ended Runs cleared from the board.
    pub(crate) cleared: BTreeSet<String>,
    /// What the keyboard types into.
    pub(crate) typing: Typing,
    /// The find text (`f`).
    pub(crate) find: String,
    /// The Selector in force.
    pub(crate) selector: Option<String>,
    /// The Selector being typed.
    pub(crate) selector_draft: String,
    /// `?`: the key help is open.
    pub(crate) help: bool,
    /// The Run whose detail is open.
    pub(crate) detail: Option<String>,
    /// Its read, once it arrives.
    pub(crate) detail_data: Option<Detail>,
    /// One line to say until the next key (a refused Selector, a lag).
    pub(crate) notice: Option<String>,
    /// More healthy Runs were asked for and have not arrived.
    more_requested: bool,
    /// `q` or `ctrl-c`.
    pub(crate) quit: bool,
    /// The state directory a first action would start a host on (`None`
    /// for a remote host, which is never started).
    pub(crate) state_dir: Option<String>,
    /// `--host`: the remote host's URL.
    pub(crate) remote: Option<String>,
    /// `space`: the marked Runs, in the order they were marked.
    pub(crate) marks: Vec<RunRef>,
    /// `*`: the next set verb acts on every Run the Selector matches (the
    /// host's minted set), not on the selected or marked Runs.
    pub(crate) whole_selector: bool,
    /// The board's order while a dialog or a mark is open (it does not
    /// re-sort under the cursor then).
    frozen: Option<Vec<String>>,
    /// The dialog on screen.
    pub(crate) dialog: Option<Dialog>,
    /// The actions the host is working on, oldest first.
    pub(crate) inflight: Vec<InFlight>,
    /// The last action's result and its undo, until the next key.
    pub(crate) done: Option<String>,
    /// The last action number handed out.
    last_action: u64,
}

impl Model {
    /// A model for `top`'s flags.
    pub(crate) fn new(read_only: bool, mouse: bool, selector: Option<String>) -> Self {
        Self {
            read_only,
            mouse,
            selector,
            page: 1,
            ..Self::default()
        }
    }

    /// The model for a local state root: a first action asks before it
    /// starts a host on `state_dir`.
    pub(crate) fn with_state_dir(mut self, state_dir: impl Into<String>) -> Self {
        self.state_dir = Some(state_dir.into());
        self
    }

    /// The model for a remote host (`--host`): never started, named in the
    /// header.
    pub(crate) fn with_remote(mut self, url: impl Into<String>) -> Self {
        self.remote = Some(url.into());
        self.state_dir = None;
        self
    }

    /// Apply one message; the requests say what the data thread should
    /// read now.
    pub(crate) fn update(&mut self, msg: Msg) -> Vec<Request> {
        match msg {
            Msg::Action(action) => self.act(action),
            Msg::Feed(feed) => {
                let mut requests = self.take(feed);
                requests.extend(self.page_in());
                requests
            }
            Msg::Page(page) => {
                self.page = page.max(1);
                self.scroll_into_view();
                Vec::new()
            }
            Msg::ClickRow(index) => {
                let rows = self.board_ids();
                if let Some(id) = rows.get(self.offset + index) {
                    self.select_id(id.clone(), self.offset + index);
                }
                self.page_in()
            }
        }
    }

    // ---- data --------------------------------------------------------

    fn take(&mut self, feed: Feed) -> Vec<Request> {
        match feed {
            Feed::Action(feed) => return self.take_action(*feed),
            Feed::Source(source) => self.source = source,
            Feed::Snapshot(snapshot) => {
                self.snapshot = Some(*snapshot);
                self.more_requested = false;
                self.reselect();
            }
            Feed::Detail(detail) => {
                if self.detail.as_deref() == Some(detail.run_id.as_str()) {
                    self.detail_data = Some(*detail);
                }
            }
            Feed::Event(line) => {
                self.events.push_front(line);
                self.events.truncate(EVENT_TAIL);
            }
            Feed::Lagged(skipped) => {
                self.notice = Some(format!(
                    "the event stream fell behind and the host skipped {skipped} event{}; the \
                     board was read again",
                    if skipped == 1 { "" } else { "s" }
                ));
            }
            Feed::Notice(notice) => self.notice = Some(notice),
        }
        Vec::new()
    }

    /// Keep the selection on the same Run after the rows changed: its new
    /// row, or the row where it was when it is gone.
    fn reselect(&mut self) {
        let ids = self.board_ids();
        if ids.is_empty() {
            self.selected = None;
            self.selected_index = 0;
            self.offset = 0;
            return;
        }
        let index = self
            .selected
            .as_ref()
            .and_then(|id| ids.iter().position(|row| row == id))
            .unwrap_or_else(|| self.selected_index.min(ids.len() - 1));
        self.select_id(ids[index].clone(), index);
    }

    fn select_id(&mut self, id: String, index: usize) {
        self.selected = Some(id);
        self.selected_index = index;
        self.scroll_into_view();
    }

    fn scroll_into_view(&mut self) {
        let index = self.selected_index;
        if index < self.offset {
            self.offset = index;
        } else if index >= self.offset + self.page {
            self.offset = index + 1 - self.page;
        }
    }

    /// Ask for the next page of healthy Runs when the selection nears the
    /// last loaded row.
    fn page_in(&mut self) -> Vec<Request> {
        let more = self.snapshot.as_ref().is_some_and(|snapshot| snapshot.more);
        let rows = self.board_ids().len();
        if more && !self.more_requested && self.selected_index + PAGE_AHEAD >= rows {
            self.more_requested = true;
            return vec![Request::More];
        }
        Vec::new()
    }

    // ---- keys --------------------------------------------------------

    fn act(&mut self, action: Action) -> Vec<Request> {
        self.notice = None;
        self.done = None;
        if self.dialog.is_some() {
            return self.dialog_key(action);
        }
        if self.help {
            if matches!(action, Action::Help | Action::Back | Action::Quit) {
                self.help = false;
                if action == Action::Quit {
                    self.quit = true;
                }
            }
            return Vec::new();
        }
        if self.typing != Typing::Nothing {
            return self.type_key(action);
        }
        match action {
            Action::Quit if !self.inflight.is_empty() => {
                self.open_dialog(Dialog::Quit);
                Vec::new()
            }
            Action::Quit => {
                self.quit = true;
                Vec::new()
            }
            Action::Verb(verb) => self.verb_key(verb),
            Action::Mark => {
                self.mark();
                Vec::new()
            }
            Action::WholeSelector => {
                if self.selector.is_none() {
                    self.notice = Some(
                        "* acts on every Run a Selector matches: set one with / first".to_string(),
                    );
                } else {
                    self.whole_selector = !self.whole_selector;
                }
                Vec::new()
            }
            Action::Help => {
                self.help = true;
                Vec::new()
            }
            Action::Up => self.move_by(-1),
            Action::Down => self.move_by(1),
            Action::PageUp => self.move_by(-(self.page as isize)),
            Action::PageDown => self.move_by(self.page as isize),
            Action::First => self.move_by(isize::MIN / 2),
            Action::Last => self.move_by(isize::MAX / 2),
            Action::Tab(tab) => self.switch(tab),
            Action::Open => self.open(),
            Action::Back => {
                if self.detail.is_some() {
                    self.detail = None;
                    self.detail_data = None;
                    return vec![Request::Detail(None)];
                }
                if !self.marks.is_empty() || self.whole_selector {
                    self.marks.clear();
                    self.whole_selector = false;
                    self.unfreeze_if_idle();
                    return Vec::new();
                }
                if !self.find.is_empty() {
                    self.find.clear();
                    self.reselect();
                }
                Vec::new()
            }
            Action::Find => {
                self.typing = Typing::Find;
                Vec::new()
            }
            Action::Selector => {
                self.typing = Typing::Selector;
                self.selector_draft = self.selector.clone().unwrap_or_default();
                Vec::new()
            }
            Action::Sort => {
                self.sort = self.sort.next();
                self.reselect();
                Vec::new()
            }
            Action::Exceptions => {
                self.exceptions_only = !self.exceptions_only;
                self.reselect();
                Vec::new()
            }
            Action::ClearEnded => {
                if let Some(snapshot) = &self.snapshot {
                    for row in &snapshot.runs {
                        if row.summary.record.status == RunStatus::Ended {
                            self.cleared.insert(row.run_id().to_string());
                        }
                    }
                }
                self.reselect();
                Vec::new()
            }
            Action::Retry => vec![Request::Retry],
            Action::ToggleMouse => {
                self.mouse = !self.mouse;
                Vec::new()
            }
            Action::Redraw
            | Action::Type(_)
            | Action::Erase
            | Action::Submit
            | Action::Yes
            | Action::No
            | Action::NextField
            | Action::PrevField
            | Action::Left
            | Action::Right => Vec::new(),
        }
    }

    fn type_key(&mut self, action: Action) -> Vec<Request> {
        let selector = self.typing == Typing::Selector;
        match action {
            Action::Type(c) => {
                if selector {
                    self.selector_draft.push(c);
                } else {
                    self.find.push(c);
                    self.reselect();
                }
                Vec::new()
            }
            Action::Erase => {
                if selector {
                    self.selector_draft.pop();
                } else {
                    self.find.pop();
                    self.reselect();
                }
                Vec::new()
            }
            Action::Back => {
                // Esc drops what was typed.
                self.typing = Typing::Nothing;
                if !selector {
                    self.find.clear();
                    self.reselect();
                }
                Vec::new()
            }
            Action::Submit => {
                self.typing = Typing::Nothing;
                if selector {
                    return self.apply_selector();
                }
                self.resolve_find()
            }
            Action::Quit => {
                self.quit = true;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Apply the typed Selector: refused here when it does not parse (the
    /// same grammar as `--selector`), otherwise sent to the data thread.
    fn apply_selector(&mut self) -> Vec<Request> {
        let draft = self.selector_draft.trim().to_string();
        let selector = if draft.is_empty() {
            None
        } else {
            match draft.parse::<hekma_engine::Selector>() {
                Ok(selector) => Some(selector.to_string()),
                Err(err) => {
                    self.notice = Some(format!("selector: {err}"));
                    return Vec::new();
                }
            }
        };
        if selector == self.selector {
            return Vec::new();
        }
        self.selector.clone_from(&selector);
        self.offset = 0;
        self.selected_index = 0;
        self.selected = None;
        vec![Request::Selector(selector)]
    }

    fn switch(&mut self, tab: Tab) -> Vec<Request> {
        let mut requests = Vec::new();
        if self.detail.take().is_some() {
            self.detail_data = None;
            requests.push(Request::Detail(None));
        }
        if self.tab != tab {
            self.tab = tab;
            self.list_offset = 0;
            requests.push(Request::Tab(tab));
        }
        requests
    }

    fn open(&mut self) -> Vec<Request> {
        if self.tab != Tab::Runs || self.detail.is_some() {
            return Vec::new();
        }
        let Some(id) = self.selected.clone() else {
            return Vec::new();
        };
        self.detail = Some(id.clone());
        self.detail_data = None;
        vec![Request::Detail(Some(id))]
    }

    fn move_by(&mut self, by: isize) -> Vec<Request> {
        if self.detail.is_some() {
            return Vec::new();
        }
        if self.tab != Tab::Runs {
            let len = self.list_len();
            let max = len.saturating_sub(1) as isize;
            self.list_offset = (self.list_offset as isize + by).clamp(0, max.max(0)) as usize;
            return Vec::new();
        }
        let ids = self.board_ids();
        if ids.is_empty() {
            return Vec::new();
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| ids.iter().position(|row| row == id))
            .unwrap_or(0) as isize;
        let index = (current.saturating_add(by)).clamp(0, ids.len() as isize - 1) as usize;
        self.select_id(ids[index].clone(), index);
        self.page_in()
    }

    /// How many rows the list tab on screen has.
    fn list_len(&self) -> usize {
        let Some(snapshot) = &self.snapshot else {
            return 0;
        };
        match self.tab {
            Tab::Runs => self.board_ids().len(),
            Tab::Fleet => snapshot.fleet.len(),
            Tab::Policies => snapshot.policies.as_ref().map_or(0, Vec::len),
            Tab::Calls => snapshot
                .calls
                .as_ref()
                .map_or(0, |calls| calls.problems.len() + calls.recent.len()),
            Tab::Host => 0,
        }
    }

    // ---- actions -----------------------------------------------------

    /// How the keyboard reads keys now.
    pub(crate) fn mode(&self) -> super::input::Mode {
        use super::input::Mode;
        match &self.dialog {
            Some(Dialog::Budget(_) | Dialog::Text { .. }) => Mode::Editor,
            Some(_) => Mode::Dialog,
            None if self.typing != Typing::Nothing => Mode::Typing,
            None => Mode::Command,
        }
    }

    /// Whether the board's order is frozen (a dialog or a mark is open).
    pub(crate) fn frozen(&self) -> bool {
        self.frozen.is_some()
    }

    fn freeze(&mut self) {
        if self.frozen.is_none() {
            self.frozen = Some(self.board_ids());
        }
    }

    /// Let the board re-sort again once no dialog and no mark holds it.
    fn unfreeze_if_idle(&mut self) {
        if self.dialog.is_none() && self.marks.is_empty() && self.frozen.take().is_some() {
            self.reselect();
        }
    }

    fn open_dialog(&mut self, dialog: Dialog) {
        self.freeze();
        self.dialog = Some(dialog);
    }

    fn close_dialog(&mut self) {
        self.dialog = None;
        self.unfreeze_if_idle();
    }

    /// The Run a row is, as an action binds it.
    fn run_ref(row: &RunRow) -> RunRef {
        RunRef {
            run_id: row.run_id().to_string(),
            name: run_name(&row.summary),
            agent: row
                .summary
                .record
                .process_owner
                .then(|| row.summary.record.instance.clone())
                .flatten(),
        }
    }

    /// The Run the cursor is on (or the open detail's), bound by id.
    fn current_ref(&self) -> Option<RunRef> {
        if let Some(id) = &self.detail {
            return Some(match self.detail_row() {
                Some(row) => Self::run_ref(row),
                None => RunRef {
                    run_id: id.clone(),
                    name: id.clone(),
                    agent: None,
                },
            });
        }
        self.selected_run().map(Self::run_ref)
    }

    /// `space`: mark the selected Run, or unmark it.
    fn mark(&mut self) {
        if self.tab != Tab::Runs || self.detail.is_some() {
            return;
        }
        let Some(run) = self.selected_run().map(Self::run_ref) else {
            return;
        };
        if let Some(at) = self.marks.iter().position(|m| m.run_id == run.run_id) {
            self.marks.remove(at);
            self.unfreeze_if_idle();
        } else {
            self.freeze();
            self.marks.push(run);
        }
    }

    /// Whether a Run is marked.
    pub(crate) fn is_marked(&self, run_id: &str) -> bool {
        self.marks.iter().any(|m| m.run_id == run_id)
    }

    /// What a verb acts on: the open detail's Run; else the whole Selector
    /// (`*`), the marked Runs, or the selected Run. The budget and label
    /// editors take the selected Run only.
    fn target_for(&self, verb: Verb) -> Option<Target> {
        if self.detail.is_some() || !verb.takes_a_set() {
            return self.current_ref().map(|run| Target::Runs(vec![run]));
        }
        if self.whole_selector {
            if let Some(selector) = &self.selector {
                return Some(Target::Selector(selector.clone()));
            }
        }
        if !self.marks.is_empty() {
            return Some(Target::Runs(self.marks.clone()));
        }
        self.current_ref().map(|run| Target::Runs(vec![run]))
    }

    fn next_action(&mut self, verb: Verb, target: Target, payload: Payload) -> Act {
        self.last_action += 1;
        Act {
            id: self.last_action,
            verb,
            target,
            payload,
        }
    }

    /// An action key.
    fn verb_key(&mut self, verb: Verb) -> Vec<Request> {
        if self.read_only {
            self.notice = Some(
                "actions are off: top was started with --read-only, so it only reads".to_string(),
            );
            return Vec::new();
        }
        if self.tab != Tab::Runs && self.detail.is_none() {
            self.notice = Some(format!("{} acts on Runs: 1 shows the board", verb.key()));
            return Vec::new();
        }
        let Some(target) = self.target_for(verb) else {
            self.notice = Some("no Run is selected".to_string());
            return Vec::new();
        };
        match verb {
            Verb::Budget => {
                let Target::Runs(runs) = &target else {
                    return Vec::new();
                };
                let run = runs[0].clone();
                let uses = self
                    .snapshot
                    .as_ref()
                    .and_then(|s| s.runs.iter().find(|row| row.run_id() == run.run_id))
                    .map(|row| limit_uses(&row.summary))
                    .unwrap_or_default();
                self.open_dialog(Dialog::Budget(BudgetEditor {
                    run,
                    fields: Default::default(),
                    breach: 0,
                    focus: 0,
                    uses,
                    error: None,
                }));
                Vec::new()
            }
            Verb::Labels | Verb::Reroute => {
                let Target::Runs(runs) = &target else {
                    self.notice = Some(
                        "v reroutes the selected Run, not a whole Selector: press * to turn it \
                         off first"
                            .to_string(),
                    );
                    return Vec::new();
                };
                if verb == Verb::Reroute && runs.len() > 1 {
                    self.notice =
                        Some("v reroutes the selected Run; unmark the others first".to_string());
                    return Vec::new();
                }
                self.open_dialog(Dialog::Text {
                    verb,
                    run: runs[0].clone(),
                    text: String::new(),
                    error: None,
                });
                Vec::new()
            }
            _ => {
                let payload = match verb {
                    Verb::Stop => Payload::Stop {
                        window_secs: DEFAULT_STOP_WINDOW,
                    },
                    _ => Payload::Plain,
                };
                let action = self.next_action(verb, target, payload);
                self.begin(action)
            }
        }
    }

    /// Start an action: ask the host for its plan, or first ask whether to
    /// start a host.
    fn begin(&mut self, action: Act) -> Vec<Request> {
        match &self.source {
            SourceState::Live { .. } => {
                self.open_dialog(Dialog::Planning {
                    action: action.clone(),
                });
                vec![Request::Action(Box::new(ActionRequest::Plan {
                    action,
                    start_host: false,
                }))]
            }
            SourceState::ReadOnly { .. } if self.remote.is_none() => {
                self.open_dialog(Dialog::StartHost { action });
                Vec::new()
            }
            SourceState::Lost { .. } => {
                self.close_dialog();
                self.notice = Some(
                    "the host is not answering, so actions are off until it does (ctrl-r tries \
                     now)"
                        .to_string(),
                );
                Vec::new()
            }
            _ => {
                self.close_dialog();
                self.notice =
                    Some("top is still connecting to the host; try again in a moment".to_string());
                Vec::new()
            }
        }
    }

    /// A key while a dialog is open.
    fn dialog_key(&mut self, key: Action) -> Vec<Request> {
        let Some(dialog) = self.dialog.clone() else {
            return Vec::new();
        };
        match dialog {
            Dialog::Quit => match key {
                Action::Yes | Action::Quit => {
                    self.quit = true;
                    Vec::new()
                }
                Action::No | Action::Back => {
                    self.close_dialog();
                    Vec::new()
                }
                _ => Vec::new(),
            },
            Dialog::Failed { .. } => {
                if matches!(
                    key,
                    Action::Yes | Action::No | Action::Back | Action::Submit | Action::Quit
                ) {
                    self.close_dialog();
                }
                Vec::new()
            }
            Dialog::Planning { action } => {
                if matches!(key, Action::No | Action::Back | Action::Quit) {
                    if action.verb.may_act_at_once() {
                        // Resume, release and a label edit act on their
                        // thread without coming back when the plan reaches
                        // only this Run, so cancelling cannot stop them:
                        // keep the action in flight, so its result (and
                        // undo line) still shows, and say so.
                        self.notice = Some(format!(
                            "{} {} may already be done: it acts at once when it reaches only \
                             this Run, so its result shows here when the host answers",
                            action.verb.word(),
                            action.target.words()
                        ));
                        self.inflight.push(InFlight {
                            action,
                            since: super::source::clock_now(),
                        });
                    }
                    // Any other plan that arrives later finds no dialog and
                    // is dropped; nothing was done.
                    self.close_dialog();
                }
                Vec::new()
            }
            Dialog::StartHost { action } => match key {
                Action::Yes => {
                    self.dialog = Some(Dialog::Planning {
                        action: action.clone(),
                    });
                    vec![Request::Action(Box::new(ActionRequest::Plan {
                        action,
                        start_host: true,
                    }))]
                }
                Action::No | Action::Back | Action::Quit => {
                    self.close_dialog();
                    Vec::new()
                }
                _ => Vec::new(),
            },
            Dialog::Confirm {
                mut action,
                plan,
                changed,
                ..
            } => match key {
                Action::Yes if !plan.nothing_acts() => {
                    self.inflight.push(InFlight {
                        action: action.clone(),
                        since: super::source::clock_now(),
                    });
                    self.close_dialog();
                    vec![Request::Action(Box::new(ActionRequest::Act {
                        action,
                        shown: plan,
                    }))]
                }
                Action::No | Action::Back | Action::Quit => {
                    self.close_dialog();
                    Vec::new()
                }
                Action::Submit => {
                    self.dialog = Some(Dialog::Confirm {
                        action,
                        plan,
                        changed,
                        enter_hint: true,
                    });
                    Vec::new()
                }
                Action::Type(c @ ('-' | '+')) => {
                    if let Payload::Stop { window_secs } = &mut action.payload {
                        *window_secs = step_window(*window_secs, c == '+');
                    }
                    self.dialog = Some(Dialog::Confirm {
                        action,
                        plan,
                        changed,
                        enter_hint: false,
                    });
                    Vec::new()
                }
                _ => Vec::new(),
            },
            Dialog::Text {
                verb,
                run,
                mut text,
                ..
            } => match key {
                Action::Back => {
                    self.close_dialog();
                    Vec::new()
                }
                Action::Type(c) => {
                    text.push(c);
                    self.dialog = Some(Dialog::Text {
                        verb,
                        run,
                        text,
                        error: None,
                    });
                    Vec::new()
                }
                Action::Erase => {
                    text.pop();
                    self.dialog = Some(Dialog::Text {
                        verb,
                        run,
                        text,
                        error: None,
                    });
                    Vec::new()
                }
                Action::Submit => self.submit_text(verb, run, text),
                _ => Vec::new(),
            },
            Dialog::Budget(editor) => self.budget_key(editor, key),
        }
    }

    fn submit_text(&mut self, verb: Verb, run: RunRef, text: String) -> Vec<Request> {
        let payload = if verb == Verb::Labels {
            match parse_labels(&text) {
                Ok((set, remove)) => Payload::Labels { set, remove },
                Err(error) => {
                    self.dialog = Some(Dialog::Text {
                        verb,
                        run,
                        text,
                        error: Some(error),
                    });
                    return Vec::new();
                }
            }
        } else {
            let route = text.trim();
            if !route.is_empty() && !route.contains('/') {
                self.dialog = Some(Dialog::Text {
                    verb,
                    run,
                    error: Some(format!(
                        "`{route}`: a route is <binding>/<route>; leave it empty to send the \
                         calls back"
                    )),
                    text,
                });
                return Vec::new();
            }
            Payload::Reroute {
                route: (!route.is_empty()).then(|| route.to_string()),
            }
        };
        let action = self.next_action(verb, Target::Runs(vec![run]), payload);
        self.begin(action)
    }

    fn budget_key(&mut self, mut editor: BudgetEditor, key: Action) -> Vec<Request> {
        let last = BUDGET_FIELDS.len();
        match key {
            Action::Back => {
                self.close_dialog();
                return Vec::new();
            }
            Action::NextField | Action::Down => editor.focus = (editor.focus + 1) % (last + 1),
            Action::PrevField | Action::Up => editor.focus = (editor.focus + last) % (last + 1),
            Action::Left | Action::Right if editor.focus == last => {
                let n = BREACH_CHOICES.len();
                editor.breach = if key == Action::Right {
                    (editor.breach + 1) % n
                } else {
                    (editor.breach + n - 1) % n
                };
            }
            Action::Type(' ') if editor.focus == last => {
                editor.breach = (editor.breach + 1) % BREACH_CHOICES.len();
            }
            Action::Type(c) if editor.focus < last => {
                editor.fields[editor.focus].push(c);
                editor.error = None;
            }
            Action::Erase if editor.focus < last => {
                editor.fields[editor.focus].pop();
                editor.error = None;
            }
            Action::Submit => {
                return match parse_budget(&editor.fields, BREACH_CHOICES[editor.breach]) {
                    Ok(change) => {
                        let run = editor.run.clone();
                        let action = self.next_action(
                            Verb::Budget,
                            Target::Runs(vec![run]),
                            Payload::Budget { change },
                        );
                        self.begin(action)
                    }
                    Err(error) => {
                        editor.error = Some(error);
                        self.dialog = Some(Dialog::Budget(editor));
                        Vec::new()
                    }
                };
            }
            _ => {}
        }
        self.dialog = Some(Dialog::Budget(editor));
        Vec::new()
    }

    /// The action an action thread's feed is about, from the dialog or the
    /// in-flight list.
    fn action_of(&self, id: u64) -> Option<Act> {
        let from_dialog = match &self.dialog {
            Some(Dialog::Planning { action } | Dialog::StartHost { action }) if action.id == id => {
                Some(action.clone())
            }
            _ => None,
        };
        from_dialog.or_else(|| {
            self.inflight
                .iter()
                .find(|f| f.action.id == id)
                .map(|f| f.action.clone())
        })
    }

    /// Whether the dialog on screen is waiting for action `id`.
    fn dialog_waits_for(&self, id: u64) -> bool {
        matches!(
            &self.dialog,
            Some(Dialog::Planning { action } | Dialog::StartHost { action }) if action.id == id
        )
    }

    fn take_action(&mut self, feed: ActionFeed) -> Vec<Request> {
        if let ActionFeed::Resolved { suffix, found } = feed {
            return self.take_resolved(&suffix, found);
        }
        let Some(id) = feed.id() else {
            return Vec::new();
        };
        let Some(action) = self.action_of(id) else {
            // A plan for a dialog that was cancelled: nothing was done.
            return Vec::new();
        };
        let waiting = self.dialog_waits_for(id);
        self.inflight.retain(|f| f.action.id != id);
        match feed {
            ActionFeed::Planned { plan, .. } => {
                if waiting {
                    if plan.nothing_acts() {
                        self.dialog = Some(Dialog::Failed {
                            title: dialog_title(&action),
                            message: refusal_text(&action, &plan),
                        });
                    } else {
                        self.dialog = Some(Dialog::Confirm {
                            action,
                            plan,
                            changed: None,
                            enter_hint: false,
                        });
                    }
                }
            }
            ActionFeed::Replanned { plan, why, .. } => {
                if self.dialog.is_none() || waiting {
                    self.open_dialog(Dialog::Confirm {
                        action,
                        plan,
                        changed: Some(why),
                        enter_hint: false,
                    });
                } else {
                    self.notice = Some(format!(
                        "{} {}: {why}; press {} again to see the new plan",
                        action.verb.word(),
                        action.target.words(),
                        action.verb.key()
                    ));
                }
            }
            ActionFeed::Failed { refused, .. } => {
                let message = if refused.code == "too-many-runs" {
                    format!(
                        "The Selector matches more than 1000 Runs, and a set is never cut. Narrow \
                         it with / (more labels), or act from the CLI in parts. {}",
                        refused.message
                    )
                } else {
                    refused.message
                };
                if waiting || self.dialog.is_none() {
                    self.open_dialog(Dialog::Failed {
                        title: if refused.code == "too-many-runs" {
                            "TOO MANY RUNS".to_string()
                        } else {
                            dialog_title(&action)
                        },
                        message,
                    });
                } else {
                    self.notice = Some(message);
                }
            }
            ActionFeed::Done {
                results,
                notes,
                undo,
                ..
            } => {
                if waiting {
                    self.close_dialog();
                }
                let failed: Vec<_> = results
                    .iter()
                    .filter_map(|r| r.result.as_ref().err())
                    .collect();
                if let Some(first) = failed.first() {
                    self.notice = Some(if results.len() == 1 {
                        format!(
                            "{} was not {}: {}",
                            action.target.words(),
                            action.verb.past(),
                            first.message
                        )
                    } else {
                        format!(
                            "{} of {} Runs were not {}; the first refusal: {}",
                            failed.len(),
                            results.len(),
                            action.verb.past(),
                            first.message
                        )
                    });
                } else {
                    self.done = Some(done_line(&action, &results, &notes, undo.as_deref()));
                    if !matches!(action.target, Target::Runs(ref runs) if runs.len() == 1) {
                        self.marks.clear();
                        self.whole_selector = false;
                    }
                }
                self.unfreeze_if_idle();
            }
            ActionFeed::Resolved { .. } => {}
        }
        Vec::new()
    }

    /// The find box: the end of a Run id (6 or more letters and digits)
    /// that no loaded row matches is looked up on the host (C2's resolver)
    /// or in the state directory, and a single match opens.
    fn resolve_find(&mut self) -> Vec<Request> {
        let Some(suffix) = crate::cli::run_ref::suffix_shape(&self.find) else {
            return Vec::new();
        };
        // A loaded row the find box already shows (by name or id) needs no
        // lookup; only an id end nothing on the board matches does.
        if !self.board().is_empty() {
            return Vec::new();
        }
        vec![Request::Action(Box::new(ActionRequest::Resolve {
            suffix: suffix.to_string(),
        }))]
    }

    fn take_resolved(
        &mut self,
        suffix: &str,
        found: Result<(Vec<String>, bool), String>,
    ) -> Vec<Request> {
        match found {
            Ok((matches, _)) if matches.len() == 1 => {
                let id = matches[0].clone();
                self.find.clear();
                self.reselect();
                let mut requests = self.switch(Tab::Runs);
                self.detail = Some(id.clone());
                self.detail_data = None;
                requests.push(Request::Detail(Some(id)));
                requests
            }
            Ok((matches, truncated)) if !matches.is_empty() => {
                let more = if truncated { ", …" } else { "" };
                self.notice = Some(format!(
                    "{suffix} is the end of {} Run ids ({}{more}); type more of the id",
                    matches.len(),
                    matches.join(", ")
                ));
                Vec::new()
            }
            Ok(_) => {
                self.notice = Some(format!("no Run's id ends in {suffix}"));
                Vec::new()
            }
            Err(why) => {
                self.notice = Some(format!("{suffix} could not be looked up: {why}"));
                Vec::new()
            }
        }
    }

    // ---- the board ---------------------------------------------------

    /// The board's rows: cleared, `x` and `f` applied, in the active order.
    pub(crate) fn board(&self) -> Vec<&RunRow> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let find = self.find.to_lowercase();
        let mut rows: Vec<&RunRow> = snapshot
            .runs
            .iter()
            .filter(|row| !self.cleared.contains(row.run_id()))
            .filter(|row| !self.exceptions_only || needs_you(&row.summary))
            .filter(|row| {
                find.is_empty()
                    || run_name(&row.summary).to_lowercase().contains(&find)
                    || row.run_id().to_lowercase().contains(&find)
            })
            .collect();
        rows.sort_by(|a, b| order(self.sort, a, b));
        if let Some(frozen) = &self.frozen {
            // Frozen: the order the board had when the dialog or the first
            // mark opened; Runs that arrived since go after it.
            let at = |row: &RunRow| {
                frozen
                    .iter()
                    .position(|id| id == row.run_id())
                    .unwrap_or(usize::MAX)
            };
            rows.sort_by_key(|row| at(row));
        }
        rows
    }

    fn board_ids(&self) -> Vec<String> {
        self.board()
            .iter()
            .map(|row| row.run_id().to_string())
            .collect()
    }

    /// The selected Run's row.
    pub(crate) fn selected_run(&self) -> Option<&RunRow> {
        let id = self.selected.as_ref()?;
        self.snapshot
            .as_ref()?
            .runs
            .iter()
            .find(|row| row.run_id() == id)
    }

    /// The open detail's board row (the listing item it was opened from).
    pub(crate) fn detail_row(&self) -> Option<&RunRow> {
        let id = self.detail.as_ref()?;
        self.snapshot
            .as_ref()?
            .runs
            .iter()
            .find(|row| row.run_id() == id)
    }

    /// The events that concern one Run: those naming it, and its agent's
    /// transitions when it owns the agent's process (a transition names an
    /// instance, never a Run).
    pub(crate) fn events_for<'a>(
        &'a self,
        run_id: &'a str,
        owner_of: Option<&'a str>,
    ) -> impl Iterator<Item = &'a EventLine> + 'a {
        self.events.iter().filter(move |line| {
            line.run_id.as_deref() == Some(run_id)
                || (line.run_id.is_none()
                    && owner_of.is_some()
                    && line.instance.as_deref() == owner_of)
        })
    }
}

/// A message for [`Model::update`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Msg {
    /// A key's action.
    Action(Action),
    /// Data from the data thread.
    Feed(Feed),
    /// How many board rows fit on screen now.
    Page(usize),
    /// A click on the nth board row on screen.
    ClickRow(usize),
}

/// Whether a Run needs you: an Anomaly, or a held, silent or stale status
/// (the exceptions view's rule).
pub(crate) fn needs_you(summary: &RunSummary) -> bool {
    !summary.record.anomalies.is_empty()
        || matches!(
            summary.record.status,
            RunStatus::Held | RunStatus::Silent | RunStatus::Stale
        )
}

/// A Run's name on the board: its agent's name when it owns the agent's
/// process, a wire Run's identity (`unattributed`, `binding <name>`, the
/// external id), else `…` and the last 8 characters of its id (the random
/// end, which `hekma` takes as a short id). The detail always shows the
/// full id.
pub(crate) fn run_name(summary: &RunSummary) -> String {
    if let Some(identity) = crate::cli::ps::identity_cell(summary) {
        return identity;
    }
    match (&summary.record.instance, summary.record.process_owner) {
        (Some(instance), true) => instance.clone(),
        _ => {
            let id = summary.record.run_id.as_str();
            let tail: String = id
                .chars()
                .rev()
                .take(8)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            format!("…{tail}")
        }
    }
}

/// The tightest limit the engine names for a Run, against its real totals.
pub(crate) fn tightest(summary: &RunSummary) -> Option<LimitUse> {
    let budget = summary.budget.as_ref()?;
    let usage = ScopeUsage::of_run(&summary.usage, summary.cumulative_usage.as_ref());
    LimitUse::tightest_of(&budget.view.limit_uses_with(&usage))
}

/// The attention rank: anomalies, then held, silent and stale, then
/// active, ended last.
fn attention(summary: &RunSummary) -> u8 {
    match summary.record.status {
        RunStatus::Ended => 3,
        _ if !summary.record.anomalies.is_empty() => 0,
        RunStatus::Held | RunStatus::Silent | RunStatus::Stale => 1,
        RunStatus::Active => 2,
    }
}

/// The share of the tightest limit used, in thousandths (`None` with no
/// limit), for ordering only: the meter draws the figure.
fn share(summary: &RunSummary) -> Option<u128> {
    let limit = tightest(summary)?;
    Some(if limit.limit == 0 {
        u128::MAX
    } else {
        u128::from(limit.used) * 1000 / u128::from(limit.limit)
    })
}

fn rate_of(row: &RunRow) -> Option<u64> {
    row.rate.as_ref().map(|rate| rate.tokens_per_sec_milli)
}

fn order(sort: SortKey, a: &RunRow, b: &RunRow) -> std::cmp::Ordering {
    use std::cmp::Reverse;
    let newest = || b.run_id().cmp(a.run_id());
    match sort {
        SortKey::Attention => attention(&a.summary)
            .cmp(&attention(&b.summary))
            .then_with(|| Reverse(share(&a.summary)).cmp(&Reverse(share(&b.summary))))
            .then_with(newest),
        SortKey::Percent => Reverse(share(&a.summary))
            .cmp(&Reverse(share(&b.summary)))
            .then_with(newest),
        SortKey::Rate => Reverse(rate_of(a))
            .cmp(&Reverse(rate_of(b)))
            .then_with(newest),
        SortKey::Newest => newest(),
        SortKey::Name => run_name(&a.summary)
            .cmp(&run_name(&b.summary))
            .then_with(newest),
    }
}

/// Every limit the engine names for a Run, against its real totals (the
/// budget editor's NOW and USED columns).
pub(crate) fn limit_uses(summary: &RunSummary) -> Vec<LimitUse> {
    let Some(budget) = summary.budget.as_ref() else {
        return Vec::new();
    };
    let usage = ScopeUsage::of_run(&summary.usage, summary.cumulative_usage.as_ref());
    budget.view.limit_uses_with(&usage)
}

/// A dialog's title for an action (`STOP pay-triage?`).
pub(crate) fn dialog_title(action: &Act) -> String {
    format!(
        "{} {}?",
        action.verb.word().to_uppercase(),
        action.target.words()
    )
}

/// Why nothing in a plan would act: each Run's refusal.
fn refusal_text(action: &Act, plan: &Plan) -> String {
    match plan {
        Plan::Runs(plans) => {
            let reasons: Vec<String> = plans
                .iter()
                .filter_map(|run| run.plan.as_ref().err().map(|r| (run, r)))
                .map(|(run, refused)| {
                    format!("{} ({}): {}", run.run.name, refused.code, refused.message)
                })
                .collect();
            format!(
                "The host says {} is not available here, so nothing was done. {}",
                action.verb.word(),
                reasons.join("; ")
            )
        }
        Plan::Set { .. } => format!(
            "No open Run matches {}, so nothing was done.",
            action.target.words()
        ),
        Plan::Budget { outcome, .. } => match outcome.as_ref() {
            Err(refused) => format!(
                "The host refused this change, so nothing was done ({}): {}",
                refused.code, refused.message
            ),
            Ok(_) => String::new(),
        },
    }
}

/// The result line after an action, with its undo.
fn done_line(
    action: &Act,
    results: &[super::action::RunResult],
    notes: &[String],
    undo: Option<&str>,
) -> String {
    let outcome = results
        .first()
        .and_then(|r| r.result.as_ref().ok())
        .cloned()
        .unwrap_or_else(|| action.verb.past().to_string());
    let mut line = if results.len() == 1 {
        format!("{} {outcome}", action.target.words())
    } else {
        format!("{} Runs {}", results.len(), action.verb.past())
    };
    if let Some(hint) = action.verb.undo_hint() {
        line.push_str(&format!(" · {hint}"));
    }
    if let Some(undo) = undo {
        line.push_str(&format!(" · undo: e then {undo}"));
    }
    if let Some(note) = notes.first() {
        line.push_str(&format!(" · {note}"));
    }
    line
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
