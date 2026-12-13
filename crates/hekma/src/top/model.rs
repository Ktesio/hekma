//! `hekma top`'s state and how it changes: a pure function of the keys
//! pressed and the data that arrived. Nothing here draws or reads; the view
//! draws a [`Model`], and the requests [`Model::update`] returns tell the
//! data thread what to read.
//!
//! The selection is a Run id, never a row index: the board re-sorts as data
//! arrives (attention first, a read every 2 s, a re-read when an event names
//! a Run), and the row under the cursor stays the Run that was selected.

use std::collections::{BTreeSet, VecDeque};

use hekma_engine::{LimitUse, RunStatus, RunSummary, ScopeUsage};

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

    /// Apply one message; the requests say what the data thread should
    /// read now.
    pub(crate) fn update(&mut self, msg: Msg) -> Vec<Request> {
        match msg {
            Msg::Action(action) => self.act(action),
            Msg::Feed(feed) => {
                self.take(feed);
                self.page_in()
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

    fn take(&mut self, feed: Feed) {
        match feed {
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
            Action::Quit => {
                self.quit = true;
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
            Action::Redraw | Action::Type(_) | Action::Erase | Action::Submit => Vec::new(),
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
                Vec::new()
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

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
