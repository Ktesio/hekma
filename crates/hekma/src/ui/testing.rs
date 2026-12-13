//! The render harness for `ui` tests: a [`Look`] with colour and glyphs
//! chosen by the test, and insta settings that make escape codes readable
//! in a snapshot (`\x1b[33m` reads `⟨33⟩`).
//!
//! Nothing here flips a process-wide switch, so tests stay independent on
//! `cargo test`'s parallel threads.

use super::look::Look;
use super::marks::Glyphs;
use super::palette::Palette;
use super::table::Table;

/// A look for a test: colour on or off, in the default palette.
pub(crate) fn look(colour: bool, glyphs: Glyphs) -> Look {
    Look::forced(colour, Palette::Ansi, glyphs)
}

/// No colour, Unicode glyphs: what a pipe on a UTF-8 terminal sees.
pub(crate) fn plain() -> Look {
    look(false, Glyphs::Unicode)
}

/// `table` at `width` with colour on or off and in `glyphs`, as one string
/// with its stderr note (if any) after a `--- stderr` line.
pub(crate) fn render(table: &Table<'_>, width: usize, colour: bool, glyphs: Glyphs) -> String {
    let look = look(colour, glyphs);
    let rendered = table.render(look, width);
    let mut out = rendered.lines.join("\n");
    if let Some(note) = super::table::hidden_note(&rendered.hidden, look) {
        out.push_str("\n--- stderr\n");
        out.push_str(&note);
    }
    out
}

/// insta settings: escape codes read as `⟨n⟩`.
pub(crate) fn snapshot_settings() -> insta::Settings {
    let mut settings = insta::Settings::clone_current();
    settings.add_filter(r"\x1b\[([0-9;]*)m", "⟨$1⟩");
    settings.set_prepend_module_to_snapshot(false);
    settings
}
