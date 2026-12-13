//! Drawing `hekma top`: a pure function of the [`Model`] and the screen's
//! size into a ratatui buffer. Nothing here reads a key, a socket or a
//! file, so every state draws the same in a test (`TestBackend`) as on a
//! terminal.
//!
//! Sizes (C3): under 60x12 the screen only says it is too small; 60 to 79
//! columns draw two-line cards; 80 columns and up draw the table, and from
//! 100x28 the board shares the screen with the selected Run and the events
//! tail.
//!
//! Actions (C6) draw as dialogs over the screen: the host's plan, its
//! blast radius and the matching CLI command, defaulting to no. With
//! `--read-only` no footer, hint or help line advertises a key that
//! changes anything.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget, Wrap};
use ratatui::Frame;

use hekma_engine::{
    CallRecord, FleetEntry, LimitSource, LimitUse, PolicyRecord, RunRate, RunStatus, RunSummary,
    ScopeUsage,
};

use super::action::{
    blast_line, status_move, Payload, Plan, Target, Verb, BREACH_CHOICES, BUDGET_FIELDS,
};
use super::data::{DetailData, EventLine, LogPane, OpenDetail, RateSupport, SourceState, Tab};
use super::model::{dialog_title, run_name, tightest, BudgetEditor, Dialog, Model, Typing};
use super::theme::Theme;
use crate::cli::limits::{amount_text, limit_label};
use crate::ui::marks::{Glyphs, Mark};
use crate::ui::meter::reading;
use crate::ui::palette::Role;
use crate::ui::status::{status_mark, status_role};

/// The smallest screen `top` draws on.
pub(crate) const MIN_WIDTH: u16 = 60;
/// The smallest screen `top` draws on.
pub(crate) const MIN_HEIGHT: u16 = 12;
/// Below this width the board draws two-line cards.
const TABLE_WIDTH: u16 = 80;
/// From this width the board shows KIND, TOK/S and LEFT.
const WIDE_WIDTH: u16 = 110;
/// From this size the board shares the screen with the selected Run and
/// the events tail, and the Run detail splits into columns.
const SPLIT_WIDTH: u16 = 100;
const SPLIT_HEIGHT: u16 = 28;
/// The detail's budget label column: the longest limit name,
/// `dollars cumulative`, and a space before its meter.
const LABEL_W: usize = 19;

/// Where the board's rows landed, for the mouse and for paging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Geometry {
    /// The screen row of the first board row on screen (`None`: no board).
    pub(crate) board_top: Option<u16>,
    /// How many board rows fit.
    pub(crate) board_rows: usize,
    /// Screen rows per board row (1 in the table, 2 in cards).
    pub(crate) row_height: u16,
}

/// Draw the whole screen; where the board landed.
pub(crate) fn draw(frame: &mut Frame, model: &Model, theme: &Theme) -> Geometry {
    let area = frame.area();
    draw_on(frame.buffer_mut(), area, model, theme)
}

/// Draw into `buf` over `area`.
pub(crate) fn draw_on(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) -> Geometry {
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        too_small(buf, area, theme);
        return Geometry::default();
    }
    let mut p = Painter::new(buf, area, *theme);
    p.frame(&title_left(model), &title_right(model, area.width, theme));
    if let Some(lines) = banner(model, theme, p.inner_w()) {
        for line in lines {
            p.line(line);
        }
        p.rule(None, None);
    }
    let mut geometry = Geometry::default();
    let footer_rule = if model.detail.is_some() {
        detail(&mut p, model);
        None
    } else {
        p.tabs(model);
        match model.tab {
            Tab::Runs => {
                let (g, rule) = board(&mut p, model);
                geometry = g;
                rule
            }
            Tab::Fleet => {
                fleet(&mut p, model);
                None
            }
            Tab::Policies => {
                policies(&mut p, model);
                None
            }
            Tab::Calls => {
                calls(&mut p, model);
                None
            }
            Tab::Host => {
                host(&mut p, model);
                None
            }
        }
    };
    p.footer(
        footer_rule,
        inflight_text(model, theme),
        footer(model, area.width, theme),
    );
    if model.help {
        help(p.buf, area, model, theme);
    }
    if let Some(dialog) = &model.dialog {
        let (title, lines) = dialog_lines(model, dialog, theme, area.width);
        overlay(p.buf, area, theme, &title, &lines);
    }
    geometry
}

// ---- the frame ---------------------------------------------------------------

/// A cursor down the screen, inside the frame.
struct Painter<'a> {
    buf: &'a mut Buffer,
    area: Rect,
    theme: Theme,
    /// The next row to draw.
    y: u16,
    /// Columns where a pane's divider meets the footer's rule.
    footer_joins: Vec<u16>,
}

/// The joins between rules and the frame.
struct Joins {
    left: &'static str,
    right: &'static str,
    down: &'static str,
    up: &'static str,
    cross: &'static str,
}

fn joins(theme: &Theme) -> Joins {
    match theme.glyphs {
        Glyphs::Unicode => Joins {
            left: "├",
            right: "┤",
            down: "┬",
            up: "┴",
            cross: "┼",
        },
        Glyphs::Ascii => Joins {
            left: "+",
            right: "+",
            down: "+",
            up: "+",
            cross: "+",
        },
    }
}

impl<'a> Painter<'a> {
    fn new(buf: &'a mut Buffer, area: Rect, theme: Theme) -> Self {
        Self {
            buf,
            area,
            theme,
            y: area.y + 1,
            footer_joins: Vec::new(),
        }
    }

    fn x(&self) -> u16 {
        self.area.x + 2
    }

    fn inner_w(&self) -> u16 {
        self.area.width.saturating_sub(4)
    }

    /// The first row the body may not draw on (the footer's rule).
    fn end(&self) -> u16 {
        self.area.bottom().saturating_sub(3)
    }

    /// Rows left for the body.
    fn left(&self) -> u16 {
        self.end().saturating_sub(self.y)
    }

    fn frame(&mut self, left: &str, right: &str) {
        let set = self.theme.border();
        let (x0, x1) = (self.area.x, self.area.right() - 1);
        let (y0, y1) = (self.area.y, self.area.bottom() - 1);
        for y in y0 + 1..y1 {
            self.buf.set_string(x0, y, set.vertical_left, Style::new());
            self.buf.set_string(x1, y, set.vertical_right, Style::new());
        }
        hline(
            self.buf,
            self.area,
            y0,
            (set.top_left, set.top_right),
            Some(left),
            Some(right),
            &self.theme,
        );
        hline(
            self.buf,
            self.area,
            y1,
            (set.bottom_left, set.bottom_right),
            None,
            None,
            &self.theme,
        );
    }

    /// One line of the body, cut to the frame.
    fn line(&mut self, line: Line) {
        if self.y < self.end() {
            let (x, w) = (self.x(), self.inner_w());
            self.buf.set_line(x, self.y, &line, w);
            self.y += 1;
        }
    }

    /// A rule across the frame, with a title on the left and words on the
    /// right.
    fn rule(&mut self, left: Option<&str>, right: Option<&str>) {
        if self.y < self.end() {
            let j = joins(&self.theme);
            hline(
                self.buf,
                self.area,
                self.y,
                (j.left, j.right),
                left,
                right,
                &self.theme,
            );
            self.y += 1;
        }
    }

    /// The tab bar, with the Runs counts on the right.
    fn tabs(&mut self, model: &Model) {
        let mut spans = Vec::new();
        for tab in Tab::ALL {
            if tab == model.tab {
                spans.push(Span::styled(
                    format!("[{} {}]", tab.key(), tab.name().to_uppercase()),
                    self.theme.strong(Role::Text),
                ));
            } else {
                spans.push(Span::raw(format!(" {} {} ", tab.key(), tab.name())));
            }
            spans.push(Span::raw(" "));
        }
        let right = counts_text(model, self.inner_w() >= WIDE_WIDTH - 4)
            .map(|text| vec![Span::raw(self.theme.fold(&text))])
            .unwrap_or_default();
        let w = self.inner_w();
        self.line(spread(spans, right, w));
    }

    /// The rule above the footer, then the footer, on the frame's last
    /// rows.
    fn footer(&mut self, rule: Option<String>, right: Option<String>, footer: Line<'static>) {
        let j = joins(&self.theme);
        let y = self.end();
        hline(
            self.buf,
            self.area,
            y,
            (j.left, j.right),
            rule.as_deref(),
            right.as_deref(),
            &self.theme,
        );
        for x in std::mem::take(&mut self.footer_joins) {
            // Only where the rule shows: never through its words.
            if self.buf[(x, y)].symbol() == self.theme.rule() {
                self.buf.set_string(x, y, j.up, Style::new());
            }
        }
        let (x, w) = (self.x(), self.inner_w());
        self.buf.set_line(x, y + 1, &footer, w);
    }
}

/// A horizontal line across `area` at `y`, ends `ends`, with a title
/// (`─ TITLE ─`) on the left and words on the right (`─ words ─`).
fn hline(
    buf: &mut Buffer,
    area: Rect,
    y: u16,
    ends: (&str, &str),
    left: Option<&str>,
    right: Option<&str>,
    theme: &Theme,
) {
    let rule = theme.rule();
    let (x0, x1) = (area.x, area.right() - 1);
    for x in x0 + 1..x1 {
        buf.set_string(x, y, rule, Style::new());
    }
    buf.set_string(x0, y, ends.0, Style::new());
    buf.set_string(x1, y, ends.1, Style::new());
    let room = area.width.saturating_sub(6) as usize;
    let mut used = 0;
    if let Some(left) = left.filter(|text| !text.is_empty()) {
        let text = fit(&format!(" {} ", theme.fold(left)), room, theme);
        used = width_of(&text);
        buf.set_string(x0 + 2, y, &text, theme.strong(Role::Text));
    }
    if let Some(right) = right.filter(|text| !text.is_empty()) {
        let text = format!(" {} ", theme.fold(right));
        let w = width_of(&text);
        if used + w + 2 <= room {
            buf.set_string(x1 - 1 - w as u16, y, &text, Style::new());
        }
    }
}

/// `left` and `right` on one line `width` wide; `right` is dropped when
/// both do not fit.
fn spread(left: Vec<Span<'static>>, right: Vec<Span<'static>>, width: u16) -> Line<'static> {
    let lw: usize = left.iter().map(|span| span.width()).sum();
    let rw: usize = right.iter().map(|span| span.width()).sum();
    let mut spans = left;
    if rw > 0 && lw + rw < width as usize {
        spans.push(Span::raw(" ".repeat(width as usize - lw - rw)));
        spans.extend(right);
    }
    Line::from(spans)
}

fn width_of(text: &str) -> usize {
    console::measure_text_width(text)
}

/// `text` cut to `width` columns (ending in `…`), not padded.
fn fit(text: &str, width: usize, theme: &Theme) -> String {
    if width_of(text) <= width {
        text.to_string()
    } else {
        console::truncate_str(text, width, theme.glyphs.ellipsis()).into_owned()
    }
}

/// `text` cut or padded to exactly `width` columns.
fn cell(text: &str, width: usize, theme: &Theme) -> String {
    console::pad_str(
        text,
        width,
        console::Alignment::Left,
        Some(theme.glyphs.ellipsis()),
    )
    .into_owned()
}

/// `text` cut, or padded on the left, to exactly `width` columns.
fn cell_right(text: &str, width: usize, theme: &Theme) -> String {
    console::pad_str(
        text,
        width,
        console::Alignment::Right,
        Some(theme.glyphs.ellipsis()),
    )
    .into_owned()
}

