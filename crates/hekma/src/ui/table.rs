//! Line-mode tables.
//!
//! Two layouts share one column type:
//!
//! - **Priority tables** (`agent list`, `ps`): every column has a priority.
//!   A column that cannot fit whole is dropped, lowest priority first, and
//!   the caller names the dropped ones on stderr; `--wide` shows them all.
//!   Ids, headers, numbers and meters are never cut: only a column marked
//!   [`TableColumn::clip`] (free text such as a path) may end in `…`. When
//!   even the essential columns (priority `0`) cannot fit, each row prints
//!   as a card instead, as it does on any terminal narrower than 60
//!   columns. Headers are dim; numbers right-aligned.
//! - **Shrink tables** (every other table): columns shrink widest first
//!   until the table fits, and a cut cell ends in `…`.
//!
//! The width is `COLUMNS`, else the terminal's (80 columns when stdout is
//! piped on Unix, 79 on Windows), kept between 40 and 132.

use console::{measure_text_width, pad_str, Alignment, Term};

use super::look::Look;
use super::palette::Role;
use super::status::status_label_on;

const TABLE_GAP: &str = "  ";
pub(crate) const MAX_TABLE_WIDTH: usize = 132;
pub(crate) const MIN_TABLE_WIDTH: usize = 40;
/// Below this width a priority table prints each row as a card: a table
/// that narrow would keep little beyond its essential columns.
pub(crate) const CARD_FLOOR: usize = 60;
/// The engine's honest empty cell, drawn as the glyph set's dash.
const DASH: &str = "—";

#[derive(Clone, Copy, Debug)]
pub(crate) enum CellStyle {
    Plain,
    Muted,
    Skill,
    Status,
}

#[derive(Clone, Debug)]
pub(crate) struct TableCell {
    text: String,
    style: CellStyle,
}

impl TableCell {
    pub(crate) fn plain(text: impl Into<String>) -> Self {
        Self::new(text, CellStyle::Plain)
    }

    pub(crate) fn muted(text: impl Into<String>) -> Self {
        Self::new(text, CellStyle::Muted)
    }

    pub(crate) fn skill(text: impl Into<String>) -> Self {
        Self::new(text, CellStyle::Skill)
    }

    /// A state word: drawn with its mark, in its role's colour.
    pub(crate) fn status(text: impl Into<String>) -> Self {
        Self::new(text, CellStyle::Status)
    }

    fn new(text: impl Into<String>, style: CellStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }

    /// The cell as it is drawn in `look`. In the ASCII set its separators
    /// fold too (`supervised · custody on` reads `supervised - custody on`),
    /// before it is measured, so the columns still line up.
    pub(crate) fn styled_text(&self, look: Look) -> String {
        if self.text == DASH {
            return look.paint(Role::Quiet, look.glyphs.dash());
        }
        let text = look.glyphs.fold(&self.text);
        match self.style {
            CellStyle::Plain => text,
            CellStyle::Muted => look.paint(Role::Quiet, &text),
            CellStyle::Skill => look.paint_bold(Role::Handle, &text),
            CellStyle::Status => status_label_on(look, &text),
        }
    }
}

/// How a column holds on to its widest cell when a shrink table must shrink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whole {
    /// An ordinary column: it grows in column order and shrinks widest first.
    No,
    /// Sized first and never shrunk: for cells an operator copies out (ids),
    /// where a `…` is a lie. A table too wide for the terminal overflows it.
    Always,
}

#[derive(Clone, Debug)]
pub(crate) struct TableColumn {
    pub(crate) header: &'static str,
    min_width: usize,
    pub(crate) max_width: usize,
    /// Grows only after every capped column reaches its desired width.
    flexible: bool,
    /// How firmly the column keeps its cells whole; see [`Whole`].
    whole: Whole,
    align: Alignment,
    /// A priority table's priority: `0` is essential, higher numbers drop
    /// first.
    priority: Option<u8>,
    /// Shown only under `--wide` (or in a detail view).
    wide_only: bool,
    /// Free text that may be cut with `…` (a path, labels).
    clip: bool,
}

