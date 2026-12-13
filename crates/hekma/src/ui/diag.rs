//! The error block every failed command prints on stderr:
//!
//! ```text
//! ✗ error: No Agent Instance named 'echo' is registered
//!   did you mean: echo1
//!   fix:  List the Fleet with: hekma agent list
//!   code: hekma::agent::not_found · exit 3
//! ```
//!
//! Drawn by hand from the diagnostic's message, its [`Parts`] and its miette
//! code (miette's own graphical renderer is not used: it would bring its
//! dependencies and a second look). Each line is a piece of the message, so
//! the block never says more than the message does; a message that does not
//! split is the headline alone. The code and the exit number are always the
//! last line.

use super::look::Look;
use super::palette::Role;
use crate::error::{structured, Parts};

/// The labels' column: `code: ` is the widest.
const LABEL_WIDTH: usize = 6;

/// What one error block says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Block {
    /// The first line, after `error:`.
    pub(crate) headline: String,
    /// Why it happened.
    pub(crate) why: Option<String>,
    /// A registered name close to the one that was not found.
    pub(crate) did_you_mean: Option<String>,
    /// What to do about it.
    pub(crate) fix: Option<String>,
    /// The miette code, for the CLI's own diagnostics.
    pub(crate) code: Option<&'static str>,
    /// The process exit code.
    pub(crate) exit: i32,
}

impl Block {
    /// The block for `err`, which exits with `exit`.
    pub(crate) fn of(err: &(dyn std::error::Error + 'static), exit: i32) -> Self {
        match structured(err) {
            Some(view) => {
                let Parts {
                    head, why, help, ..
                } = view.parts;
                Self {
                    headline: head.clone().unwrap_or_else(|| view.message.to_string()),
                    why: why.clone(),
                    did_you_mean: None,
                    fix: help.clone(),
                    code: Some(view.code),
                    exit,
                }
            }
            None => Self {
                headline: err.to_string(),
                exit,
                ..Self::default()
            },
        }
    }

    /// The same block, offering `name` as the one that was meant.
    pub(crate) fn suggesting(mut self, name: Option<String>) -> Self {
        self.did_you_mean = name;
        self
    }

    /// The block as lines of text, in `look`. With `width`, long values
    /// wrap under their own column (a terminal); without, each stays one
    /// line (a pipe or a log file, where a reader greps).
    pub(crate) fn render(&self, look: Look, width: Option<usize>) -> String {
        let error_label = format!("{} error:", look.glyphs.cross());
        let lead = format!("{} ", look.paint_bold(Role::Bad, &error_label));
        let mut out = String::new();
        out.push_str(&lead);
        out.push_str(&wrapped(
            &self.headline,
            width.map(|w| w.saturating_sub(error_label.chars().count() + 1)),
            error_label.chars().count() + 1,
        ));
        out.push('\n');
        if let Some(why) = &self.why {
            labelled(&mut out, look, "why:", why, width);
        }
        if let Some(name) = &self.did_you_mean {
            out.push_str("  ");
            out.push_str(&look.paint(Role::Quiet, "did you mean:"));
            out.push(' ');
            out.push_str(&look.paint_bold(Role::Handle, name));
            out.push('\n');
        }
        if let Some(fix) = &self.fix {
            labelled(&mut out, look, "fix:", fix, width);
        }
        let exit = format!("exit {}", self.exit);
        let code = match self.code {
            Some(code) => format!("{code} {} {exit}", look.glyphs.dot()),
            None => exit,
        };
        out.push_str("  ");
        out.push_str(&look.paint(Role::Quiet, format!("{:<LABEL_WIDTH$}{code}", "code:")));
        out.push('\n');
        out
    }
}

/// One `  label value` line, the value wrapped under its column.
fn labelled(out: &mut String, look: Look, label: &str, value: &str, width: Option<usize>) {
    let indent = 2 + LABEL_WIDTH;
    out.push_str("  ");
    out.push_str(&look.paint(Role::Quiet, format!("{label:<LABEL_WIDTH$}")));
    out.push_str(&wrapped(
        value,
        width.map(|w| w.saturating_sub(indent)),
        indent,
    ));
    out.push('\n');
}

/// `text` folded at word boundaries to `width` columns, each further line
/// indented by `indent` spaces; unchanged without a width, or when the width
/// leaves no room. A word longer than the width stays whole on its line.
pub(crate) fn wrapped(text: &str, width: Option<usize>, indent: usize) -> String {
    let Some(width) = width.filter(|width| *width >= 20) else {
        return text.to_string();
    };
    let pad = " ".repeat(indent);
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split(' ').filter(|word| !word.is_empty()) {
            let fits = current.is_empty()
                || console::measure_text_width(&current) + 1 + console::measure_text_width(word)
                    <= width;
            if !fits {
                lines.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        lines.push(current);
    }
    lines.join(&format!("\n{pad}"))
}

/// The edit distance between `a` and `b`: the fewest single-character
/// insertions, deletions and substitutions that turn one into the other.
pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut current = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != *cb);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        previous = current;
    }
    previous[b.len()]
}

/// The candidate closest to `wanted`, when one is close enough to be the
/// one meant: at most two edits away, and fewer edits than `wanted` has
/// characters (so `a` never suggests `b`). A tie goes to the first
/// candidate in name order, so the answer never depends on listing order.
pub(crate) fn nearest<'a>(
    wanted: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let mut best: Option<(usize, &str)> = None;
    for candidate in candidates {
        if candidate == wanted {
            continue;
        }
        let distance = edit_distance(wanted, candidate);
        if distance > 2 || distance >= wanted.chars().count() {
            continue;
        }
        let better = match best {
            None => true,
            Some((d, name)) => distance < d || (distance == d && candidate < name),
        };
        if better {
            best = Some((distance, candidate));
        }
    }
    best.map(|(_, name)| name.to_string())
}