// ---- titles and banners ------------------------------------------------------

/// A Run's board name in this glyph set.
fn name_of(summary: &RunSummary, theme: &Theme) -> String {
    theme.fold(&run_name(summary))
}

fn title_left(model: &Model) -> String {
    match &model.detail {
        Some(id) => {
            let name = model
                .detail_row()
                .map(|row| run_name(&row.summary))
                .unwrap_or_else(|| id.clone());
            format!("hekma top › {name}")
        }
        None => "hekma top".to_string(),
    }
}

fn title_right(model: &Model, width: u16, theme: &Theme) -> String {
    let at = model
        .snapshot
        .as_ref()
        .map(|snapshot| snapshot.taken_at.clone())
        .unwrap_or_default();
    match &model.source {
        SourceState::Starting => "starting…".to_string(),
        SourceState::ReadOnly { problem: None } if width >= TABLE_WIDTH => {
            "no Service Host · read-only · state read every 2 s".to_string()
        }
        SourceState::ReadOnly { problem: None } => "no Service Host · read-only".to_string(),
        SourceState::ReadOnly { problem: Some(_) } => {
            "! state not readable · read-only".to_string()
        }
        SourceState::Connecting { addr, .. } => match &model.remote {
            Some(url) => format!("connecting to remote {url}"),
            None => format!("connecting to {addr}"),
        },
        SourceState::Live {
            addr,
            version,
            streaming,
        } => {
            let live = if *streaming {
                format!("{} live", theme.mark(Mark::Live))
            } else {
                format!("{} live · events reconnecting", theme.mark(Mark::Live))
            };
            match &model.remote {
                Some(url) if width >= TABLE_WIDTH => {
                    format!("remote {url} · hekma {version} · {live}")
                }
                Some(_) => format!("remote · {live}"),
                None if width >= WIDE_WIDTH => {
                    format!("host {addr} · hekma {version} · {live} · {at}")
                }
                None => format!("{live} · {at}"),
            }
        }
        SourceState::Lost {
            since,
            data_age_secs,
            ..
        } => format!("! host lost {since} · data {data_age_secs} s old"),
    }
}

/// The banner under the title for a source that is not live.
fn banner(model: &Model, theme: &Theme, width: u16) -> Option<Vec<Line<'static>>> {
    let warn = theme.strong(Role::Warn);
    let lines = match &model.source {
        SourceState::ReadOnly { problem: None } => vec![
            Line::from(vec![
                Span::styled("! ", warn),
                Span::raw(
                    "No Service Host is running. This is the state directory as it is on disk.",
                ),
            ]),
            Line::from(Span::raw(
                "  Live events need a host. top never starts one; hekma serve does.",
            )),
        ],
        SourceState::ReadOnly {
            problem: Some(problem),
        } => wrap_lines(&format!("! {problem}"), width, warn),
        SourceState::Connecting { pid, .. } => vec![Line::from(Span::raw(format!(
            "Connecting to the Service Host (pid {pid})…"
        )))],
        SourceState::Lost {
            since,
            attempt,
            retry_in_secs,
            reason,
            ..
        } => vec![
            Line::from(vec![
                Span::styled("! ", warn),
                Span::raw(format!(
                    "The Service Host stopped answering at {since}. Rows show the last data."
                )),
            ]),
            spread(
                vec![Span::raw(format!(
                    "  Trying again in {retry_in_secs} s (attempt {attempt}): {reason}."
                ))],
                vec![Span::styled("ctrl-r now", theme.strong(Role::Text))],
                width,
            ),
        ],
        SourceState::Starting | SourceState::Live { .. } => return None,
    };
    Some(
        lines
            .into_iter()
            .map(|line| fold_line(line, theme))
            .collect(),
    )
}

fn fold_line(line: Line<'static>, theme: &Theme) -> Line<'static> {
    if theme.glyphs == Glyphs::Unicode {
        return line;
    }
    Line::from(
        line.spans
            .into_iter()
            .map(|span| Span::styled(theme.fold(&span.content), span.style))
            .collect::<Vec<_>>(),
    )
}

/// `text` wrapped at `width` columns, at most 3 lines.
fn wrap_lines(text: &str, width: u16, style: Style) -> Vec<Line<'static>> {
    let mut lines = wrap_full(text, width, style);
    lines.truncate(3);
    lines
}

/// `text` wrapped to `width` with a two-column hanging indent, every line
/// kept (a dialog's words are never cut).
fn wrap_full(text: &str, width: u16, style: Style) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && width_of(&current) + 1 + width_of(word) > width as usize {
            lines.push(std::mem::take(&mut current));
            current.push_str("  ");
        }
        if !current.is_empty() && !current.ends_with("  ") {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.trim().is_empty() {
        lines.push(current);
    }
    lines
        .into_iter()
        .map(|line| Line::from(Span::styled(line, style)))
        .collect()
}

/// The Runs counts beside the tabs.
fn counts_text(model: &Model, wide: bool) -> Option<String> {
    let snapshot = model.snapshot.as_ref()?;
    let mut text = format!(
        "{} listed · {} need you",
        snapshot.listed.max(snapshot.need_you),
        snapshot.need_you
    );
    if wide {
        text.push_str(&format!(" · {} healthy open", snapshot.healthy_open));
    }
    Some(text)
}

// ---- the board ---------------------------------------------------------------

/// The board: the table (or cards), and the selected Run's summary or the
/// split with the events tail.
fn board(p: &mut Painter, model: &Model) -> (Geometry, Option<String>) {
    let theme = p.theme;
    let scope = if model.exceptions_only {
        "the Runs that need you"
    } else {
        "all open Runs"
    };
    let mut title = format!("YOUR FLEET · {scope} · {}", model.sort.words());
    if !model.find.is_empty() || model.typing == Typing::Find {
        title.push_str(&format!(" · find: {}", model.find));
    }
    if model.frozen() {
        title.push_str(" · order held");
    }
    let mut selector = format!("selector: {}", model.selector.as_deref().unwrap_or("none"));
    if p.area.width < TABLE_WIDTH {
        // Cards: the counts the tab bar has no room for, and the order.
        title = model.sort.words().to_string();
        if !model.find.is_empty() || model.typing == Typing::Find {
            title.push_str(&format!(" · find: {}", model.find));
        }
        if let Some(snapshot) = &model.snapshot {
            selector = format!(
                "{} need you · {}",
                snapshot.need_you,
                model.selector.as_deref().unwrap_or("all")
            );
        }
    }
    p.rule(Some(&title), Some(&selector));
    let Some(snapshot) = &model.snapshot else {
        let words = match &model.source {
            SourceState::ReadOnly { problem: Some(_) } => {
                "Nothing to show until the state directory can be read (above)."
            }
            _ => "loading…",
        };
        p.line(Line::raw(""));
        p.line(Line::styled(words, theme.role(Role::Quiet)));
        return (Geometry::default(), None);
    };
    let rows = model.board();
    if rows.is_empty() {
        p.line(Line::raw(""));
        for line in empty_board(model, snapshot.fleet.is_empty()) {
            p.line(line);
        }
        return (Geometry::default(), None);
    }
    let width = p.area.width;
    let cards = width < TABLE_WIDTH;
    let split = width >= SPLIT_WIDTH && p.area.height >= SPLIT_HEIGHT;
    let total = rows.len();
    let mut geometry = Geometry {
        row_height: if cards { 2 } else { 1 },
        ..Geometry::default()
    };
    if cards {
        let fit_rows = (p.left() / 2) as usize;
        geometry.board_top = Some(p.y);
        geometry.board_rows = fit_rows.max(1);
        let start = model.offset.min(total.saturating_sub(1));
        for (i, row) in rows.iter().enumerate().skip(start).take(fit_rows) {
            let selected = model.selected.as_deref() == Some(row.run_id());
            for line in card(model, &row.summary, selected, &theme, p.inner_w()) {
                p.line(line);
            }
            let _ = i;
        }
        let end = (start + fit_rows).min(total);
        return (
            geometry,
            Some(rows_text(start, end, total, snapshot.more, &theme)),
        );
    }
    let wide = width >= WIDE_WIDTH;
    p.line(header_line(wide, &theme));
    let pane = if split {
        // The split takes about three fifths of what is left.
        p.left().saturating_sub(1) * 3 / 5
    } else {
        3
    };
    let fit_rows = p.left().saturating_sub(pane) as usize;
    geometry.board_top = Some(p.y);
    geometry.board_rows = fit_rows.max(1);
    let start = model.offset.min(total.saturating_sub(1));
    for row in rows.iter().skip(start).take(fit_rows) {
        let selected = model.selected.as_deref() == Some(row.run_id());
        p.line(row_line(
            model,
            row.summary.clone(),
            row.rate.as_ref(),
            (selected, model.is_marked(row.run_id())),
            wide,
            &theme,
        ));
    }
    p.y = p.y.max(geometry.board_top.unwrap_or(p.y) + fit_rows as u16);
    let end = (start + fit_rows).min(total);
    let rows_rule = rows_text(start, end, total, snapshot.more, &theme);
    let selected = model.selected_run();
    if split {
        split_pane(
            p,
            model,
            selected.map(|row| (&row.summary, row.rate.as_ref())),
        );
        (geometry, Some(rows_rule))
    } else {
        p.rule(Some(&rows_rule), None);
        if let Some(row) = selected {
            for line in summary_lines(model, &row.summary, row.rate.as_ref(), &theme) {
                p.line(line);
            }
        }
        (geometry, None)
    }
}

/// `rows 1–14 of 212 · 198 more ↓`.
fn rows_text(start: usize, end: usize, total: usize, more: bool, theme: &Theme) -> String {
    let below = total.saturating_sub(end);
    let mut text = format!("rows {}–{end} of {total}", start + 1);
    if below > 0 {
        text.push_str(&format!(" · {below} more ↓"));
    }
    if more {
        text.push_str(" · more load as you scroll");
    }
    match theme.glyphs {
        Glyphs::Unicode => text,
        Glyphs::Ascii => text.replace('–', "-").replace('↓', "v"),
    }
}

fn empty_board(model: &Model, no_fleet: bool) -> Vec<Line<'static>> {
    let lines: Vec<String> = if !model.find.is_empty() {
        vec![format!(
            "  No loaded Run matches \"{}\". esc clears the find.",
            model.find
        )]
    } else if model.exceptions_only {
        vec![
            "  No Runs need you: no Anomalies and no held, silent or stale statuses.".into(),
            "  x shows every open Run.".into(),
        ]
    } else if let Some(selector) = &model.selector {
        vec![format!(
            "  No Runs carry {selector}. / changes the Selector."
        )]
    } else if no_fleet {
        vec![
            "  No Agent Instances registered yet. Register one with:".into(),
            "    hekma agent register <name> --kind <kind>".into(),
            String::new(),
            "  Runs opened by anything else show up here as they start.".into(),
        ]
    } else {
        vec![
            "  No open Runs. A Run shows up here as it starts:".into(),
            "    hekma agent start <name>".into(),
        ]
    };
    lines.into_iter().map(Line::from).collect()
}

const RUN_W: usize = 15;
const KIND_W: usize = 10;
const CONTROL_W: usize = 11;
const STATUS_W: usize = 9;
const ANOMALY_W: usize = 15;
const METER_W: usize = 17;
const RATE_W: usize = 9;

