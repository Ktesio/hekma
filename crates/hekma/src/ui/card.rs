//! The label/value card every `show` view prints: a heading with the
//! subject and its state, then blocks of `LABEL  value` lines, labels
//! upper case and dim, values aligned. A block can also be a grid (the
//! limits block `agent show` and `budget show` share).
//!
//! ```text
//! ▸ echo1  ● running
//!
//! KIND         echo-loop
//! SUPERVISION  session
//! ```
//!
//! A value too long for the width wraps at its spaces onto lines indented
//! to the value column; it is never cut.

use console::measure_text_width;

use super::look::Look;
use super::palette::Role;
use super::status::status_label_on;
use super::table::{table_display_width, Table, TableCell, TableColumn, MAX_TABLE_WIDTH};

const GAP: &str = "  ";

/// The narrowest room a value wraps in beside its label; below it the value
/// goes under the label instead.
const MIN_BESIDE: usize = 20;

/// The indent of a value printed under its label.
const BELOW: &str = "  ";

/// One block of a card.
#[derive(Clone, Debug)]
enum Block {
    /// `LABEL  value` lines.
    Fields(Vec<(String, String)>),
    /// Lines drawn already.
    Lines(Vec<String>),
    /// A grid laid out at the card's width: every column whole while it
    /// fits, each row as its own small card below that (plan correction #7).
    Grid(Vec<TableColumn>, Vec<Vec<TableCell>>),
}

/// A card: a heading and its blocks, a blank line between each.
#[derive(Clone, Debug)]
pub(crate) struct Card {
    heading: String,
    blocks: Vec<Block>,
}

impl Card {
    /// A card under `heading` (see [`heading`]).
    pub(crate) fn new(heading: String) -> Self {
        Self {
            heading,
            blocks: Vec::new(),
        }
    }

    /// Add a block of `LABEL  value` lines; an empty block adds nothing.
    pub(crate) fn fields(mut self, fields: Vec<(String, String)>) -> Self {
        if !fields.is_empty() {
            self.blocks.push(Block::Fields(fields));
        }
        self
    }

    /// Add a grid laid out at the card's width (see [`Block::Grid`]).
    pub(crate) fn grid(mut self, columns: Vec<TableColumn>, rows: Vec<Vec<TableCell>>) -> Self {
        self.blocks.push(Block::Grid(columns, rows));
        self
    }

    /// Add a block of lines drawn already; an empty block adds nothing.
    pub(crate) fn lines(mut self, lines: Vec<String>) -> Self {
        if !lines.is_empty() {
            self.blocks.push(Block::Lines(lines));
        }
        self
    }

    /// The card at `width` in `look`. Every field block shares one label
    /// width, so the values line up down the whole card.
    pub(crate) fn render(&self, look: Look, width: usize) -> Vec<String> {
        let label_width = self
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Fields(fields) => fields
                    .iter()
                    .map(|(label, _)| measure_text_width(label))
                    .max(),
                Block::Lines(_) | Block::Grid(..) => None,
            })
            .max()
            .unwrap_or(0);
        // In the ASCII set every separator folds (`·`, `—`, `…`), each value
        // before it is measured for wrapping.
        let fold = |text: &str| look.glyphs.fold(text);
        let mut lines = vec![fold(&self.heading)];
        for block in &self.blocks {
            lines.push(String::new());
            match block {
                Block::Fields(fields) => {
                    for (label, value) in fields {
                        lines.extend(field_lines(look, label, &fold(value), label_width, width));
                    }
                }
                Block::Lines(block) => lines.extend(block.iter().map(|line| fold(line))),
                Block::Grid(columns, rows) => lines.extend(grid_at(look, columns, rows, width)),
            }
        }
        lines
    }

    /// Print the card to stdout at the terminal's width.
    pub(crate) fn print(&self) {
        for line in self.render(Look::stdout(), table_display_width(MAX_TABLE_WIDTH)) {
            println!("{line}");
        }
    }
}

