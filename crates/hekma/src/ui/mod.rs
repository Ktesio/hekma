//! Human output: message lines, tables, cards, state marks and the budget
//! meter. Everything here writes for a person; `--json` documents never pass
//! through it.
//!
//! | Module | Holds |
//! |---|---|
//! | [`color`] | when each stream is coloured (`--color`, `NO_COLOR`, …) |
//! | [`palette`] | what each colour means and its shades (`HEKMA_THEME`) |
//! | [`marks`] | the glyphs and their ASCII twins (`HEKMA_ASCII`) |
//! | [`look`] | the colour, palette and glyphs one renderer draws with |
//! | [`status`] | a state word's colour and mark |
//! | [`meter`] | the 17-cell budget meter |
//! | [`table`] | priority-drop and shrink tables |
//! | [`card`] | the label/value card of every `show` view |
//! | [`diag`] | the error block: headline, why, fix, code and exit |
//! | [`help`] | the grouped top-level `--help` |
//! | [`ticker`] | the once-a-second waiting line of a slow verb |
//! | [`verb`] | a verb's result line: the state it left and the one it is in |

use std::fmt::Display;

pub(crate) mod card;
pub(crate) mod color;
pub(crate) mod diag;
pub(crate) mod help;
pub(crate) mod look;
pub(crate) mod marks;
pub(crate) mod meter;
pub(crate) mod palette;
pub(crate) mod status;
pub(crate) mod table;
#[cfg(test)]
pub(crate) mod testing;
pub(crate) mod ticker;
pub(crate) mod verb;

pub(crate) use look::Look;
use palette::Role;
#[cfg(test)]
pub(crate) use table::render_table;
pub(crate) use table::{print_table, print_table_up_to, Table, TableCell, TableColumn};

const WARN: &str = "!";

pub fn success(message: impl Display) {
    println!("{}", success_text(message));
}

pub fn warning(message: impl Display) {
    eprintln!("{}", warning_text(message));
}