fn header_line(wide: bool, theme: &Theme) -> Line<'static> {
    let mut text = format!("  {} ", cell("RUN", RUN_W, theme));
    if wide {
        text.push_str(&format!("{} ", cell("KIND", KIND_W, theme)));
    }
    text.push_str(&format!(
        "{} {} {} ",
        cell("CONTROL", CONTROL_W, theme),
        cell("STATUS", STATUS_W, theme),
        cell("ANOMALIES", ANOMALY_W, theme)
    ));
    if wide {
        text.push_str(&format!(
            "{} {} LEFT",
            cell("BUDGET (tightest)", METER_W, theme),
            cell_right("TOK/S, 60 s", RATE_W + 2, theme)
        ));
    } else {
        text.push_str("BUDGET (tightest)");
    }
    Line::styled(text, theme.role(Role::Quiet))
}

/// The status word with its mark (`‖ held`).
fn status_spans(status: &str, width: usize, theme: &Theme) -> Span<'static> {
    let word = status_word(status, theme);
    Span::styled(cell(&word.content, width, theme), word.style)
}

/// A status's mark and word, unpadded, for a line that goes on after it.
fn status_word(status: &str, theme: &Theme) -> Span<'static> {
    let text = match status_mark(status) {
        Some(mark) => format!("{} {status}", theme.mark(mark)),
        None => status.to_string(),
    };
    Span::styled(text, theme.role(status_role(status)))
}

/// A meter's cells: the fill, the empty track, the tick, the overflow cell
/// and the percent.
fn meter_spans(used: u64, limit: u64, theme: &Theme) -> Vec<Span<'static>> {
    let reading = reading(used, limit);
    let glyphs = theme.glyphs;
    vec![
        Span::styled(
            glyphs.fill().repeat(reading.filled),
            theme.role(reading.role),
        ),
        Span::styled(
            glyphs.track().repeat(10 - reading.filled),
            theme.role(Role::Quiet),
        ),
        Span::raw(glyphs.tick()),
        if reading.over {
            Span::styled(glyphs.fill(), theme.role(Role::Bad))
        } else {
            Span::raw(" ")
        },
        Span::raw(" "),
        Span::styled(reading.percent, theme.role(reading.role)),
    ]
}

/// The burn rate's figure (`≈ 1.2k`), or `—`.
fn rate_text(rate: Option<&RunRate>, status: RunStatus, theme: &Theme) -> String {
    match rate {
        Some(rate) if matches!(status, RunStatus::Active | RunStatus::Silent) => {
            format!("{} {}", theme.approx(), per_sec(rate.tokens_per_sec_milli))
        }
        _ => theme.dash().to_string(),
    }
}

/// Tokens a second from thousandths (`1.2k`, `840`, `0.4`).
pub(crate) fn per_sec(milli: u64) -> String {
    if milli < 10_000 {
        let tenths = milli / 100;
        if tenths.is_multiple_of(10) {
            format!("{}", tenths / 10)
        } else {
            format!("{}.{}", tenths / 10, tenths % 10)
        }
    } else {
        short_count(milli / 1000)
    }
}

/// A token count in three figures (`208M`, `8.0M`, `88.4k`, `840`).
pub(crate) fn short_count(n: u64) -> String {
    const UNITS: [(u64, &str); 3] = [(1_000_000_000, "G"), (1_000_000, "M"), (1_000, "k")];
    for (scale, unit) in UNITS {
        if n >= scale {
            let tenths = n * 10 / scale;
            return if tenths >= 1000 {
                format!("{}{unit}", tenths / 10)
            } else {
                format!("{}.{}{unit}", tenths / 10, tenths % 10)
            };
        }
    }
    n.to_string()
}

/// A limit's amount: a short token count, or dollars through the engine's
/// currency module.
fn amount_short(limit: &LimitUse, value: u64) -> String {
    match limit.dimension {
        hekma_engine::BreachDimension::Tokens => short_count(value),
        // An estimate, said beside the figure (top has no column header
        // over every place a figure lands).
        hekma_engine::BreachDimension::Dollars => {
            format!("est. {}", amount_text(limit.dimension, value))
        }
    }
}

/// What is left of a limit (`88.0M left`), or by how much it was passed.
fn left_short(limit: &LimitUse) -> String {
    if limit.is_over() {
        format!("over {}", amount_short(limit, limit.over_by()))
    } else {
        format!("{} left", amount_short(limit, limit.left()))
    }
}

fn kind_of(model: &Model, summary: &RunSummary) -> String {
    let instance = summary
        .record
        .instance
        .as_deref()
        .filter(|_| summary.record.process_owner);
    instance
        .and_then(|name| {
            model
                .snapshot
                .as_ref()?
                .fleet
                .iter()
                .find(|entry| entry.name.as_str() == name)
        })
        .map(|entry| entry.kind.clone())
        .unwrap_or_else(|| "—".to_string())
}

fn row_line(
    model: &Model,
    summary: RunSummary,
    rate: Option<&RunRate>,
    (selected, marked): (bool, bool),
    wide: bool,
    theme: &Theme,
) -> Line<'static> {
    let ended = summary.record.status == RunStatus::Ended;
    let quiet = theme.role(Role::Quiet);
    let text_style = if ended { quiet } else { Style::new() };
    let pointer = if selected { theme.pointer() } else { " " };
    let mut spans = vec![Span::raw(format!(
        "{pointer}{}",
        if marked { "*" } else { " " }
    ))];
    spans.push(Span::styled(
        cell(&name_of(&summary, theme), RUN_W, theme) + " ",
        text_style,
    ));
    if wide {
        spans.push(Span::styled(
            cell(&theme.fold(&kind_of(model, &summary)), KIND_W, theme) + " ",
            text_style,
        ));
    }
    spans.push(Span::styled(
        cell(summary.record.control_depth.as_str(), CONTROL_W, theme) + " ",
        text_style,
    ));
    spans.push(status_spans(
        summary.record.status.as_str(),
        STATUS_W,
        theme,
    ));
    spans.push(Span::raw(" "));
    let anomalies = crate::cli::ps::anomalies_cell(&summary);
    let anomaly_style = if summary.record.anomalies.is_empty() {
        quiet
    } else {
        theme.role(Role::Bad)
    };
    spans.push(Span::styled(
        cell(&theme.fold(&anomalies), ANOMALY_W, theme) + " ",
        anomaly_style,
    ));
    let limit = tightest(&summary);
    match &limit {
        Some(limit) => spans.extend(meter_spans(limit.used, limit.limit, theme)),
        None => spans.push(Span::styled(
            cell(&format!("{} no limit", theme.dash()), METER_W, theme),
            quiet,
        )),
    }
    if wide {
        spans.push(Span::styled(
            format!(
                " {}",
                cell_right(
                    &rate_text(rate, summary.record.status, theme),
                    RATE_W + 2,
                    theme
                )
            ),
            text_style,
        ));
        let (left, style) = match &limit {
            Some(limit) if limit.is_over() => (left_short(limit), theme.role(Role::Bad)),
            Some(limit) => (amount_short(limit, limit.left()), text_style),
            None => (theme.dash().to_string(), quiet),
        };
        spans.push(Span::raw(" "));
        spans.push(Span::styled(left, style));
    }
    let line = Line::from(spans);
    if selected {
        line.patch_style(theme.selected())
    } else {
        line
    }
}

/// A two-line card at 60 to 79 columns.
fn card(
    model: &Model,
    summary: &RunSummary,
    selected: bool,
    theme: &Theme,
    width: u16,
) -> Vec<Line<'static>> {
    let name_w = 20;
    let pointer = if selected {
        format!("{} ", theme.pointer())
    } else {
        "  ".to_string()
    };
    let mut first = vec![
        Span::raw(pointer),
        Span::styled(
            cell(&name_of(summary, theme), name_w, theme) + "  ",
            theme.strong(Role::Text),
        ),
        status_spans(summary.record.status.as_str(), STATUS_W, theme),
    ];
    if !summary.record.anomalies.is_empty() {
        first.push(Span::styled(
            format!(
                " {} {}",
                theme.mark(Mark::Anomaly),
                theme.fold(&crate::cli::ps::anomalies_cell(summary))
            ),
            theme.role(Role::Bad),
        ));
    }
    let mut second = vec![Span::raw(format!(
        "  {}  ",
        cell(summary.record.control_depth.as_str(), name_w, theme)
    ))];
    match tightest(summary) {
        Some(limit) => {
            second.extend(meter_spans(limit.used, limit.limit, theme));
            second.push(Span::raw(format!("  {}", left_short(&limit))));
        }
        None => second.push(Span::styled(
            format!("{} no limit", theme.dash()),
            theme.role(Role::Quiet),
        )),
    }
    let _ = (model, width);
    let mut lines = vec![Line::from(first), Line::from(second)];
    if selected {
        lines = lines
            .into_iter()
            .map(|line| line.patch_style(theme.selected()))
            .collect();
    }
    lines
}

/// The selected Run in two lines (80 to 99 columns, or a short screen).
fn summary_lines(
    model: &Model,
    summary: &RunSummary,
    rate: Option<&RunRate>,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let dot = theme.dot();
    let mut first = vec![Span::styled(
        name_of(summary, theme),
        theme.strong(Role::Text),
    )];
    if let Some(limit) = tightest(summary) {
        first.push(Span::raw(format!(
            " {dot} {} of {} {} {dot} ",
            amount_short(&limit, limit.used),
            amount_short(&limit, limit.limit),
            limit_label(limit.dimension, limit.scope),
        )));
        let style = if limit.is_over() {
            theme.role(Role::Bad)
        } else {
            Style::new()
        };
        first.push(Span::styled(left_short(&limit), style));
    } else {
        first.push(Span::raw(format!(" {dot} no limit")));
    }
    first.push(Span::raw(format!(
        " {dot} {}",
        burn_words(model, rate, summary.record.status, theme)
    )));
    let second = if summary.record.anomalies.is_empty() {
        Line::from(Span::styled(
            format!(
                "{} {dot} {}",
                summary.record.run_id,
                summary.record.control_depth.as_str()
            ),
            theme.role(Role::Quiet),
        ))
    } else {
        Line::from(Span::styled(
            format!(
                "{} {}{}",
                theme.mark(Mark::Anomaly),
                theme.fold(&crate::cli::ps::anomalies_cell(summary)),
                still_running(summary)
            ),
            theme.role(Role::Bad),
        ))
    };
    vec![fold_line(Line::from(first), theme), second]
}

/// `, still running` when a breach's action lets the Run keep running.
fn still_running(summary: &RunSummary) -> &'static str {
    let warn_only = !summary.latched.is_empty()
        && summary
            .latched
            .iter()
            .all(|latched| latched.action.as_str() == "warn");
    if warn_only && summary.record.status == RunStatus::Active {
        ", still running"
    } else {
        ""
    }
}

/// The burn rate in words: `≈ 1.2k tok/s, 60 s average`, `—` with an
/// honest reason.
fn burn_words(model: &Model, rate: Option<&RunRate>, status: RunStatus, theme: &Theme) -> String {
    if let Some(snapshot) = &model.snapshot {
        if let RateSupport::Unavailable(version) = &snapshot.rate {
            return format!(
                "{} not reported by this host (hekma {version})",
                theme.dash()
            );
        }
    }
    match rate {
        Some(rate) if matches!(status, RunStatus::Active | RunStatus::Silent) => format!(
            "{} {} tok/s, 60 s average",
            theme.approx(),
            per_sec(rate.tokens_per_sec_milli)
        ),
        _ => format!("{} tok/s", theme.dash()),
    }
}