/// The name a refusal is about, when it offers a near name (an agent that is
/// not registered).
pub(crate) fn subject<'a>(err: &'a (dyn std::error::Error + 'static)) -> Option<&'a str> {
    err.downcast_ref::<crate::error::AgentNotFound>()?
        .parts
        .subject
        .as_deref()
}

#[cfg(test)]
mod tests {
    use super::super::marks::Glyphs;
    use super::super::palette::Palette;
    use super::*;
    use crate::error::{AgentNotFound, RunInvalidState};

    fn plain() -> Look {
        Look::forced(false, Palette::Ansi, Glyphs::Unicode)
    }

    // Cites int-zmhadn#ac1

    #[test]
    fn a_split_diagnostic_prints_its_headline_fix_and_code() {
        let err: Box<dyn std::error::Error> = Box::new(
            AgentNotFound::split(
                "No Agent Instance named 'echo' is registered",
                ". ",
                "List the Fleet with: hekma agent list",
            )
            .about("echo"),
        );
        assert_eq!(subject(err.as_ref()), Some("echo"));
        let block = Block::of(err.as_ref(), 3).suggesting(Some("echo1".into()));
        assert_eq!(
            block.render(plain(), None),
            "✗ error: No Agent Instance named 'echo' is registered\n\
             \x20 did you mean: echo1\n\
             \x20 fix:  List the Fleet with: hekma agent list\n\
             \x20 code: hekma::agent::not_found · exit 3\n"
        );
    }

    #[test]
    fn a_reason_gets_its_own_line_and_ascii_folds_the_marks() {
        let err: Box<dyn std::error::Error> = Box::new(RunInvalidState::split_why(
            "`hold` on Run run_A is refused",
            ": ",
            "none of its model calls can reach the metering proxy",
            " - ",
            "open the Run with a Run Key",
        ));
        let ascii = Look::forced(false, Palette::Ansi, Glyphs::Ascii);
        assert_eq!(
            Block::of(err.as_ref(), 4).render(ascii, None),
            "x error: `hold` on Run run_A is refused\n\
             \x20 why:  none of its model calls can reach the metering proxy\n\
             \x20 fix:  open the Run with a Run Key\n\
             \x20 code: hekma::run::invalid_state - exit 4\n"
        );
    }

    #[test]
    fn an_unsplit_or_foreign_error_is_a_headline_and_its_exit() {
        let err: Box<dyn std::error::Error> = "connection reset".into();
        assert_eq!(
            Block::of(err.as_ref(), 1).render(plain(), None),
            "✗ error: connection reset\n  code: exit 1\n"
        );
        assert_eq!(subject(err.as_ref()), None);
        let plain_not_found: Box<dyn std::error::Error> = Box::new(AgentNotFound {
            message: "gone".into(),
            ..Default::default()
        });
        assert_eq!(subject(plain_not_found.as_ref()), None);
    }

    #[test]
    fn colour_paints_the_label_red_and_the_rest_quiet() {
        let on = Look::forced(true, Palette::Ansi, Glyphs::Unicode);
        let err: Box<dyn std::error::Error> = "boom".into();
        let text = Block::of(err.as_ref(), 1).render(on, None);
        assert!(
            text.starts_with("\u{1b}[31m\u{1b}[1m✗ error:\u{1b}[0m boom"),
            "{text:?}"
        );
        assert_eq!(
            console::strip_ansi_codes(&text),
            "✗ error: boom\n  code: exit 1\n"
        );
    }

    #[test]
    fn long_values_wrap_under_their_column_on_a_terminal_only() {
        let err: Box<dyn std::error::Error> = Box::new(AgentNotFound::split(
            "one two three four five six seven eight nine ten eleven twelve",
            ". ",
            "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda",
        ));
        let block = Block::of(err.as_ref(), 3);
        let wide = block.render(plain(), None);
        assert_eq!(wide.lines().count(), 3, "{wide}");
        let narrow = block.render(plain(), Some(40));
        for line in narrow.lines() {
            assert!(console::measure_text_width(line) <= 40, "{line:?}");
        }
        // The headline hangs under its text, past `✗ error: ` (nine
        // columns); the fix under its value, past `  fix:  ` (eight).
        assert!(
            narrow.contains("\n         seven"),
            "the headline hangs: {narrow}"
        );
        assert!(narrow.contains("\n        zeta"), "the fix hangs: {narrow}");
        assert_eq!(wrapped("a b", Some(5), 2), "a b", "too narrow to wrap");
        assert_eq!(wrapped("x\ny", None, 2), "x\ny");
        assert_eq!(
            wrapped("aaaaaaaaaaaaaaaaaaaaaaaaa b", Some(20), 2),
            "aaaaaaaaaaaaaaaaaaaaaaaaa\n  b"
        );
    }

    #[test]
    fn the_edit_distance_and_the_nearest_name() {
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("echo", "echo1"), 1);
        assert_eq!(edit_distance("same", "same"), 0);
        let fleet = ["demo", "echo1", "echo2", "second"];
        assert_eq!(
            nearest("echo", fleet),
            Some("echo1".into()),
            "ties go to name order"
        );
        assert_eq!(nearest("secnod", fleet), Some("second".into()));
        assert_eq!(nearest("zzzzzz", fleet), None, "nothing close");
        assert_eq!(
            nearest("a", ["b"]),
            None,
            "one letter never suggests another"
        );
        assert_eq!(
            nearest("demo", fleet),
            None,
            "an exact name is not a suggestion"
        );
        assert_eq!(nearest("ech", ["echo2", "echo1"]), Some("echo1".into()));
    }
}