/// Print the error block for `err` (`ui::diag`) to stderr: the headline, why,
/// a near name, the fix, and the miette code with the exit number. On a
/// terminal long values wrap under their column; piped, each stays one line.
pub(crate) fn error_block(
    err: &(dyn std::error::Error + 'static),
    exit: i32,
    near: Option<String>,
) {
    let term = console::Term::stderr();
    let width = term
        .is_term()
        .then(|| usize::from(term.size().1))
        .filter(|width| *width > 0);
    eprint!(
        "{}",
        diag::Block::of(err, exit)
            .suggesting(near)
            .render(Look::stderr(), width)
    );
}

/// Print a result line that already carries its `✓` (`ui::verb`).
pub(crate) fn success_line(line: String) {
    println!("{line}");
}

/// A dim `  next: <command>` hint on stderr, only when stderr is a
/// terminal: a pipe, a script or a log never sees it.
pub(crate) fn next_hint(command: &str) {
    if console::Term::stderr().is_term() {
        eprintln!("{}", next_hint_text(Look::stderr(), command));
    }
}

/// The text of [`next_hint`].
pub(crate) fn next_hint_text(look: Look, command: &str) -> String {
    format!(
        "  {} {}",
        look.paint(Role::Quiet, "next:"),
        look.paint(Role::Handle, command)
    )
}

/// Print an informational NOTICE to stderr (AD-12: results → stdout,
/// diagnostics/notices → stderr). A notice is neither a warning nor an error —
/// it is a neutral, dimmed "note:" line (e.g. the single-lifetime supervision
/// caveat on `hekma agent start`).
pub fn note(message: impl Display) {
    eprintln!("{}", note_text(message));
}

/// The `• note:` line [`note`] prints. Styled for stderr, so it follows
/// stderr's colour decision (`ui::color`), not stdout's.
pub fn note_text(message: impl Display) -> String {
    note_text_on(Look::stderr(), message)
}

fn note_text_on(look: Look, message: impl Display) -> String {
    format!(
        "{} {}",
        look.paint(Role::Quiet, format!("{} note:", look.glyphs.bullet())),
        message
    )
}

pub(crate) fn update_notice(current_version: &str, latest_version: &str) {
    eprintln!("{}", update_notice_text(current_version, latest_version));
}

pub(crate) fn update_notice_text(current_version: &str, latest_version: &str) -> String {
    format!(
        "{} Hekma {latest_version} is available (current {current_version}). Update: hekma self-update",
        warning_text("Update available:")
    )
}

pub fn info(message: impl Display) {
    let look = Look::stdout();
    println!(
        "{} {}",
        look.paint(Role::Quiet, look.glyphs.bullet()),
        message
    );
}

/// The width stdout output lays out to: the terminal's (capped at 132), or
/// 80 when stdout is not a terminal and `COLUMNS` is unset.
pub(crate) fn display_width() -> usize {
    table::table_display_width(table::MAX_TABLE_WIDTH)
}

pub fn success_text(message: impl Display) -> String {
    success_text_on(Look::stdout(), message)
}

/// [`success_text`] in a given look (a card heading, a test).
pub(crate) fn success_text_on(look: Look, message: impl Display) -> String {
    format!(
        "{} {}",
        look.paint_bold(Role::Ok, look.glyphs.check()),
        message
    )
}

/// A `!` warning line. Styled for stderr, where every caller prints it.
pub fn warning_text(message: impl Display) -> String {
    let look = Look::stderr();
    format!("{} {}", look.paint_bold(Role::Warn, WARN), message)
}

/// A `✗` error line. Styled for stderr, where every caller prints it.
pub fn error_text(message: impl Display) -> String {
    let look = Look::stderr();
    format!(
        "{} {}",
        look.paint_bold(Role::Bad, look.glyphs.cross()),
        message
    )
}

/// A name or key you can type (an agent, a capability, a config key, in a
/// table), bold in the handle colour.
pub fn skill_name(name: &str) -> String {
    Look::stdout().paint_bold(Role::Handle, name)
}

/// A state word with its mark, in its role's colour (`● running`). With
/// colour off (piped output, for one) the cell is exactly the mark, a space
/// and the word; a word that names no state (a capability level) has no mark.
#[cfg(test)]
pub fn status_label(status: &str) -> String {
    status::status_label_on(Look::stdout(), status)
}

#[cfg(test)]
mod tests {
    use super::marks::Glyphs;
    use super::palette::Palette;
    use super::*;

    #[test]
    fn test_message_helpers_keep_plain_text() {
        assert!(success_text("Installed docs").contains("Installed docs"));
        assert!(warning_text("Skipped docs").contains("Skipped docs"));
        assert!(error_text("Failed docs").contains("Failed docs"));
        assert!(console::strip_ansi_codes(&status_label("running")).ends_with(" running"));
    }

    #[test]
    fn message_marks_have_ascii_twins() {
        let ascii = Look::forced(false, Palette::Ansi, Glyphs::Ascii);
        assert_eq!(success_text_on(ascii, "done"), "ok done");
        assert_eq!(note_text_on(ascii, "x"), "- note: x");
        let unicode = Look::forced(false, Palette::Ansi, Glyphs::Unicode);
        assert_eq!(success_text_on(unicode, "done"), "✓ done");
        assert_eq!(note_text_on(unicode, "x"), "• note: x");
    }

    #[test]
    fn test_update_notice_text_points_to_self_update_only() {
        let notice = update_notice_text("0.3.0", "0.4.0");

        assert!(notice.contains("Update available"));
        assert!(notice.contains("0.3.0"));
        assert!(notice.contains("0.4.0"));
        assert!(notice.contains("hekma self-update"));
        assert!(!notice.contains("cargo install"));
        assert!(!notice.contains("brew upgrade"));
        assert!(!notice.contains("github.com"));
    }

    #[test]
    fn test_print_helpers_do_not_panic() {
        let columns = [TableColumn::new("Name", 6, 12)];
        let rows = [vec![TableCell::plain("docs")]];
        print_table("Skills", &columns, &rows);
        update_notice("0.3.0", "0.4.0");
        info("x");
    }
}