/// The 100x28-and-up split: the selected Run on the left, the events tail
/// on the right.
fn split_pane(p: &mut Painter, model: &Model, selected: Option<(&RunSummary, Option<&RunRate>)>) {
    let theme = p.theme;
    let j = joins(&theme);
    let left_w = (p.area.width - 2) * 52 / 100;
    let mid = p.area.x + 1 + left_w;
    let top = p.y;
    let name = selected
        .map(|(summary, _)| name_of(summary, &theme))
        .unwrap_or_default();
    let events_title = match &model.selector {
        Some(selector) => format!("EVENTS · {selector} · newest first"),
        None => "EVENTS · all Runs · newest first".to_string(),
    };
    p.rule(Some(&name), None);
    hline(
        p.buf,
        Rect::new(mid, top, p.area.right() - mid, 1),
        top,
        (j.down, j.right),
        Some(&events_title),
        None,
        &theme,
    );
    let bottom = p.end();
    for y in top + 1..bottom {
        p.buf
            .set_string(mid, y, theme.border().vertical_left, Style::new());
    }
    p.footer_joins.push(mid);
    let left_area = Rect::new(p.x(), top + 1, mid - p.x() - 1, bottom - top - 1);
    if let Some((summary, rate)) = selected {
        let lines = run_card(model, summary, rate, &theme);
        draw_lines(p.buf, left_area, lines);
    }
    let right_area = Rect::new(mid + 2, top + 1, p.area.right() - mid - 4, bottom - top - 1);
    let events: Vec<&EventLine> = model.events.iter().collect();
    draw_lines(
        p.buf,
        right_area,
        event_lines(model, &events, true, &theme, right_area.width),
    );
    p.y = bottom;
}

fn draw_lines(buf: &mut Buffer, area: Rect, lines: Vec<Line<'static>>) {
    for (i, line) in lines.into_iter().enumerate().take(area.height as usize) {
        buf.set_line(area.x, area.y + i as u16, &line, area.width);
    }
}

/// The selected Run's card in the split.
fn run_card(
    model: &Model,
    summary: &RunSummary,
    rate: Option<&RunRate>,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let dot = theme.dot();
    let key = |k: &str| Span::styled(format!("{k:<10} "), theme.role(Role::Quiet));
    let mut lines = vec![
        Line::from(vec![
            key("RUN"),
            Span::raw(summary.record.run_id.to_string()),
        ]),
        Line::from(vec![
            key("CONTROL"),
            Span::raw(match &summary.custody {
                Some(custody) => format!(
                    "{} {dot} custody {}",
                    summary.record.control_depth.as_str(),
                    crate::cli::ps::custody_cell(Some(custody))
                ),
                None => summary.record.control_depth.as_str().to_string(),
            }),
        ]),
        Line::from(vec![
            key("STATUS"),
            status_word(summary.record.status.as_str(), theme),
            Span::raw(format!(
                " {dot} changed {}",
                super::source::clock_of(&summary.record.updated_at)
            )),
        ]),
    ];
    if !summary.record.anomalies.is_empty() {
        lines.push(Line::from(vec![
            key("ANOMALY"),
            Span::styled(
                format!(
                    "{} {}{}",
                    theme.mark(Mark::Anomaly),
                    crate::cli::ps::anomalies_cell(summary),
                    still_running(summary)
                ),
                theme.role(Role::Bad),
            ),
        ]));
    }
    if let Some(budget) = &summary.budget {
        let action = budget.effective_action.as_str();
        let source = match &budget.sources.breach_action {
            LimitSource::Policy(name) => format!(" (from Policy {name})"),
            LimitSource::Default => " (from the default Policy)".to_string(),
            _ => String::new(),
        };
        lines.push(Line::from(vec![
            key("ON BREACH"),
            Span::raw(format!("{action}{source}")),
        ]));
    }
    if !summary.labels.is_empty() {
        let labels: Vec<String> = summary
            .labels
            .iter()
            .map(|label| format!("{}={} ({})", label.key, label.value, label.source.as_str()))
            .collect();
        lines.push(Line::from(vec![
            key("LABELS"),
            Span::raw(labels.join(&format!(" {dot} "))),
        ]));
    }
    lines.push(Line::raw(""));
    lines.extend(budget_lines(summary, theme, 60));
    lines.push(Line::from(vec![
        Span::styled(format!("{:<LABEL_W$}", "burn"), theme.role(Role::Quiet)),
        Span::raw(burn_words(model, rate, summary.record.status, theme)),
    ]));
    lines
        .into_iter()
        .map(|line| fold_line(line, theme))
        .collect()
}

/// One line per configured limit: its name, meter, used of limit and what
/// is left; `— no limit` when none is set.
fn budget_lines(summary: &RunSummary, theme: &Theme, width: u16) -> Vec<Line<'static>> {
    let uses = summary
        .budget
        .as_ref()
        .map(|budget| {
            budget.view.limit_uses_with(&ScopeUsage::of_run(
                &summary.usage,
                summary.cumulative_usage.as_ref(),
            ))
        })
        .unwrap_or_default();
    if uses.is_empty() {
        return vec![Line::from(vec![
            Span::styled(format!("{:<LABEL_W$}", "budget"), theme.role(Role::Quiet)),
            Span::styled(
                format!("{} no limit", theme.dash()),
                theme.role(Role::Quiet),
            ),
        ])];
    }
    uses.iter()
        .map(|limit| {
            let mut spans = vec![Span::styled(
                format!("{:<LABEL_W$}", limit_label(limit.dimension, limit.scope)),
                theme.role(Role::Quiet),
            )];
            spans.extend(meter_spans(limit.used, limit.limit, theme));
            if width >= 62 {
                spans.push(Span::raw(format!(
                    "  {} of {}  ",
                    amount_short(limit, limit.used),
                    amount_short(limit, limit.limit)
                )));
            } else {
                spans.push(Span::raw("  "));
            }
            let style = if limit.is_over() {
                theme.role(Role::Bad)
            } else {
                Style::new()
            };
            spans.push(Span::styled(left_short(limit), style));
            Line::from(spans)
        })
        .collect()
}

/// The events tail, newest first: the time, the kind and the subject, then
/// what happened on its own line when there is something to say.
fn event_lines(
    model: &Model,
    events: &[&EventLine],
    subject: bool,
    theme: &Theme,
    width: u16,
) -> Vec<Line<'static>> {
    if events.is_empty() {
        let text = if model.source.is_live() {
            "No events yet. New ones show here as they happen."
        } else {
            "Live events need a Service Host, and none is running."
        };
        return wrap_lines(text, width, theme.role(Role::Quiet));
    }
    let mut lines = Vec::new();
    for event in events {
        let mut spans = vec![
            Span::styled(
                format!("{:<10}", event.time.trim_end_matches('Z')),
                theme.role(Role::Quiet),
            ),
            Span::raw(format!("{:<15}", event.kind)),
        ];
        let detail = theme.fold(&event.detail);
        // Without a subject the detail rides the event's line when it
        // fits, and gets its own line when the pane is too narrow for it.
        let own_line = subject || 25 + width_of(&detail) > width as usize;
        if subject {
            spans.push(Span::raw(event_subject(model, event)));
        } else if !own_line {
            spans.push(Span::raw(detail.clone()));
        }
        lines.push(Line::from(spans));
        if own_line && !event.detail.is_empty() {
            lines.push(Line::from(Span::styled(
                format!(
                    "{:<indent$}{detail}",
                    "",
                    indent = if subject { 25 } else { 10 }
                ),
                theme.role(Role::Quiet),
            )));
        }
    }
    lines
}

/// What an event line names: the Run's board name when the board has the
/// Run, a short id for any other Run, else the agent or subject.
fn event_subject(model: &Model, event: &EventLine) -> String {
    if let Some(run_id) = &event.run_id {
        let row = model
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.runs.iter().find(|row| row.run_id() == run_id));
        if let Some(row) = row {
            return run_name(&row.summary);
        }
        if event.subject == *run_id {
            let tail: String = run_id
                .chars()
                .rev()
                .take(8)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            return format!("…{tail}");
        }
    }
    event.subject.clone()
}

// ---- the Run detail ------------------------------------------------------------