impl TableColumn {
    /// A column `min_width` to `max_width` display columns wide. The cap is
    /// floored at the header's own display width, so a column never truncates
    /// its header at a width where the table fits; only the shrink pass of a
    /// table too wide for the terminal can clip a header.
    pub(crate) fn new(header: &'static str, min_width: usize, max_width: usize) -> Self {
        Self {
            header,
            min_width,
            max_width: max_width.max(measure_text_width(header)),
            flexible: false,
            whole: Whole::No,
            align: Alignment::Left,
            priority: None,
            wide_only: false,
            clip: false,
        }
    }

    /// Never truncate this column's cells: it takes its widest cell (up to its
    /// cap) before any other column is sized, and a table too wide for the
    /// terminal overflows it (a row wraps) rather than clip one.
    pub(crate) fn keep_whole(mut self) -> Self {
        self.whole = Whole::Always;
        self
    }

    /// A column that grows with the terminal: it takes the width the capped
    /// columns leave (up to its longest cell) and shrinks only when the table
    /// does not fit, truncating its cells with `…`.
    pub(crate) fn flexible(header: &'static str, min_width: usize) -> Self {
        Self {
            flexible: true,
            ..Self::new(header, min_width, MAX_TABLE_WIDTH)
        }
    }

    /// A priority table's column: `0` is essential (never dropped; when the
    /// essentials do not fit, rows print as cards), and a higher number is
    /// dropped before a lower one.
    pub(crate) fn priority(mut self, priority: u8) -> Self {
        self.priority = Some(priority);
        self
    }

    /// Right-align the column (numbers).
    pub(crate) fn right(mut self) -> Self {
        self.align = Alignment::Right;
        self
    }

    /// Show the column only under `--wide`.
    pub(crate) fn wide_only(mut self) -> Self {
        self.wide_only = true;
        self
    }

    /// Free text that may be cut with `…` when the table is short of room.
    pub(crate) fn clip(mut self) -> Self {
        self.clip = true;
        self
    }

    /// The column's name in the "hidden at this width" note: the header in
    /// lower case, without its unit (`BUDGET (tok, est. $)` is `budget`).
    pub(crate) fn short_name(&self) -> String {
        self.header
            .split(" (")
            .next()
            .unwrap_or(self.header)
            .to_lowercase()
    }
}

/// A priority table: a title with its counts, columns and rows.
pub(crate) struct Table<'a> {
    pub(crate) title: &'a str,
    /// The counts after the title (`3 agents · 1 running`).
    pub(crate) counts: String,
    pub(crate) columns: &'a [TableColumn],
    pub(crate) rows: &'a [Vec<TableCell>],
    /// `--wide`: every column, whatever the width.
    pub(crate) wide: bool,
}

/// A rendered priority table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rendered {
    /// The lines for stdout.
    pub(crate) lines: Vec<String>,
    /// The short names of the columns dropped for width.
    pub(crate) hidden: Vec<String>,
    /// The rows printed as cards: the essential columns did not fit.
    pub(crate) cards: bool,
}

