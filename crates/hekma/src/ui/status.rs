//! A state word's role and mark: lifecycle states, Run statuses and
//! capability levels, read from the cell's first word, so
//! `held (3 calls, oldest 12s)` is `held`.
//!
//! Colour means state and nothing else (D1, `dec-fvdj5v`), and every state
//! also carries a mark (`● running`), so colour is never the only signal.
//! Capability levels (`guaranteed`, `best-effort`, `unsupported`) are not
//! states: they take a colour and no mark.

use super::look::Look;
use super::marks::Mark;
use super::palette::Role;

/// The role of a STATUS, State or capability-level cell, read from its first
/// whitespace-delimited word.
pub(crate) fn status_role(status: &str) -> Role {
    match first_word(status) {
        // Lifecycle states, Run statuses and capability levels.
        "running" | "active" | "guaranteed" => Role::Ok,
        "paused" | "held" | "silent" | "stale" | "best-effort" => Role::Warn,
        "failed" => Role::Bad,
        "registered" | "stopped" | "ended" | "unsupported" => Role::Quiet,
        // Any other word, the passing `starting` and `stopping` included.
        _ => Role::Text,
    }
}

/// The mark a state word is drawn with, or `None` for a word that is not a
/// state (a capability level, an unknown word).
pub(crate) fn status_mark(status: &str) -> Option<Mark> {
    Some(match first_word(status) {
        "running" | "active" => Mark::Live,
        "starting" | "stopping" => Mark::Moving,
        "paused" | "held" => Mark::Parked,
        "silent" | "stale" => Mark::Quiet,
        "failed" => Mark::Failed,
        "stopped" | "ended" => Mark::Ended,
        "registered" => Mark::Registered,
        _ => return None,
    })
}

fn first_word(status: &str) -> &str {
    status.split_whitespace().next().unwrap_or("")
}

/// The plain text of a status cell: the mark, a space and the words, or the
/// words alone when they name no state. Its display width is what the
/// painted cell takes.
pub(crate) fn status_text(look: Look, status: &str) -> String {
    let status = status.trim();
    match status_mark(status) {
        Some(mark) => format!("{} {status}", look.glyphs.mark(mark)),
        None => status.to_string(),
    }
}

/// A state word in its role's colour on stdout, without its mark: for a word
/// inside a sentence (`hekma status`, `why`, `events`), where the word itself
/// carries the state. With colour off it is exactly the word.
pub(crate) fn state_word(status: &str) -> String {
    Look::stdout().paint(status_role(status), status.trim())
}

/// A state word with its mark, in its role's colour. With colour off the
/// cell is exactly [`status_text`].
pub(crate) fn status_label_on(look: Look, status: &str) -> String {
    look.paint(status_role(status), status_text(look, status))
}

#[cfg(test)]
mod tests {
    use super::super::marks::Glyphs;
    use super::super::palette::Palette;
    use super::*;

    #[test]
    fn every_state_word_the_cli_prints_has_its_role_and_mark() {
        use hekma_engine::{LifecycleState, RunStatus, SupportLevel};
        // Exhaustive on purpose: a new state, status or level fails to compile
        // here until someone decides its colour and mark.
        let lifecycle = |state: LifecycleState| match state {
            LifecycleState::Running => (Role::Ok, Some(Mark::Live)),
            LifecycleState::Paused => (Role::Warn, Some(Mark::Parked)),
            LifecycleState::Failed => (Role::Bad, Some(Mark::Failed)),
            LifecycleState::Registered => (Role::Quiet, Some(Mark::Registered)),
            LifecycleState::Stopped => (Role::Quiet, Some(Mark::Ended)),
            LifecycleState::Starting | LifecycleState::Stopping => (Role::Text, Some(Mark::Moving)),
        };
        for state in [
            LifecycleState::Registered,
            LifecycleState::Starting,
            LifecycleState::Running,
            LifecycleState::Paused,
            LifecycleState::Stopping,
            LifecycleState::Stopped,
            LifecycleState::Failed,
        ] {
            let word = state.as_str();
            assert_eq!(
                (status_role(word), status_mark(word)),
                lifecycle(state),
                "{state:?}"
            );
        }
        let run = |status: RunStatus| match status {
            RunStatus::Active => (Role::Ok, Some(Mark::Live)),
            RunStatus::Held => (Role::Warn, Some(Mark::Parked)),
            RunStatus::Silent | RunStatus::Stale => (Role::Warn, Some(Mark::Quiet)),
            RunStatus::Ended => (Role::Quiet, Some(Mark::Ended)),
        };
        for status in [
            RunStatus::Active,
            RunStatus::Held,
            RunStatus::Silent,
            RunStatus::Stale,
            RunStatus::Ended,
        ] {
            let word = status.as_str();
            assert_eq!(
                (status_role(word), status_mark(word)),
                run(status),
                "{status:?}"
            );
        }
        let level = |level: SupportLevel| match level {
            SupportLevel::Guaranteed => Role::Ok,
            SupportLevel::BestEffort => Role::Warn,
            SupportLevel::Unsupported => Role::Quiet,
        };
        for support in [
            SupportLevel::Guaranteed,
            SupportLevel::BestEffort,
            SupportLevel::Unsupported,
        ] {
            assert_eq!(status_role(support.as_str()), level(support), "{support:?}");
            // A capability level is not a state: no mark.
            assert_eq!(status_mark(support.as_str()), None, "{support:?}");
        }
    }

    #[test]
    fn a_status_is_read_from_its_first_word() {
        assert_eq!(status_role("held (3 calls, oldest 12s)"), Role::Warn);
        assert_eq!(status_role("held (2 calls)"), Role::Warn);
        assert_eq!(status_role("  active  "), Role::Ok);
        // A word that only starts like a state is not one.
        assert_eq!(status_role("runningish"), Role::Text);
        assert_eq!(status_mark("runningish"), None);
        assert_eq!(status_role("held,"), Role::Text);
        assert_eq!(status_role(""), Role::Text);
        // The retired skills manager's words are plain, with no mark.
        for word in ["installed", "missing", "not locked", "orphaned"] {
            assert_eq!(status_role(word), Role::Text, "{word}");
            assert_eq!(status_mark(word), None, "{word}");
        }
    }

    #[test]
    fn a_status_cell_is_its_mark_and_its_words_in_either_glyph_set() {
        let unicode = Look::forced(false, Palette::Ansi, Glyphs::Unicode);
        let ascii = Look::forced(false, Palette::Ansi, Glyphs::Ascii);
        assert_eq!(status_text(unicode, "running"), "● running");
        assert_eq!(status_text(ascii, "running"), "* running");
        assert_eq!(
            status_text(unicode, "held (3 calls, oldest 12s)"),
            "‖ held (3 calls, oldest 12s)"
        );
        assert_eq!(status_text(ascii, "registered"), "o registered");
        assert_eq!(status_text(unicode, "guaranteed"), "guaranteed");
        // With colour off the label is exactly the text.
        assert_eq!(status_label_on(unicode, "failed"), "✗ failed");
        // With colour on, the mark takes the word's colour.
        let colour = Look::forced(true, Palette::Ansi, Glyphs::Unicode);
        assert_eq!(
            status_label_on(colour, "paused"),
            "\u{1b}[33m‖ paused\u{1b}[0m"
        );
        assert_eq!(status_label_on(colour, "starting"), "~ starting");
    }
}