fn detail(p: &mut Painter, model: &Model) {
    let theme = p.theme;
    let dot = theme.dot();
    let id = model.detail.clone().unwrap_or_default();
    let Some(detail) = &model.detail_data else {
        p.line(Line::raw(id));
        p.rule(None, None);
        p.line(Line::styled("loading…", theme.role(Role::Quiet)));
        return;
    };
    let open = match &detail.data {
        DetailData::Open(open) => open,
        DetailData::Compacted(compacted) => {
            p.line(Line::raw(compacted.run_id.clone()));
            p.rule(None, None);
            p.line(Line::from(vec![
                Span::styled("! ", theme.strong(Role::Warn)),
                Span::raw("This Run was compacted past the retention window. Its kept summary:"),
            ]));
            p.line(Line::raw(""));
            let rows = [
                (
                    "ended",
                    format!("{} ({})", compacted.ended_at, compacted.end_cause),
                ),
                ("control", compacted.control_depth.clone()),
                (
                    "tokens",
                    format!(
                        "in {} {dot} out {} {dot} cached {}",
                        short_count(compacted.input_tokens),
                        short_count(compacted.output_tokens),
                        short_count(compacted.cached_tokens)
                    ),
                ),
                ("opened", compacted.created_at.clone()),
                ("compacted", compacted.compacted_at.clone()),
            ];
            for (key, value) in rows {
                p.line(Line::from(vec![
                    Span::styled(format!("{key:<11}"), theme.role(Role::Quiet)),
                    Span::raw(value),
                ]));
            }
            return;
        }
        DetailData::Gone => {
            p.line(Line::raw(id));
            p.rule(None, None);
            p.line(Line::from(vec![
                Span::styled("! ", theme.strong(Role::Warn)),
                Span::raw("No Run has this id any more. esc goes back to the board."),
            ]));
            return;
        }
        DetailData::Failed(why) => {
            p.line(Line::raw(id));
            p.rule(None, None);
            for line in wrap_lines(&format!("! {why}"), p.inner_w(), theme.role(Role::Warn)) {
                p.line(line);
            }
            return;
        }
    };
    let record = &open.view.record;
    let row = model.detail_row();
    let mut head = vec![status_word(record.status.as_str(), &theme)];
    let mut words = format!(" {dot} {}", record.control_depth.as_str());
    if let Some(custody) = &open.view.custody {
        words.push_str(&format!(
            " {dot} custody {}",
            crate::cli::ps::custody_cell(Some(custody))
        ));
    }
    if let Some(row) = row {
        let kind = kind_of(model, &row.summary);
        if kind != "—" {
            words.push_str(&format!(" {dot} {kind}"));
        }
    }
    head.push(Span::raw(words));
    let seen = open
        .view
        .last_activity_at
        .as_deref()
        .unwrap_or(&record.updated_at);
    let w = p.inner_w();
    p.line(fold_line(
        spread(
            head,
            vec![Span::raw(format!(
                "last seen {}",
                super::source::clock_of(seen)
            ))],
            w,
        ),
        &theme,
    ));
    p.line(spread(
        vec![Span::raw(record.run_id.to_string())],
        vec![Span::styled("esc back", theme.strong(Role::Text))],
        w,
    ));
    if let Some(verbs) = open.verbs.as_ref().filter(|_| !model.read_only) {
        for line in verb_lines(verbs, &theme) {
            p.line(fold_line(line, &theme));
        }
    }
    if record.status == RunStatus::Ended {
        let at = record.ended_at.as_deref().unwrap_or("-");
        let cause = record
            .end_cause
            .as_ref()
            .map(|cause| format!(" ({})", cause.as_str()))
            .unwrap_or_default();
        p.line(Line::from(vec![
            Span::styled(
                format!("{} ", theme.mark(Mark::Ended)),
                theme.role(Role::Quiet),
            ),
            Span::raw(format!(
                "This Run ended at {at}{cause}. Its figures no longer move."
            )),
        ]));
    }
    if !record.anomalies.is_empty() {
        p.rule(Some("ANOMALIES"), None);
        for line in anomaly_lines(open, row.map(|row| &row.summary), &theme) {
            p.line(line);
        }
    }
    let split = p.area.width >= SPLIT_WIDTH && p.area.height >= SPLIT_HEIGHT;
    let mut budget: Vec<Line<'static>> = match row {
        Some(row) => budget_lines(&row.summary, &theme, p.inner_w()),
        None => vec![Line::styled(
            "the budget shows once the Run is on the board again",
            theme.role(Role::Quiet),
        )],
    };
    if let Some(budget_view) = row.and_then(|row| row.summary.budget.as_ref()) {
        let source = match &budget_view.sources.breach_action {
            LimitSource::Policy(name) => format!(" {dot} from Policy {name}"),
            LimitSource::Default => format!(" {dot} from the default Policy"),
            LimitSource::Run => format!(" {dot} set on the Run"),
            LimitSource::Caller => format!(" {dot} set by its Caller"),
            LimitSource::Instance => format!(" {dot} set on the agent"),
            LimitSource::Unset => String::new(),
        };
        budget.push(Line::from(vec![
            Span::styled(
                format!("{:<LABEL_W$}", "on breach"),
                theme.role(Role::Quiet),
            ),
            Span::raw(format!("{}{source}", budget_view.effective_action.as_str())),
        ]));
    }
    budget.push(Line::from(vec![
        Span::styled(format!("{:<LABEL_W$}", "burn"), theme.role(Role::Quiet)),
        Span::raw(burn_words(model, open.rate.as_ref(), record.status, &theme)),
    ]));
    if let Some(projection) = open.rate.as_ref().and_then(|rate| rate.projection.as_ref()) {
        if record.status == RunStatus::Active {
            budget.push(Line::from(vec![
                Span::styled(
                    format!("{:<LABEL_W$}", "at this rate"),
                    theme.role(Role::Quiet),
                ),
                Span::raw(projection_words(projection, &theme)),
            ]));
        }
    }
    let usage = usage_lines(open, &theme);
    let owner = record.instance.as_deref().filter(|_| record.process_owner);
    let run_id = record.run_id.to_string();
    let events: Vec<&EventLine> = model.events_for(&run_id, owner).collect();
    let log = open.log.as_ref().filter(|_| !model.read_only);
    if split {
        let j = joins(&theme);
        let mid = p.area.x + 1 + (p.area.width - 2) * 2 / 3;
        let top = p.y;
        p.rule(Some("BUDGET"), None);
        hline(
            p.buf,
            Rect::new(mid, top, p.area.right() - mid, 1),
            top,
            (j.down, j.right),
            Some("USAGE"),
            None,
            &theme,
        );
        let rows = budget.len().max(usage.len()) as u16;
        let rows = rows.min(p.left().saturating_sub(4));
        draw_lines(p.buf, Rect::new(p.x(), p.y, mid - p.x() - 1, rows), budget);
        draw_lines(
            p.buf,
            Rect::new(mid + 2, p.y, p.area.right() - mid - 4, rows),
            usage,
        );
        for y in top + 1..top + 1 + rows {
            p.buf
                .set_string(mid, y, theme.border().vertical_left, Style::new());
        }
        p.y += rows;
        let second = p.y;
        let bottom = p.end();
        match log {
            Some(log) => {
                p.rule(Some(&log_title(model)), None);
                p.buf.set_string(mid, second, j.cross, Style::new());
                hline(
                    p.buf,
                    Rect::new(mid, second, p.area.right() - mid, 1),
                    second,
                    (j.cross, j.right),
                    Some("EVENTS · this Run"),
                    None,
                    &theme,
                );
                for y in second + 1..bottom {
                    p.buf
                        .set_string(mid, y, theme.border().vertical_left, Style::new());
                }
                p.footer_joins.push(mid);
                let height = bottom.saturating_sub(second + 1);
                draw_lines(
                    p.buf,
                    Rect::new(p.x(), second + 1, mid - p.x() - 1, height),
                    log_lines(log, height as usize, &theme),
                );
                let area = Rect::new(mid + 2, second + 1, p.area.right() - mid - 4, height);
                draw_lines(
                    p.buf,
                    area,
                    event_lines(model, &events, false, &theme, area.width),
                );
            }
            None => {
                p.rule(Some("EVENTS · this Run · newest first"), None);
                p.buf.set_string(mid, second, j.up, Style::new());
                let w = p.inner_w();
                for line in event_lines(model, &events, false, &theme, w) {
                    p.line(line);
                }
            }
        }
        p.y = bottom;
        return;
    }
    p.rule(Some("BUDGET"), None);
    for line in budget {
        p.line(line);
    }
    if p.left() > 3 {
        p.rule(Some("EVENTS · this Run · newest first"), None);
        let room = if log.is_some() {
            p.left() / 2
        } else {
            p.left()
        } as usize;
        let w = p.inner_w();
        for line in event_lines(model, &events, false, &theme, w)
            .into_iter()
            .take(room)
        {
            p.line(line);
        }
    }
    if let Some(log) = log {
        if p.left() > 2 {
            p.rule(Some(&log_title(model)), None);
            let room = p.left() as usize;
            for line in log_lines(log, room, &theme) {
                p.line(line);
            }
        }
    }
}

fn log_title(model: &Model) -> String {
    if model.remote.is_some() {
        "LOG · not available remotely".to_string()
    } else {
        "LOG · read from this machine's disk".to_string()
    }
}

fn log_lines(log: &LogPane, room: usize, theme: &Theme) -> Vec<Line<'static>> {
    match log {
        // A remote host's agent log is on the host's disk: say so, in
        // lines short enough for the pane.
        LogPane::Unreadable(why) if why == super::source::REMOTE_LOG => [
            "The agent's log is a file on the host's own disk,",
            "and this view is remote (--host), so it is not shown.",
            "On the host, hekma agent logs reads it.",
        ]
        .into_iter()
        .map(|line| Line::styled(line, theme.role(Role::Quiet)))
        .collect(),
        LogPane::Unreadable(why) => vec![Line::styled(
            format!("the log could not be read: {why}"),
            theme.role(Role::Quiet),
        )],
        LogPane::Lines(lines) if lines.is_empty() => vec![Line::styled(
            "the agent has written nothing yet",
            theme.role(Role::Quiet),
        )],
        LogPane::Lines(lines) => {
            let skip = lines.len().saturating_sub(room);
            lines
                .iter()
                .skip(skip)
                .map(|line| {
                    Line::from(vec![
                        Span::styled(
                            format!(
                                "{:<10}",
                                super::source::clock_of(&line.at).trim_end_matches('Z')
                            ),
                            theme.role(Role::Quiet),
                        ),
                        Span::styled(
                            format!("{:<6}", stream_word(&line.stream)),
                            theme.role(Role::Quiet),
                        ),
                        Span::raw(line.text.replace(['\t', '\r'], " ")),
                    ])
                })
                .collect()
        }
    }
}

/// A log line's stream in a word (`out`, `err`, `hekma`).
fn stream_word(stream: &hekma_engine::LogStream) -> &'static str {
    match stream.as_str() {
        "agent-out" => "out",
        "agent-err" => "err",
        _ => "hekma",
    }
}

fn anomaly_lines(
    open: &OpenDetail,
    summary: Option<&RunSummary>,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for anomaly in &open.view.record.anomalies {
        let name = anomaly.as_str();
        let mut words = String::new();
        if *anomaly == hekma_engine::Anomaly::Breach {
            match &open.latched_since {
                Some(latched) if !latched.is_empty() => {
                    let parts: Vec<String> = latched
                        .iter()
                        .map(|latched| {
                            format!(
                                "{} {} since {}",
                                limit_label(latched.dimension, latched.scope),
                                latched.action.as_str(),
                                super::source::clock_of(&latched.since)
                            )
                        })
                        .collect();
                    words = parts.join(", ");
                }
                Some(_) => {}
                None => words = "when it latched is not reported by this host".to_string(),
            }
            if let Some(summary) = summary {
                words.push_str(still_running(summary));
            }
        }
        lines.push(Line::from(vec![
            Span::styled(
                format!("{} {:<16}", theme.mark(Mark::Anomaly), name),
                theme.role(Role::Bad),
            ),
            Span::raw(words),
        ]));
    }
    lines
}

fn usage_lines(open: &OpenDetail, theme: &Theme) -> Vec<Line<'static>> {
    let usage = &open.view.usage;
    let key = |k: &str| Span::styled(format!("{k:<11}"), theme.role(Role::Quiet));
    vec![
        Line::from(vec![
            key("in"),
            Span::raw(format!("{} tok", short_count(usage.input_tokens))),
        ]),
        Line::from(vec![
            key("out"),
            Span::raw(format!("{} tok", short_count(usage.output_tokens))),
        ]),
        Line::from(vec![
            key("cached"),
            Span::raw(
                usage
                    .cached_tokens
                    .map(|cached| format!("{} tok", short_count(cached)))
                    .unwrap_or_else(|| theme.dash().to_string()),
            ),
        ]),
        Line::from(vec![
            key("children"),
            Span::raw(format!("{} open", open.view.open_children)),
        ]),
    ]
}

/// When the burn rate reaches the tightest token limit.
fn projection_words(projection: &hekma_engine::RateProjection, theme: &Theme) -> String {
    let limit = match projection.dimension.as_str() {
        "tokens_cumulative" => "cumulative token limit",
        _ => "per-run token limit",
    };
    if projection.secs_to_limit == 0 {
        format!("at the {limit} already")
    } else {
        format!(
            "{} {} to the {limit}",
            theme.approx(),
            duration_words(projection.secs_to_limit)
        )
    }
}

/// `29 h`, `14 min`, `40 s`.
pub(crate) fn duration_words(secs: u64) -> String {
    match secs {
        s if s >= 172_800 => format!("{} days", s / 86_400),
        s if s >= 7_200 => format!("{} h", s / 3_600),
        s if s >= 120 => format!("{} min", s / 60),
        s => format!("{s} s"),
    }
}

// ---- the other tabs --------------------------------------------------------------

fn loading(p: &mut Painter) {
    let quiet = p.theme.role(Role::Quiet);
    p.line(Line::raw(""));
    p.line(Line::styled("loading…", quiet));
}

fn fleet(p: &mut Painter, model: &Model) {
    let theme = p.theme;
    p.rule(Some("FLEET · Agent Instances"), None);
    let Some(snapshot) = &model.snapshot else {
        return loading(p);
    };
    if snapshot.fleet.is_empty() {
        p.line(Line::raw(""));
        p.line(Line::raw(
            "  No Agent Instances registered yet. Register one with:",
        ));
        p.line(Line::raw("    hekma agent register <name> --kind <kind>"));
        return;
    }
    let wide = p.area.width >= WIDE_WIDTH;
    let mut header = format!(
        "{} {} {} {} {} ",
        cell("NAME", 16, &theme),
        cell("KIND", 12, &theme),
        cell("STATE", 12, &theme),
        cell("RESTARTS", 8, &theme),
        cell("BUDGET (tightest)", METER_W, &theme),
    );
    header.push_str(&cell("LEFT", 18, &theme));
    if wide {
        header = format!("{header}   METERING");
    }
    p.line(Line::styled(header, theme.role(Role::Quiet)));
    for entry in snapshot.fleet.iter().skip(model.list_offset) {
        p.line(fleet_line(entry, wide, &theme));
    }
}