impl Table<'_> {
    /// Lay the table out at `width` in `look`.
    pub(crate) fn render(&self, look: Look, width: usize) -> Rendered {
        // `--wide` ignores the width, the title's included.
        let title_width = if self.wide { usize::MAX } else { width };
        let mut lines = title_lines(look, self.title, &self.counts, title_width);
        lines.push(String::new());
        let shown: Vec<usize> = (0..self.columns.len())
            .filter(|&index| self.wide || !self.columns[index].wide_only)
            .collect();
        let full = |index: usize| full_width(look, &self.columns[index], self.rows, index);
        if self.wide {
            let widths: Vec<(usize, usize)> =
                shown.iter().map(|&index| (index, full(index))).collect();
            lines.extend(self.lines(look, &widths));
            return Rendered {
                lines,
                hidden: Vec::new(),
                cards: false,
            };
        }
        let need = |index: usize| {
            let column = &self.columns[index];
            if column.clip {
                column
                    .min_width
                    .max(measure_text_width(column.header))
                    .min(full(index))
            } else {
                full(index)
            }
        };
        let total = |kept: &[usize]| {
            kept.iter().map(|&index| need(index)).sum::<usize>()
                + TABLE_GAP.len() * kept.len().saturating_sub(1)
        };
        let mut kept = shown.clone();
        let mut hidden = Vec::new();
        if width < CARD_FLOOR {
            lines.extend(self.cards(look, &shown, width));
            return Rendered {
                lines,
                hidden,
                cards: true,
            };
        }
        while total(&kept) > width {
            // The droppable column with the highest priority number, the
            // rightmost on a tie.
            let Some(position) = kept
                .iter()
                .enumerate()
                .filter(|(_, &index)| self.columns[index].priority.unwrap_or(u8::MAX) > 0)
                .max_by_key(|(position, &index)| {
                    (self.columns[index].priority.unwrap_or(u8::MAX), *position)
                })
                .map(|(position, _)| position)
            else {
                lines.extend(self.cards(look, &shown, width));
                return Rendered {
                    lines,
                    hidden: Vec::new(),
                    cards: true,
                };
            };
            hidden.push(self.columns[kept.remove(position)].short_name());
        }
        // Spare room goes to the cut columns, most important first, each up
        // to its widest cell (within its cap).
        let mut widths: Vec<(usize, usize)> =
            kept.iter().map(|&index| (index, need(index))).collect();
        let mut spare = width.saturating_sub(total(&kept));
        let mut by_priority: Vec<usize> = (0..widths.len()).collect();
        by_priority.sort_by_key(|&slot| self.columns[widths[slot].0].priority.unwrap_or(u8::MAX));
        for slot in by_priority {
            let index = widths[slot].0;
            let column = &self.columns[index];
            if !column.clip {
                continue;
            }
            let want = full(index).min(column.max_width);
            let grow = want.saturating_sub(widths[slot].1).min(spare);
            widths[slot].1 += grow;
            spare -= grow;
        }
        hidden.reverse();
        // Name them in column order.
        hidden.sort_by_key(|name| {
            self.columns
                .iter()
                .position(|column| &column.short_name() == name)
                .unwrap_or(usize::MAX)
        });
        lines.extend(self.lines(look, &widths));
        Rendered {
            lines,
            hidden,
            cards: false,
        }
    }

    /// The header and row lines for `(column, width)` pairs.
    fn lines(&self, look: Look, widths: &[(usize, usize)]) -> Vec<String> {
        let ellipsis = look.glyphs.ellipsis();
        let header = widths
            .iter()
            .map(|&(index, width)| {
                let column = &self.columns[index];
                pad_str(
                    &look.paint(Role::Quiet, column.header),
                    width,
                    column.align,
                    None,
                )
                .into_owned()
            })
            .collect::<Vec<_>>()
            .join(TABLE_GAP);
        let mut lines = vec![header.trim_end().to_string()];
        for row in self.rows {
            let line = widths
                .iter()
                .map(|&(index, width)| {
                    let column = &self.columns[index];
                    let cell = cell_text(look, row, index);
                    let truncate = column.clip.then_some(ellipsis);
                    pad_str(&cell, width, column.align, truncate).into_owned()
                })
                .collect::<Vec<_>>()
                .join(TABLE_GAP);
            lines.push(line.trim_end().to_string());
        }
        lines
    }

    /// Each row as a card: its first cell as the heading, then one
    /// `LABEL  value` line per other shown column. A value too wide to sit
    /// beside its label goes on the lines under it, wrapped at its spaces;
    /// only a clip column's value is cut to the width.
    fn cards(&self, look: Look, shown: &[usize], width: usize) -> Vec<String> {
        let Some((&heading, fields)) = shown.split_first() else {
            return Vec::new();
        };
        let label_width = fields
            .iter()
            .map(|&index| measure_text_width(self.columns[index].header))
            .max()
            .unwrap_or(0);
        let mut lines = Vec::new();
        for (number, row) in self.rows.iter().enumerate() {
            if number > 0 {
                lines.push(String::new());
            }
            lines.push(cell_text(look, row, heading));
            for &index in fields {
                let column = &self.columns[index];
                let label = pad_str(
                    &look.paint(Role::Quiet, column.header),
                    label_width,
                    Alignment::Left,
                    None,
                )
                .into_owned();
                let value = cell_text(look, row, index);
                if value.is_empty() {
                    // Nothing to say under this column: no bare label.
                    continue;
                }
                let beside = width.saturating_sub(2 + label_width + TABLE_GAP.len());
                if measure_text_width(&value) <= beside {
                    lines.push(format!("  {label}{TABLE_GAP}{value}"));
                } else {
                    lines.push(format!("  {}", label.trim_end()));
                    let room = width.saturating_sub(4);
                    if column.clip {
                        let value = console::truncate_str(&value, room, look.glyphs.ellipsis())
                            .into_owned();
                        lines.push(format!("    {value}"));
                    } else {
                        // Wrapped at its spaces, never cut.
                        for text in super::card::wrap(&value, room.max(1)) {
                            lines.push(format!("    {text}"));
                        }
                    }
                }
            }
        }
        lines
    }

    /// Print the table to stdout and name any dropped columns on stderr.
    pub(crate) fn print(&self) {
        let rendered = self.render(Look::stdout(), table_display_width(MAX_TABLE_WIDTH));
        for line in &rendered.lines {
            println!("{line}");
        }
        if let Some(note) = hidden_note(&rendered.hidden, Look::stderr()) {
            super::note(note);
        }
    }
}

