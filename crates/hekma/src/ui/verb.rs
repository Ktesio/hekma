//! What a lifecycle verb says when it has acted:
//!
//! ```text
//! ✓ echo1 started   ○ registered → ● running   session · host pid 4812
//! ✓ echo1 stopped   ● running → ■ stopped   after 12 s
//! ```
//!
//! The agent, the verb, the state it left and the state it is in now (each
//! with its mark, `ui::status`), then the facts that go with it. A state
//! that could not be read before the act is left out rather than guessed.

use super::look::Look;
use super::palette::Role;
use super::status::status_label_on;

/// The arrow between two states, with its ASCII twin.
fn arrow(look: Look) -> &'static str {
    match look.glyphs {
        super::marks::Glyphs::Unicode => "→",
        super::marks::Glyphs::Ascii => "->",
    }
}

/// `✓ <name> <past>   <prior> → <now>   <facts joined by ·>`.
pub(crate) fn transition_line(
    look: Look,
    name: &str,
    past: &str,
    prior: Option<&str>,
    now: &str,
    facts: &[String],
) -> String {
    let mut line = format!(
        "{} {} {past}   ",
        look.paint_bold(Role::Ok, look.glyphs.check()),
        look.paint_bold(Role::Handle, name),
    );
    if let Some(prior) = prior {
        line.push_str(&status_label_on(look, prior));
        line.push(' ');
        line.push_str(&look.paint(Role::Quiet, arrow(look)));
        line.push(' ');
    }
    line.push_str(&status_label_on(look, now));
    let facts: Vec<&str> = facts
        .iter()
        .map(String::as_str)
        .filter(|fact| !fact.is_empty())
        .collect();
    if !facts.is_empty() {
        line.push_str("   ");
        line.push_str(&look.paint(Role::Quiet, facts.join(&format!(" {} ", look.glyphs.dot()))));
    }
    line
}

/// One set row: the Run, its agent (`—` for none), the agent's state
/// before and after (either may be unknown) and the rest of its line.
pub(crate) type SetRow = (String, String, Option<String>, Option<String>, String);

/// A wait in whole seconds, as the verb line says it (`after 12 s`).
pub(crate) fn after(elapsed: std::time::Duration) -> String {
    format!("after {} s", elapsed.as_secs())
}

/// A set act's summary: `✓ Stopped 2 Runs matching env=x`.
pub(crate) fn set_summary(look: Look, past: &str, count: usize, selector: &str) -> String {
    let mut chars = past.chars();
    let past = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
        None => String::new(),
    };
    let runs = if count == 1 { "Run" } else { "Runs" };
    format!(
        "{} {past} {count} {runs} matching {}",
        look.paint_bold(Role::Ok, look.glyphs.check()),
        look.paint(Role::Handle, selector)
    )
}

/// One set row per Run, its columns aligned across the rows:
/// `  <run id>   <agent>   <prior> → <now><detail>`. `rows` holds each
/// Run's id, its agent (`—` for none), the agent's state before and after
/// (either may be unknown) and the rest of its line.
pub(crate) fn set_rows(look: Look, rows: &[SetRow]) -> Vec<String> {
    let id_width = rows
        .iter()
        .map(|row| row.0.chars().count())
        .max()
        .unwrap_or(0);
    let agent_width = rows
        .iter()
        .map(|row| row.1.chars().count())
        .max()
        .unwrap_or(0);
    rows.iter()
        .map(|(run, agent, prior, now, detail)| {
            let mut line = format!(
                "  {run:<id_width$}   {}{}",
                look.paint(Role::Handle, agent),
                " ".repeat(agent_width - agent.chars().count())
            );
            let states = match (prior, now) {
                (Some(prior), Some(now)) => format!(
                    "{} {} {}",
                    status_label_on(look, prior),
                    look.paint(Role::Quiet, arrow(look)),
                    status_label_on(look, now)
                ),
                (None, Some(now)) => status_label_on(look, now),
                _ => String::new(),
            };
            if !states.is_empty() {
                line.push_str("   ");
                line.push_str(&states);
            }
            line.push_str(detail);
            line.trim_end().to_string()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::marks::Glyphs;
    use super::super::palette::Palette;
    use super::*;

    fn plain(glyphs: Glyphs) -> Look {
        Look::forced(false, Palette::Ansi, glyphs)
    }

    #[test]
    fn a_verb_line_names_both_states_and_its_facts() {
        let look = plain(Glyphs::Unicode);
        assert_eq!(
            transition_line(
                look,
                "echo1",
                "started",
                Some("registered"),
                "running",
                &["session".into(), "host pid 4812".into()]
            ),
            "✓ echo1 started   ○ registered → ● running   session · host pid 4812"
        );
        assert_eq!(
            transition_line(look, "echo1", "stopped", None, "stopped", &[String::new()]),
            "✓ echo1 stopped   ■ stopped",
            "an unread prior state and an empty fact are left out"
        );
        assert_eq!(
            transition_line(
                plain(Glyphs::Ascii),
                "a",
                "paused",
                Some("running"),
                "paused",
                &[after(std::time::Duration::from_millis(2_900))]
            ),
            "ok a paused   * running -> = paused   after 2 s"
        );
    }

    #[test]
    fn colour_paints_the_marks_and_keeps_the_text() {
        let on = Look::forced(true, Palette::Ansi, Glyphs::Unicode);
        let line = transition_line(on, "a", "started", Some("registered"), "running", &[]);
        assert!(line.contains('\u{1b}'), "{line:?}");
        assert_eq!(
            console::strip_ansi_codes(&line),
            "✓ a started   ○ registered → ● running"
        );
    }

    #[test]
    fn a_set_prints_one_summary_and_aligned_rows() {
        let look = plain(Glyphs::Unicode);
        assert_eq!(
            set_summary(look, "stopped", 2, "env=x"),
            "✓ Stopped 2 Runs matching env=x"
        );
        assert_eq!(
            set_summary(look, "paused", 1, "a=b"),
            "✓ Paused 1 Run matching a=b"
        );
        assert_eq!(set_summary(look, "", 0, "a=b"), "✓  0 Runs matching a=b");
        let rows = set_rows(
            look,
            &[
                (
                    "run_A".into(),
                    "a1".into(),
                    Some("running".into()),
                    Some("stopped".into()),
                    String::new(),
                ),
                (
                    "run_LONGER".into(),
                    "agent2".into(),
                    None,
                    Some("stopped".into()),
                    " — timed out".into(),
                ),
                (
                    "run_C".into(),
                    "—".into(),
                    None,
                    None,
                    " (its model calls)".into(),
                ),
            ],
        );
        assert_eq!(
            rows,
            vec![
                "  run_A        a1       ● running → ■ stopped",
                "  run_LONGER   agent2   ■ stopped — timed out",
                "  run_C        —      (its model calls)",
            ]
        );
    }
}