fn fleet_line(entry: &FleetEntry, wide: bool, theme: &Theme) -> Line<'static> {
    let state = entry.state.as_str();
    let mut spans = vec![
        Span::raw(cell(entry.name.as_str(), 16, theme) + " "),
        Span::raw(cell(&entry.kind, 12, theme) + " "),
        status_spans(state, 12, theme),
        Span::raw(" "),
        Span::raw(cell(&entry.restart_count.to_string(), 8, theme) + " "),
    ];
    let uses = entry
        .budget
        .as_ref()
        .map(|budget| budget.limit_uses_with(&ScopeUsage::from(&entry.usage)))
        .unwrap_or_default();
    let left = match LimitUse::tightest_of(&uses) {
        Some(limit) => {
            spans.extend(meter_spans(limit.used, limit.limit, theme));
            left_short(&limit)
        }
        None => {
            spans.push(Span::styled(
                cell(&format!("{} no limit", theme.dash()), METER_W, theme),
                theme.role(Role::Quiet),
            ));
            theme.dash().to_string()
        }
    };
    spans.push(Span::raw(format!(" {}", cell(&left, 18, theme))));
    if wide {
        spans.push(Span::raw(format!("   {}", entry.metering_source)));
    }
    Line::from(spans)
}

fn policies(p: &mut Painter, model: &Model) {
    let theme = p.theme;
    p.rule(Some("POLICIES"), None);
    let Some(policies) = model.snapshot.as_ref().and_then(|s| s.policies.as_ref()) else {
        return loading(p);
    };
    if policies.is_empty() {
        p.line(Line::raw(""));
        p.line(Line::raw("  No Policies yet. Add one with:"));
        p.line(Line::raw(
            "    hekma policy set <name> --selector <key=value> --tokens-per-run <n>",
        ));
        return;
    }
    p.line(Line::styled(
        format!(
            "{} {} LIMITS",
            cell("NAME", 16, &theme),
            cell("SELECTOR", 24, &theme)
        ),
        theme.role(Role::Quiet),
    ));
    for policy in policies.iter().skip(model.list_offset) {
        p.line(policy_line(policy, &theme));
    }
}

fn policy_line(policy: &PolicyRecord, theme: &Theme) -> Line<'static> {
    let selector = policy
        .selector
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| "every Run".to_string());
    Line::from(vec![
        Span::styled(
            cell(&policy.name, 16, theme) + " ",
            theme.strong(Role::Text),
        ),
        Span::raw(cell(&selector, 24, theme) + " "),
        Span::raw(crate::cli::policy::limits_summary(&policy.limits)),
    ])
}

fn calls(p: &mut Painter, model: &Model) {
    let theme = p.theme;
    let Some(calls) = model.snapshot.as_ref().and_then(|s| s.calls.as_ref()) else {
        p.rule(Some("CALLS"), None);
        return loading(p);
    };
    if let Some(error) = &calls.error {
        p.rule(Some("CALLS"), None);
        for line in wrap_lines(&format!("! {error}"), p.inner_w(), theme.role(Role::Warn)) {
            p.line(line);
        }
        return;
    }
    if calls.problems.is_empty() && calls.recent.is_empty() {
        p.rule(Some("CALLS"), None);
        p.line(Line::raw(""));
        p.line(Line::raw(
            "  No calls recorded yet. Calls through the metering proxy show here.",
        ));
        return;
    }
    let header = Line::styled(
        format!(
            "{} {} {} {} {} IN/OUT tok",
            cell("TIME", 9, &theme),
            cell("RUN", 12, &theme),
            cell("MODEL", 16, &theme),
            cell("STATUS", 6, &theme),
            cell("OUTCOME", 20, &theme),
        ),
        theme.role(Role::Quiet),
    );
    let mut rows: Vec<(bool, &CallRecord)> = calls.problems.iter().map(|c| (true, c)).collect();
    rows.extend(calls.recent.iter().map(|c| (false, c)));
    let mut section = None;
    for (problem, call) in rows.into_iter().skip(model.list_offset) {
        if section != Some(problem) {
            section = Some(problem);
            let title = if problem {
                format!("CALLS · problems · {}", calls.problems.len())
            } else {
                "CALLS · newest first".to_string()
            };
            p.rule(Some(&title), None);
            p.line(header.clone());
        }
        p.line(call_line(call, problem, &theme));
    }
}

fn call_line(call: &CallRecord, problem: bool, theme: &Theme) -> Line<'static> {
    let id = call.run_id.as_str();
    let tail: String = id
        .chars()
        .rev()
        .take(10)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let outcome = if call.disposition.as_str() == "pass" {
        call.outcome.as_str().to_string()
    } else {
        format!("{} ({})", call.outcome.as_str(), call.disposition.as_str())
    };
    let tokens = match (call.input_tokens, call.output_tokens) {
        (None, None) => theme.dash().to_string(),
        (i, o) => format!(
            "{}/{}",
            i.map(short_count).unwrap_or_else(|| theme.dash().into()),
            o.map(short_count).unwrap_or_else(|| theme.dash().into())
        ),
    };
    let style = if problem {
        theme.role(Role::Warn)
    } else {
        Style::new()
    };
    Line::from(vec![
        Span::styled(
            cell(
                super::source::clock_of(&call.started_at).trim_end_matches('Z'),
                9,
                theme,
            ) + " ",
            theme.role(Role::Quiet),
        ),
        Span::raw(cell(&format!("…{tail}"), 12, theme) + " "),
        Span::raw(cell(call.model.as_deref().unwrap_or("-"), 16, theme) + " "),
        Span::styled(
            cell(
                &call
                    .status
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "-".into()),
                6,
                theme,
            ) + " ",
            style,
        ),
        Span::styled(cell(&outcome, 20, theme) + " ", style),
        Span::raw(tokens),
    ])
}