/// The stderr note naming the columns a table dropped for width, or `None`
/// when it dropped none.
pub(crate) fn hidden_note(hidden: &[String], look: Look) -> Option<String> {
    (!hidden.is_empty()).then(|| {
        format!(
            "hidden at this width: {} {} --wide shows all",
            hidden.join(", "),
            look.glyphs.dot()
        )
    })
}

/// A table's title line: the marker, the bold title, and the counts dim.
/// The title line, or, when the counts do not fit beside the title at
/// `width`, the title with the counts wrapped on the lines under it.
fn title_lines(look: Look, title: &str, counts: &str, width: usize) -> Vec<String> {
    let line = title_line(look, title, counts);
    if counts.is_empty() || measure_text_width(&line) <= width {
        return vec![line];
    }
    let mut lines = vec![title_line(look, title, "")];
    lines.extend(
        super::card::wrap(counts, width.saturating_sub(2).max(1))
            .into_iter()
            .map(|text| format!("  {}", look.paint(Role::Quiet, text))),
    );
    lines
}

pub(crate) fn title_line(look: Look, title: &str, counts: &str) -> String {
    let head = format!(
        "{} {}",
        look.paint(Role::Quiet, look.glyphs.title()),
        look.paint_bold(Role::Text, title)
    );
    if counts.is_empty() {
        head
    } else {
        format!("{head}  {}", look.paint(Role::Quiet, counts))
    }
}

fn cell_text(look: Look, row: &[TableCell], index: usize) -> String {
    row.get(index)
        .map(|cell| cell.styled_text(look))
        .unwrap_or_default()
}

/// A column's width with every cell whole: its widest cell or its header.
fn full_width(look: Look, column: &TableColumn, rows: &[Vec<TableCell>], index: usize) -> usize {
    rows.iter()
        .map(|row| measure_text_width(&cell_text(look, row, index)))
        .max()
        .unwrap_or(0)
        .max(measure_text_width(column.header))
}

pub(crate) fn print_table(title: &str, columns: &[TableColumn], rows: &[Vec<TableCell>]) {
    print_table_up_to(title, columns, rows, MAX_TABLE_WIDTH);
}

/// [`print_table`] on terminals up to `max_width` columns wide (the default
/// stops at 132): for a table whose cells are long by nature.
pub(crate) fn print_table_up_to(
    title: &str,
    columns: &[TableColumn],
    rows: &[Vec<TableCell>],
    max_width: usize,
) {
    for line in render_table(title, columns, rows, table_display_width(max_width)) {
        println!("{line}");
    }
}

/// A shrink table in stdout's look.
pub(crate) fn render_table(
    title: &str,
    columns: &[TableColumn],
    rows: &[Vec<TableCell>],
    display_width: usize,
) -> Vec<String> {
    render_table_on(Look::stdout(), title, columns, rows, display_width)
}