/// A card's heading: the marker, the subject in bold, and its state with
/// its mark (`▸ echo1  ● running`), or the subject alone.
pub(crate) fn heading(look: Look, subject: &str, status: Option<&str>) -> String {
    let head = format!(
        "{} {}",
        look.paint(Role::Quiet, look.glyphs.title()),
        look.paint_bold(Role::Text, subject)
    );
    match status {
        Some(status) => format!("{head}  {}", status_label_on(look, status)),
        None => head,
    }
}

/// One field's lines: the dim label padded to `label_width`, then the value,
/// wrapped at its spaces when it does not fit beside the label.
fn field_lines(
    look: Look,
    label: &str,
    value: &str,
    label_width: usize,
    width: usize,
) -> Vec<String> {
    let pad = label_width.saturating_sub(measure_text_width(label));
    let painted = look.paint(Role::Quiet, label);
    let beside = width.saturating_sub(label_width + GAP.len());
    if beside < MIN_BESIDE && measure_text_width(value) > beside {
        // Too narrow to wrap beside the label: the label alone, then the
        // value on its own lines, indented, still never cut.
        let mut lines = vec![painted];
        lines.extend(
            wrap(value, width.saturating_sub(BELOW.len()).max(1))
                .into_iter()
                .map(|text| format!("{BELOW}{text}").trim_end().to_string()),
        );
        return lines;
    }
    let label = format!("{painted}{}", " ".repeat(pad));
    let indent = " ".repeat(label_width + GAP.len());
    wrap(value, beside.max(1))
        .into_iter()
        .enumerate()
        .map(|(number, text)| {
            let line = if number == 0 {
                format!("{label}{GAP}{text}")
            } else {
                format!("{indent}{text}")
            };
            line.trim_end().to_string()
        })
        .collect()
}