fn host(p: &mut Painter, model: &Model) {
    let theme = p.theme;
    p.rule(Some("SERVICE HOST"), None);
    let host_view = model.snapshot.as_ref().and_then(|s| s.host.as_ref());
    let Some(view) = host_view else {
        if model.source.is_live() || matches!(model.source, SourceState::Connecting { .. }) {
            return loading(p);
        }
        p.line(Line::raw(""));
        p.line(Line::raw(
            "  No Service Host is running, so there is nothing to show here.",
        ));
        p.line(Line::raw(
            "  hekma serve starts one; top moves to it as it starts.",
        ));
        return;
    };
    let host = &view.host;
    let text = |value: &serde_json::Value| -> String {
        match value {
            serde_json::Value::Null => theme.dash().to_string(),
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    };
    let dot = theme.dot();
    let mut rows: Vec<(&str, String)> = vec![
        ("pid", text(&host["pid"])),
        ("version", text(&host["hekma_version"])),
        ("handoff", {
            let mut words = text(&host["handoff"]);
            if host["handoff_chosen"].is_string() {
                words.push_str(&format!(" (chosen: {})", text(&host["handoff_chosen"])));
            }
            words
        }),
        ("handoff check", text(&host["handoff_check"])),
        ("shim", text(&host["shim"])),
        (
            "recovery",
            if host["recovery"].is_null() {
                "nothing to reconcile at start".to_string()
            } else {
                "reconciled what the previous host left (hekma events --kinds recovery)".to_string()
            },
        ),
    ];
    let proxy = &view.proxy;
    rows.push((
        "proxy",
        if proxy["running"].as_bool() == Some(true) {
            format!(
                "{} {dot} identity headers {}",
                text(&proxy["url"]),
                if proxy["identity_headers"].as_bool() == Some(true) {
                    "on"
                } else {
                    "off"
                }
            )
        } else {
            format!("not running: {}", text(&proxy["error"]))
        },
    ));
    let streams = &host["event_streams"];
    rows.push((
        "event streams",
        if streams.is_object() {
            let open = streams["open"].as_u64().unwrap_or(0);
            match streams["hold_remaining_secs"].as_u64() {
                Some(left) => format!(
                    "{open} open {dot} they keep this auto-started host up {} more (at most {} in all)",
                    hold_words(left),
                    hold_words(streams["hold_cap_secs"].as_u64().unwrap_or(0))
                ),
                None => format!("{open} open {dot} not holding the host up"),
            }
        } else {
            format!("{} (this host does not report its event streams)", theme.dash())
        },
    ));
    let features = view.version["features"]
        .as_array()
        .map(|features| {
            features
                .iter()
                .filter_map(|f| f.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|| "none listed (a host older than 0.13)".to_string());
    rows.push(("features", features));
    for (key, value) in rows.into_iter().skip(model.list_offset) {
        p.line(fold_line(
            Line::from(vec![
                Span::styled(format!("{key:<15}"), theme.role(Role::Quiet)),
                Span::raw(value),
            ]),
            &theme,
        ));
    }
}

/// `7 h 59 min`, `12 min`, `40 s`.
pub(crate) fn hold_words(secs: u64) -> String {
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    match (h, m) {
        (0, 0) => format!("{secs} s"),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

// ---- footer, help, too small -------------------------------------------------------

fn footer(model: &Model, width: u16, theme: &Theme) -> Line<'static> {
    if let Some(notice) = &model.notice {
        return fold_line(
            Line::from(vec![
                Span::styled("! ", theme.strong(Role::Warn)),
                Span::raw(notice.clone()),
            ]),
            theme,
        );
    }
    match model.typing {
        Typing::Find => {
            return Line::from(vec![
                Span::styled("find: ", theme.strong(Role::Text)),
                Span::raw(format!("{}_", model.find)),
                Span::styled("   enter keeps it · esc clears", theme.role(Role::Quiet)),
            ]);
        }
        Typing::Selector => {
            return Line::from(vec![
                Span::styled("selector: ", theme.strong(Role::Text)),
                Span::raw(format!("{}_", model.selector_draft)),
                Span::styled(
                    "   key=value[,key=value] · enter applies · empty clears · esc cancels",
                    theme.role(Role::Quiet),
                ),
            ]);
        }
        Typing::Nothing => {}
    }
    if let Some(done) = &model.done {
        return fold_line(
            Line::from(vec![
                Span::styled(format!("{} ", theme.glyphs.check()), theme.strong(Role::Ok)),
                Span::raw(done.clone()),
            ]),
            theme,
        );
    }
    if model.whole_selector {
        let selector = model.selector.as_deref().unwrap_or_default();
        return fold_line(
            Line::from(vec![
                Span::styled(
                    format!("* every Run matching {selector}"),
                    theme.strong(Role::Text),
                ),
                Span::styled(
                    " · p r h u d t w c v act on the host's whole set (asks first) · * or esc cancels",
                    theme.role(Role::Quiet),
                ),
            ]),
            theme,
        );
    }
    if !model.marks.is_empty() && model.detail.is_none() {
        let n = model.marks.len();
        return fold_line(
            Line::from(vec![
                Span::styled(format!("{n} marked"), theme.strong(Role::Text)),
                Span::styled(
                    " · p r h u d t w c act on them (asks first) · space unmarks · esc clears",
                    theme.role(Role::Quiet),
                ),
            ]),
            theme,
        );
    }
    let lost = matches!(model.source, SourceState::Lost { .. });
    let mut keys: Vec<&str> = if model.detail.is_some() {
        vec!["esc back", "? help", "q quit"]
    } else if model.tab != Tab::Runs {
        vec!["↑↓ scroll", "1–5 tabs", "? help", "q quit"]
    } else if width < TABLE_WIDTH {
        vec!["↑↓", "enter", "/", "? help", "q quit"]
    } else if width < WIDE_WIDTH {
        vec![
            "↑↓ move",
            "enter open",
            "/ selector",
            "s sort",
            "x exceptions",
            "? help",
            "q quit",
        ]
    } else {
        vec![
            "↑↓ move",
            "enter open",
            "/ selector",
            "f find",
            "s sort",
            "x exceptions only",
            if model.read_only {
                "Z clear ended"
            } else {
                "space mark"
            },
            if model.read_only {
                "? help"
            } else {
                "? keys, actions"
            },
            "q quit",
        ]
    };
    if lost {
        if model.detail.is_none()
            && model.tab == Tab::Runs
            && (TABLE_WIDTH..WIDE_WIDTH).contains(&width)
        {
            keys.retain(|key| !matches!(*key, "s sort" | "x exceptions"));
        }
        keys.insert(keys.len() - 2, "ctrl-r retry");
    }
    let text = keys.join(&format!(" {} ", theme.dot()));
    let text = match theme.glyphs {
        Glyphs::Unicode => text,
        Glyphs::Ascii => text.replace("↑↓", "jk").replace('–', "-"),
    };
    Line::styled(text, theme.role(Role::Quiet))
}

/// The key help: moving and viewing, then the actions (left out under
/// `--read-only`, which has none).
const HELP_VIEW: [&str; 11] = [
    "MOVE                                  VIEW",
    "↑ ↓  j k        move                  s   sort: attention, %, tok/s,",
    "PgUp PgDn  g G  page, first, last         newest, name",
    "enter           open the Run          x   exceptions only / all open",
    "esc             back, cancel          Z   clear ended Runs",
    "1–5             switch tab            m   mouse on/off",
    "",
    "FIND",
    "/   Selector, as --selector           f   find by name, id or the",
    "                                          end of an id",
    "",
];

const HELP_ACTIONS: [&str; 12] = [
    "ACT (ask first: only y confirms, enter never does)",
    "p  pause         d  drain           w  reject its calls",
    "t  stop (- + window)                c  close (no process)",
    "h  hold its calls                   v  reroute its calls",
    "b  budget, this Run only",
    "ACT AT ONCE (leave an undo line)",
    "r  resume        u  release         e  labels",
    "",
    "space  mark Runs for the next action   esc clears the marks",
    "*      the next action takes every Run the Selector matches",
    "Capitals never act. Quitting does not cancel what the host is doing.",
    "",
];

const HELP_READ_ONLY: [&str; 3] = [
    "--read-only: this view only reads, and every action key is off.",
    "hekma agent, hekma hold and hekma budget act on agents and Runs.",
    "",
];

const HELP_END: [&str; 1] = ["ctrl-r  read and reconnect now    ctrl-l  redraw    q  quit"];

fn help(buf: &mut Buffer, area: Rect, model: &Model, theme: &Theme) {
    let mut text: Vec<&str> = HELP_VIEW.to_vec();
    if model.read_only {
        text.extend(HELP_READ_ONLY);
    } else {
        text.extend(HELP_ACTIONS);
    }
    text.extend(HELP_END);
    let lines: Vec<Line<'static>> =
        text.iter()
            .map(|text| {
                let heading = !text.is_empty()
                    && text.split(" (").next().is_some_and(|head| {
                        head.chars().all(|c| c.is_ascii_uppercase() || c == ' ')
                    });
                let style = if heading {
                    theme.strong(Role::Text)
                } else {
                    Style::new()
                };
                let text = match theme.glyphs {
                    Glyphs::Unicode => (*text).to_string(),
                    Glyphs::Ascii => text.replace("↑ ↓", "up dn").replace('–', "-"),
                };
                Line::styled(text, style)
            })
            .collect();
    boxed(buf, area, theme, ("KEYS", "? or esc closes"), &lines, 72);
}

/// A box over the screen, centred, `width` wide at most, with `lines` in
/// it (cut to the screen).
fn boxed(
    buf: &mut Buffer,
    area: Rect,
    theme: &Theme,
    (title, right): (&str, &str),
    lines: &[Line<'static>],
    width: u16,
) {
    let width = width.min(area.width.saturating_sub(2));
    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    Clear.render(rect, buf);
    let set = theme.border();
    for y in rect.y + 1..rect.bottom() - 1 {
        buf.set_string(rect.x, y, set.vertical_left, Style::new());
        buf.set_string(rect.right() - 1, y, set.vertical_right, Style::new());
    }
    hline(
        buf,
        rect,
        rect.y,
        (set.top_left, set.top_right),
        Some(title),
        Some(right),
        theme,
    );
    hline(
        buf,
        rect,
        rect.bottom() - 1,
        (set.bottom_left, set.bottom_right),
        None,
        None,
        theme,
    );
    for (i, line) in lines
        .iter()
        .enumerate()
        .take(height.saturating_sub(2) as usize)
    {
        buf.set_line(
            rect.x + 2,
            rect.y + 1 + i as u16,
            line,
            width.saturating_sub(4),
        );
    }
}

// ---- actions -----------------------------------------------------------------

/// The dialog box's width on a screen `width` wide.
fn dialog_width(width: u16) -> u16 {
    76.min(width.saturating_sub(2))
}

/// A dialog over the screen.
fn overlay(buf: &mut Buffer, area: Rect, theme: &Theme, title: &str, lines: &[Line<'static>]) {
    boxed(
        buf,
        area,
        theme,
        (title, ""),
        lines,
        dialog_width(area.width),
    );
}

/// The in-flight queue, on the footer's rule: `1 in flight: stopping
/// pay-triage since 14:02:07Z (up to 30 s)`.
fn inflight_text(model: &Model, theme: &Theme) -> Option<String> {
    let first = model.inflight.first()?;
    let n = model.inflight.len();
    let text = if n == 1 {
        format!("1 in flight: {}", first.words())
    } else {
        format!("{n} in flight {} oldest: {}", theme.dot(), first.words())
    };
    Some(theme.fold(&text))
}

/// The detail's `keys here` and `not here` lines, from the host's verbs.
fn verb_lines(verbs: &hekma_engine::RunVerbs, theme: &Theme) -> Vec<Line<'static>> {
    let dot = theme.dot();
    let mut can = Vec::new();
    let mut cannot = Vec::new();
    for verb in Verb::ALL {
        if !verb.takes_a_set() {
            continue;
        }
        match verbs.get(verb.word()) {
            Some(availability) if availability.available => {
                can.push(format!("{} {}", verb.key(), verb.word()));
            }
            Some(availability) => cannot.push(format!(
                "{} {} ({})",
                verb.key(),
                verb.word(),
                availability.code.as_deref().unwrap_or("unavailable")
            )),
            None => {}
        }
    }
    can.push(format!("b budget {dot} e labels"));
    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!("{:<LABEL_W$}", "keys here"),
            theme.role(Role::Quiet),
        ),
        Span::raw(can.join(&format!(" {dot} "))),
    ])];
    if !cannot.is_empty() {
        lines.push(Line::from(vec![
            Span::styled(format!("{:<LABEL_W$}", "not here"), theme.role(Role::Quiet)),
            Span::styled(cannot.join(&format!(" {dot} ")), theme.role(Role::Quiet)),
        ]));
    }
    lines
}

/// A dialog's title and lines.
fn dialog_lines(
    model: &Model,
    dialog: &Dialog,
    theme: &Theme,
    width: u16,
) -> (String, Vec<Line<'static>>) {
    let w = dialog_width(width).saturating_sub(4);
    let quiet = theme.role(Role::Quiet);
    let warn = theme.strong(Role::Warn);
    let wrap = |text: &str, style: Style| wrap_full(&theme.fold(text), w, style);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let title = match dialog {
        Dialog::StartHost { action } => {
            lines.extend(wrap(
                &format!(
                    "To {} {}, top needs a running Service Host, and none is running. \
                     Nothing has been done yet.",
                    action.verb.word(),
                    action.target.words()
                ),
                Style::new(),
            ));
            lines.push(Line::raw(""));
            let dir = model.state_dir.as_deref().unwrap_or("this state directory");
            lines.extend(wrap(
                &format!("This starts a Service Host on {dir}. Continue? [y/N]"),
                theme.strong(Role::Text),
            ));
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                theme.fold("y starts it · n or esc cancels · enter does nothing"),
                quiet,
            ));
            "START A SERVICE HOST?".to_string()
        }
        Dialog::Planning { action } => {
            lines.push(Line::raw(theme.fold("asking the host what this would do…")));
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                theme.fold("nothing has been done yet · esc cancels"),
                quiet,
            ));
            dialog_title(action)
        }
        Dialog::Confirm {
            action,
            plan,
            changed,
            enter_hint,
        } => {
            if let Some(why) = changed {
                lines.extend(wrap(
                    &format!(
                        "! Changed since it was shown: {why}. Nothing was done; this is the \
                         new plan."
                    ),
                    warn,
                ));
                lines.push(Line::raw(""));
            }
            lines.extend(plan_lines(action.verb, plan, theme, w));
            if let Payload::Stop { window_secs } = action.payload {
                lines.push(Line::raw(""));
                lines.extend(wrap(
                    &format!(
                        "It gets {window_secs} s to finish its work, then it is stopped hard. \
                         - and + change the window."
                    ),
                    Style::new(),
                ));
            }
            lines.push(Line::raw(""));
            lines.extend(wrap(&format!("same as  {}", action.same_as()), quiet));
            lines.push(Line::raw(""));
            let reach = plan.reach();
            let (yes, no) = action.verb.answers();
            let yes = if reach > 1 || matches!(action.target, Target::Selector(_)) {
                format!("{} all {reach}", action.verb.word())
            } else {
                yes.to_string()
            };
            if *enter_hint {
                lines.extend(wrap(
                    &format!("enter does not confirm here: press y to {yes}, n to {no}"),
                    warn,
                ));
            } else {
                lines.push(Line::from(vec![
                    Span::styled("[y/N]  ", theme.strong(Role::Text)),
                    Span::raw(theme.fold(&format!("y {yes} · n or esc {no}"))),
                ]));
            }
            dialog_title(action)
        }
        Dialog::Budget(editor) => {
            lines.extend(budget_editor_lines(editor, theme, w));
            format!("BUDGET {} · this Run only", editor.run.name)
        }
        Dialog::Text {
            verb,
            run,
            text,
            error,
        } => {
            let (how, enter) = if *verb == Verb::Labels {
                (
                    "Type key=value to bind a label, -key to unbind one (spaces or commas \
                     between).",
                    "enter sets them at once, with an undo line · esc cancels",
                )
            } else {
                (
                    "Route its calls via <binding>/<route>; leave it empty to send them back \
                     to their own route.",
                    "enter shows the host's plan (asks first) · esc cancels",
                )
            };
            lines.extend(wrap(how, Style::new()));
            lines.push(Line::raw(""));
            lines.push(Line::from(vec![
                Span::styled("> ", theme.strong(Role::Text)),
                Span::raw(format!("{text}_")),
            ]));
            if let Some(error) = error {
                lines.push(Line::raw(""));
                lines.extend(wrap(&format!("! {error}"), theme.role(Role::Bad)));
            }
            lines.push(Line::raw(""));
            lines.push(Line::styled(theme.fold(enter), quiet));
            format!("{} {}", verb.word().to_uppercase(), run.name)
        }
        Dialog::Failed { title, message } => {
            lines.extend(wrap(message, Style::new()));
            lines.push(Line::raw(""));
            lines.push(Line::styled("esc or enter closes", quiet));
            title.clone()
        }
        Dialog::Quit => {
            let n = model.inflight.len();
            lines.push(Line::raw(format!(
                "{n} action{} still in flight:",
                if n == 1 { " is" } else { "s are" }
            )));
            for inflight in model.inflight.iter().take(5) {
                lines.push(Line::raw(theme.fold(&format!("  {}", inflight.words()))));
            }
            lines.push(Line::raw(""));
            lines.extend(wrap(
                "Quitting does not cancel them: the host finishes each one (a stop runs its \
                 whole window). Their results will not show here; hekma ps shows them after.",
                Style::new(),
            ));
            // Marked Runs go to the host one request at a time: quitting
            // ends the thread before it sends the rest.
            if model.inflight.iter().any(
                |inflight| matches!(&inflight.action.target, Target::Runs(runs) if runs.len() > 1),
            ) {
                lines.extend(wrap(
                    "Marked Runs are sent one at a time, so the ones not yet sent when you quit \
                     are not acted on.",
                    Style::new(),
                ));
            }
            lines.push(Line::raw(""));
            lines.push(Line::from(vec![
                Span::styled("[y/N]  ", theme.strong(Role::Text)),
                Span::raw(theme.fold("y quits · n or esc stays")),
            ]));
            "QUIT?".to_string()
        }
    };
    (theme.fold(&title), lines)
}