/// A shrink table in `look`.
pub(crate) fn render_table_on(
    look: Look,
    title: &str,
    columns: &[TableColumn],
    rows: &[Vec<TableCell>],
    display_width: usize,
) -> Vec<String> {
    let widths = table_widths(look, columns, rows, display_width);
    let table_width =
        widths.iter().sum::<usize>() + TABLE_GAP.len() * columns.len().saturating_sub(1);
    let mut lines = Vec::with_capacity(rows.len() + 3);
    // A shrink table's count sits one space after its title, as it always has.
    lines.push(format!(
        "{} {} {}",
        look.paint(Role::Quiet, look.glyphs.title()),
        look.paint_bold(Role::Text, title),
        look.paint(Role::Quiet, row_count(rows.len()))
    ));
    let ellipsis = look.glyphs.ellipsis();

    let headers = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            pad_str(
                &look.paint(Role::Quiet, column.header),
                widths[index],
                column.align,
                Some(ellipsis),
            )
            .into_owned()
        })
        .collect::<Vec<_>>();
    lines.push(headers.join(TABLE_GAP));
    let rule = if look.glyphs == super::marks::Glyphs::Ascii {
        "-"
    } else {
        "─"
    };
    lines.push(look.paint(Role::Quiet, rule.repeat(table_width)));

    for row in rows {
        lines.push(format_row(look, columns, row, &widths));
    }

    lines
}

fn format_row(look: Look, columns: &[TableColumn], row: &[TableCell], widths: &[usize]) -> String {
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            pad_str(
                &cell_text(look, row, index),
                widths[index],
                column.align,
                Some(look.glyphs.ellipsis()),
            )
            .into_owned()
        })
        .collect::<Vec<_>>()
        .join(TABLE_GAP)
}

fn table_widths(
    look: Look,
    columns: &[TableColumn],
    rows: &[Vec<TableCell>],
    display_width: usize,
) -> Vec<usize> {
    if columns.is_empty() {
        return Vec::new();
    }

    let gap_width = TABLE_GAP.len() * columns.len().saturating_sub(1);
    let available = display_width
        .saturating_sub(gap_width)
        .max(columns.len() * 4);
    let desired = desired_widths(look, columns, rows);
    let mut widths = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let header_width = measure_text_width(column.header);
            let start = column
                .min_width
                .max(header_width)
                .min(column.max_width.max(4));
            // A whole column starts at the width it needs and is never
            // shrunk below it.
            if column.whole != Whole::No {
                start.max(desired[index])
            } else {
                start
            }
        })
        .collect::<Vec<_>>();

    while widths.iter().sum::<usize>() > available {
        let Some(index) = widest_shrinkable_column(columns, &widths) else {
            break;
        };
        widths[index] -= 1;
    }

    // Capped columns grow first, in column order, each up to its desired width;
    // only then the flexible ones, which take the width the capped columns leave
    // (`sort_by_key` is stable, so each group keeps its column order).
    let mut grow_order = (0..columns.len()).collect::<Vec<_>>();
    grow_order.sort_by_key(|&index| columns[index].flexible);

    loop {
        let total = widths.iter().sum::<usize>();
        if total >= available {
            break;
        }

        let Some(index) = grow_order.iter().copied().find(|&index| {
            widths[index] < desired[index] && widths[index] < columns[index].max_width
        }) else {
            break;
        };

        widths[index] += 1;
    }

    widths
}

fn desired_widths(look: Look, columns: &[TableColumn], rows: &[Vec<TableCell>]) -> Vec<usize> {
    columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let cell_width = rows
                .iter()
                .map(|row| measure_text_width(&cell_text(look, row, index)))
                .max()
                .unwrap_or(0);
            column.max_width.min(
                column
                    .min_width
                    .max(measure_text_width(column.header))
                    .max(cell_width),
            )
        })
        .collect()
}

fn widest_shrinkable_column(columns: &[TableColumn], widths: &[usize]) -> Option<usize> {
    widths
        .iter()
        .enumerate()
        .filter(|(index, width)| **width > 4 && columns[*index].whole == Whole::No)
        .max_by_key(|(_, width)| **width)
        .map(|(index, _)| index)
}

/// The width tables lay out to: `COLUMNS`, else the terminal's, kept
/// between 40 and `max_width`. Piped, the terminal's width is 80 on Unix
/// (79 on Windows), so piped output keeps that width.
pub(crate) fn table_display_width(max_width: usize) -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or_else(|| usize::from(Term::stdout().size().1))
        .clamp(MIN_TABLE_WIDTH, max_width.max(MIN_TABLE_WIDTH))
}

fn row_count(count: usize) -> String {
    let label = if count == 1 { "row" } else { "rows" };
    format!("({count} {label})")
}

#[cfg(test)]
mod tests;