/// `value` wrapped at its spaces into lines of at most `room` columns; a
/// word longer than the room stays whole on its own line.
pub(crate) fn wrap(value: &str, room: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in value.split(' ') {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if measure_text_width(&candidate) > room && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    lines.push(current);
    lines
}

/// A grid at `width`: whole while every column fits, each row as its own
/// small card below that. No column is dropped.
fn grid_at(
    look: Look,
    columns: &[TableColumn],
    rows: &[Vec<TableCell>],
    width: usize,
) -> Vec<String> {
    let columns: Vec<TableColumn> = columns.iter().cloned().map(|c| c.priority(0)).collect();
    let table = Table {
        title: "",
        counts: String::new(),
        columns: &columns,
        rows,
        wide: false,
    };
    let rendered = table.render(look, width);
    let mut lines = rendered.lines;
    let mut body = lines.split_off(2);
    if rendered.cards {
        // Each row is its own small card now: keep the first column's header
        // above them (it carries the unit, `BUDGET (est. $)`).
        if let Some(first) = columns.first() {
            body.insert(0, look.paint(Role::Quiet, first.header));
        }
    }
    body
}

/// A grid inside a card: a dim header and rows, every cell whole, numbers
/// right-aligned where the column says so.
pub(crate) fn grid(look: Look, columns: &[TableColumn], rows: &[Vec<TableCell>]) -> Vec<String> {
    let table = Table {
        title: "",
        counts: String::new(),
        columns,
        rows,
        wide: true,
    };
    // A wide table never drops a column; skip its title and blank line.
    table.render(look, MAX_TABLE_WIDTH).lines.split_off(2)
}

#[cfg(test)]
mod tests {
    use super::super::marks::Glyphs;
    use super::super::testing::{self, plain};
    use super::*;

    fn card() -> Card {
        Card::new(heading(plain(), "echo1", Some("running")))
            .fields(vec![
                ("KIND".into(), "echo-loop".into()),
                ("SUPERVISION".into(), "session".into()),
            ])
            .fields(Vec::new())
            .lines(grid(
                plain(),
                &[
                    TableColumn::new("BUDGET (est. $)", 1, 40),
                    TableColumn::new("LEFT", 1, 10).right(),
                ],
                &[vec![
                    TableCell::plain("tokens per run"),
                    TableCell::plain("1000"),
                ]],
            ))
            .fields(vec![(
                "USAGE (est. $)".into(),
                "cumulative in 153990 / out 14410; this run: in 153990 / out 14410 / cached 512"
                    .into(),
            )])
    }

    #[test]
    fn a_card_aligns_every_value_and_wraps_without_cutting() {
        let lines = card().render(plain(), 60);
        assert_eq!(
            lines,
            [
                "▸ echo1  ● running",
                "",
                "KIND            echo-loop",
                "SUPERVISION     session",
                "",
                "BUDGET (est. $)  LEFT",
                "tokens per run   1000",
                "",
                "USAGE (est. $)  cumulative in 153990 / out 14410; this run:",
                "                in 153990 / out 14410 / cached 512",
            ]
        );
        for line in &lines {
            assert!(measure_text_width(line) <= 60, "{line}");
        }
        // Wide enough: one line.
        assert!(card().render(plain(), 132).len() == 9);
    }

    #[test]
    fn the_heading_carries_the_mark_and_has_an_ascii_twin() {
        let ascii = testing::look(false, Glyphs::Ascii);
        assert_eq!(heading(ascii, "run_X", Some("held")), "> run_X  = held");
        assert_eq!(heading(plain(), "budget", None), "▸ budget");
        let colour = testing::look(true, Glyphs::Unicode);
        assert!(heading(colour, "a", None).contains("\u{1b}[1ma"));
    }

    #[test]
    fn a_narrow_card_puts_a_long_value_under_its_label() {
        let lines = field_lines(
            plain(),
            "CAPABILITIES (macos)",
            "pause: best-effort · interaction: guaranteed",
            20,
            40,
        );
        assert_eq!(
            lines,
            [
                "CAPABILITIES (macos)",
                "  pause: best-effort · interaction:",
                "  guaranteed",
            ]
        );
        assert!(lines.iter().all(|line| measure_text_width(line) <= 40));
        // A short value still sits beside it.
        assert_eq!(
            field_lines(plain(), "KIND", "mock", 20, 40),
            ["KIND                  mock"]
        );
    }

    #[test]
    fn an_ascii_card_and_its_cells_fold_every_separator() {
        let ascii = testing::look(false, Glyphs::Ascii);
        let lines = Card::new(heading(ascii, "Run run_X", Some("held")))
            .fields(vec![(
                "CONTROL".into(),
                "supervised · custody off — none…".into(),
            )])
            .grid(
                vec![TableColumn::new("LIMIT", 1, 20)],
                vec![vec![TableCell::plain("tokens · per run")]],
            )
            .lines(vec!["≈ $1.00 · estimated".into()])
            .render(ascii, 80);
        assert!(lines.iter().all(|line| line.is_ascii()), "{lines:#?}");
        assert!(lines.contains(&"CONTROL  supervised - custody off - none...".to_string()));
        assert!(
            lines.contains(&"tokens - per run".to_string()),
            "{lines:#?}"
        );
        assert!(lines.contains(&"~ $1.00 - estimated".to_string()));
        // Unicode keeps them.
        assert_eq!(
            TableCell::plain("a · b").styled_text(plain()),
            "a · b".to_string()
        );
    }

    #[test]
    fn a_word_longer_than_the_room_stays_whole() {
        let id = "run_01M9NGAVMFV37N0ZVR710NP5MWXXXXXXXXXXXXXXXX";
        let lines = field_lines(plain(), "RUN", id, 3, 40);
        assert_eq!(lines, [format!("RUN  {id}")]);
    }

    #[test]
    fn card_snapshots() {
        testing::snapshot_settings().bind(|| {
            insta::assert_snapshot!("card_60", card().render(plain(), 60).join("\n"));
            insta::assert_snapshot!(
                "card_80_colour",
                card()
                    .render(testing::look(true, Glyphs::Unicode), 80)
                    .join("\n")
            );
        });
    }
}