/// What a plan would do, for its dialog.
fn plan_lines(verb: Verb, plan: &Plan, theme: &Theme, w: u16) -> Vec<Line<'static>> {
    let quiet = theme.role(Role::Quiet);
    let mut lines = Vec::new();
    let wrap = |text: &str, style: Style| wrap_full(&theme.fold(text), w, style);
    match plan {
        Plan::Runs(plans) => {
            for run in plans.iter().take(8) {
                match &run.plan {
                    Ok(planned) => {
                        let mut text = if plans.len() == 1 {
                            // The title names the one Run already.
                            blast_line(verb, planned)
                        } else {
                            format!("{}: {}", run.run.name, blast_line(verb, planned))
                        };
                        if let Some((from, to)) = status_move(planned.from, planned.to) {
                            text.push_str(&format!(" ({from} → {to})"));
                        }
                        lines.extend(wrap(&text, Style::new()));
                        for reason in &planned.reasons {
                            lines.extend(wrap(&format!("  {reason}"), quiet));
                        }
                    }
                    Err(refused) => lines.extend(wrap(
                        &format!(
                            "{}: not here ({}): {}",
                            run.run.name, refused.code, refused.message
                        ),
                        theme.role(Role::Warn),
                    )),
                }
            }
            if plans.len() > 8 {
                lines.push(Line::styled(
                    theme.fold(&format!("…and {} more marked Runs", plans.len() - 8)),
                    quiet,
                ));
            }
            let reach = plan.reach();
            if plans.len() > 1 || reach > 1 {
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    format!(
                        "Reaches {reach} Run{} in all.",
                        if reach == 1 { "" } else { "s" }
                    ),
                    theme.strong(Role::Text),
                ));
            }
        }
        Plan::Set { rows, .. } => {
            lines.extend(wrap(
                &format!(
                    "{} {} the host's set: exactly these {} Runs, no others (it holds for 10 \
                     minutes, once).",
                    verb.word(),
                    if rows.len() == 1 {
                        "acts on"
                    } else {
                        "acts on each of"
                    },
                    rows.len()
                ),
                Style::new(),
            ));
            for row in rows.iter().take(6) {
                lines.push(Line::styled(
                    theme.fold(&format!(
                        "  {}  {}  {}  {}",
                        row.run_id, row.agent, row.control, row.status
                    )),
                    quiet,
                ));
            }
            if rows.len() > 6 {
                lines.push(Line::styled(
                    theme.fold(&format!("  …and {} more", rows.len() - 6)),
                    quiet,
                ));
            }
        }
        Plan::Budget { run, outcome } => match outcome.as_ref() {
            Ok(outcome) => {
                lines.extend(wrap(
                    &format!(
                        "Sets {}'s own limits; they end with this Run (a fresh start does \
                         not keep them). {}",
                        run.name,
                        direction_words(outcome.direction)
                    ),
                    Style::new(),
                ));
                if outcome.fired.is_empty() {
                    lines.push(Line::raw(""));
                    lines.push(Line::raw("Nothing breaches at once."));
                } else {
                    lines.push(Line::raw(""));
                    lines.push(Line::styled(
                        "! This breaches at once:",
                        theme.strong(Role::Warn),
                    ));
                    for fired in &outcome.fired {
                        lines.extend(wrap(
                            &format!("  {}", crate::cli::breach_confirm::at_once_line(fired)),
                            Style::new(),
                        ));
                    }
                }
                for note in &outcome.notes {
                    lines.extend(wrap(&format!("  {note}"), quiet));
                }
            }
            Err(refused) => lines.extend(wrap(
                &format!("refused ({}): {}", refused.code, refused.message),
                theme.role(Role::Warn),
            )),
        },
    }
    lines
}

/// How a budget change moves the Run's limits, in words.
fn direction_words(direction: hekma_engine::LimitsDirection) -> &'static str {
    use hekma_engine::LimitsDirection;
    match direction {
        LimitsDirection::Raised => "This raises its limits.",
        LimitsDirection::Lowered => "This lowers its limits.",
        LimitsDirection::Cleared => "This clears its own limits; the next layer applies again.",
        LimitsDirection::Unchanged => "Its limits are already these.",
        _ => "This changes its limits.",
    }
}

/// The budget editor's lines.
fn budget_editor_lines(editor: &BudgetEditor, theme: &Theme, w: u16) -> Vec<Line<'static>> {
    let quiet = theme.role(Role::Quiet);
    let wrap = |text: &str, style: Style| wrap_full(&theme.fold(text), w, style);
    let mut lines = vec![Line::styled(
        format!("{:<22}{:<26}{}", "", "now", "new"),
        quiet,
    )];
    let mut breaches = Vec::new();
    for (i, ((field, label), typed)) in BUDGET_FIELDS.iter().zip(&editor.fields).enumerate() {
        let (dimension, scope) = field_dimension(*field);
        let now = editor
            .uses
            .iter()
            .find(|limit| limit.dimension == dimension && limit.scope == scope);
        let now_text = match now {
            Some(limit) => format!(
                "{} of {}",
                amount_text(limit.dimension, limit.used),
                amount_text(limit.dimension, limit.limit)
            ),
            None => theme.dash().to_string(),
        };
        let focused = editor.focus == i;
        let pointer = if focused { theme.pointer() } else { " " };
        let cursor = if focused { "_" } else { "" };
        let line = Line::from(vec![
            Span::raw(format!("{pointer} {label:<20}")),
            Span::styled(cell(&theme.fold(&now_text), 26, theme), quiet),
            Span::raw(format!("{typed}{cursor}")),
        ]);
        lines.push(if focused {
            line.patch_style(theme.selected())
        } else {
            line
        });
        if let (Some(now), Some(new)) = (now, typed_ceiling(*field, typed)) {
            if new <= now.used {
                breaches.push(format!(
                    "{label}: {} used, at or past the new {}",
                    amount_text(now.dimension, now.used),
                    amount_text(now.dimension, new)
                ));
            }
        }
    }
    let focused = editor.focus == BUDGET_FIELDS.len();
    let choice = match BREACH_CHOICES[editor.breach] {
        None => "leave as it is".to_string(),
        Some(action) => action.as_str().to_string(),
    };
    let pointer = if focused { theme.pointer() } else { " " };
    let line = Line::from(vec![
        Span::raw(format!("{pointer} {:<20}", "breach action")),
        Span::styled(cell("", 26, theme), quiet),
        Span::raw(format!("< {choice} >")),
    ]);
    lines.push(if focused {
        line.patch_style(theme.selected())
    } else {
        line
    });
    lines.push(Line::raw(""));
    if !breaches.is_empty() {
        lines.push(Line::styled(
            "! This breaches at once:",
            theme.strong(Role::Warn),
        ));
        for breach in &breaches {
            lines.extend(wrap(&format!("  {breach}"), Style::new()));
        }
        lines.extend(wrap(
            "  A breach fires the Breach Action the moment you confirm: warn serves the next \
             call with a warning, pause parks it (the Run is paused), stop ends the Run, block \
             refuses it with HTTP 402. The next screen shows which applies.",
            Style::new(),
        ));
        lines.push(Line::raw(""));
    }
    if let Some(error) = &editor.error {
        lines.extend(wrap(&format!("! {error}"), theme.role(Role::Bad)));
        lines.push(Line::raw(""));
    }
    lines.extend(wrap(
        "tokens: whole numbers (150000000) · dollars: 12.50 · blank leaves a limit · - clears \
         this Run's own",
        quiet,
    ));
    lines.extend(wrap(
        "tab or ↑↓ next field · ←→ breach action · enter shows the host's plan (asks first) · \
         esc cancels",
        quiet,
    ));
    lines
}

/// The dimension and scope a budget field limits.
fn field_dimension(
    field: hekma_engine::RunLimitField,
) -> (hekma_engine::BreachDimension, hekma_engine::BreachScope) {
    use hekma_engine::{BreachDimension, BreachScope, RunLimitField};
    match field {
        RunLimitField::TokensPerRun => (BreachDimension::Tokens, BreachScope::PerRun),
        RunLimitField::TokensCumulative => (BreachDimension::Tokens, BreachScope::Cumulative),
        RunLimitField::DollarsPerRun => (BreachDimension::Dollars, BreachScope::PerRun),
        _ => (BreachDimension::Dollars, BreachScope::Cumulative),
    }
}

/// A typed new ceiling, in the limit's unit, when it reads as one.
fn typed_ceiling(field: hekma_engine::RunLimitField, typed: &str) -> Option<u64> {
    use hekma_engine::RunLimitField;
    let typed = typed.trim();
    match field {
        RunLimitField::TokensPerRun | RunLimitField::TokensCumulative => typed.parse().ok(),
        _ => hekma_engine::parse_dollars_to_micros(typed)
            .ok()
            .and_then(|micros| u64::try_from(micros.get()).ok()),
    }
}

fn too_small(buf: &mut Buffer, area: Rect, theme: &Theme) {
    let text = format!(
        "terminal too small ({MIN_WIDTH}×{MIN_HEIGHT} needed) {} use hekma ps",
        theme.dot()
    );
    let text = match theme.glyphs {
        Glyphs::Unicode => text,
        Glyphs::Ascii => text.replace('×', "x"),
    };
    Paragraph::new(text)
        .style(Style::new().add_modifier(Modifier::BOLD))
        .wrap(Wrap { trim: true })
        .render(area, buf);
}

/// A buffer's text, one line per row, trailing spaces trimmed (for the
/// integration test and the snapshots).
pub(crate) fn text_of(buf: &Buffer) -> String {
    let area = buf.area;
    let mut out = String::new();
    for y in area.y..area.bottom() {
        let mut line = String::new();
        let mut skip = 0;
        for x in area.x..area.right() {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let symbol = buf[(x, y)].symbol();
            skip = console::measure_text_width(symbol).saturating_sub(1);
            line.push_str(symbol);
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
