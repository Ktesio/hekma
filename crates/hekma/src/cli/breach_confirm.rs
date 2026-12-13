//! The question before a limit change that breaches at once (`hekma budget
//! set`, `hekma policy create|change|delete`).
//!
//! A ceiling lowered to or below a Run's usage breaches in the same write,
//! and the Breach Action applies to the Run's next call at once. Before
//! such a write the CLI plans it (the dry run), and when anything would
//! fire it shows each Run, the dimension and scope, the usage against the
//! new ceiling and what the Breach Action does to the next call, on stderr.
//! On a terminal it then asks `Continue? [y/N]`; `--yes` skips the
//! question; with no terminal the change goes ahead after the warning, so
//! existing scripts keep working. A change that fires nothing (a raise
//! above the usage, a lowering that stays above it, most clears) and every
//! `--dry-run` ask nothing; a clear that hands a limit to a lower ceiling,
//! or a new Breach Action on a ceiling already at the usage, can fire and
//! is asked like any lowering. The Control API is unchanged.

use std::io::{BufRead, IsTerminal, Write};

use hekma_engine::{
    render_dollars_bare, BreachAction, BreachDimension, GovernanceDecision, Micros,
};

use super::fanout;

/// One Run a limit change would breach at once.
#[derive(Clone, Debug)]
pub(crate) struct FiredRun {
    pub run_id: String,
    /// The agent the Run belongs to, when the CLI knows it.
    pub agent: Option<String>,
    /// What would fire (from the dry run's `fired`).
    pub fired: Vec<GovernanceDecision>,
}

/// What a Breach Action does to the Run's next call.
pub(crate) fn next_call(action: BreachAction) -> &'static str {
    match action {
        BreachAction::Warn => "the next call is served, with a warning",
        BreachAction::Pause => "the next call is parked (the Run is paused)",
        BreachAction::Stop => "the Run is stopped, so there is no next call",
        BreachAction::Block => "the next call is refused with HTTP 402",
    }
}

/// A usage or ceiling figure: tokens as a count, dollars (micro-dollars)
/// through the currency module, labeled an estimate.
fn figure(dimension: BreachDimension, value: u64) -> String {
    match dimension {
        BreachDimension::Tokens => value.to_string(),
        BreachDimension::Dollars => format!(
            "est. {}",
            render_dollars_bare(Micros(i64::try_from(value).unwrap_or(i64::MAX)))
        ),
    }
}

/// One breach as a dry run's line names it: `tokens per-run at 300
/// (ceiling 100, warn)`.
pub(crate) fn breach_text(fired: &GovernanceDecision) -> String {
    format!(
        "{} {} at {} (ceiling {}, {})",
        fired.dimension.as_str(),
        fired.scope.as_str(),
        figure(fired.dimension, fired.observed),
        figure(fired.dimension, fired.limit),
        fired.action.as_str(),
    )
}

/// The warning: one line per breach, under a header.
pub(crate) fn warning(runs: &[FiredRun]) -> String {
    let mut out = String::from("This change breaches at once:\n");
    for run in runs {
        let who = match &run.agent {
            Some(agent) => format!("Run {} (agent {agent})", run.run_id),
            None => format!("Run {}", run.run_id),
        };
        for fired in &run.fired {
            out.push_str(&format!("  {who}: {}\n", at_once_line(fired)));
        }
    }
    out
}

/// What one breach at once means, in the warning's words (pure; shared by
/// the CLI's warning and `hekma top`'s budget editor): `tokens per-run: 300
/// used against the new ceiling 100; Breach Action warn: the next call is
/// served, with a warning`.
pub(crate) fn at_once_line(fired: &GovernanceDecision) -> String {
    format!(
        "{} {}: {} used against the new ceiling {}; Breach Action {}: {}",
        fired.dimension.as_str(),
        fired.scope.as_str(),
        figure(fired.dimension, fired.observed),
        figure(fired.dimension, fired.limit),
        fired.action.as_str(),
        next_call(fired.action),
    )
}

/// The line a change with no terminal to ask on prints before it goes
/// ahead.
pub(crate) const NO_TERMINAL_NOTE: &str = "There is no terminal to confirm on, so the change goes \
     ahead; pass --dry-run to see a change before making it.";

/// What the plan before a write found: the Runs that would breach at once,
/// and why any part of it could not be read (a state directory that
/// would not open, a store error, an unreadable Run). An unread plan is
/// never taken as "nothing fires".
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    pub runs: Vec<FiredRun>,
    pub unchecked: Vec<String>,
}

impl Plan {
    /// A plan that could not be read at all.
    pub(crate) fn unchecked(reason: impl std::fmt::Display) -> Self {
        Self {
            runs: Vec::new(),
            unchecked: vec![reason.to_string()],
        }
    }
}

/// The line for a plan that could not be read.
pub(crate) fn unchecked_line(reason: &str) -> String {
    format!("Could not check whether this change breaches at once ({reason}).")
}

/// Whether the change goes ahead. Nothing fires and everything was
/// checked: yes, and nothing is written to `out`. Otherwise the warning
/// (and a line for each part that could not be checked) goes to `out`;
/// then `--yes` goes ahead, no terminal goes ahead with
/// [`NO_TERMINAL_NOTE`] (stdin is never read), and a terminal is asked
/// `Continue? [y/N]` — only `y` or `yes` goes ahead.
pub(crate) fn go_ahead(
    plan: &Plan,
    yes: bool,
    is_terminal: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> std::io::Result<bool> {
    let fires = plan.runs.iter().any(|run| !run.fired.is_empty());
    if !fires && plan.unchecked.is_empty() {
        return Ok(true);
    }
    if fires {
        write!(out, "{}", warning(&plan.runs))?;
    }
    for reason in &plan.unchecked {
        writeln!(out, "{}", unchecked_line(reason))?;
    }
    if yes {
        out.flush()?;
        return Ok(true);
    }
    if !is_terminal {
        writeln!(out, "{NO_TERMINAL_NOTE}")?;
        out.flush()?;
        return Ok(true);
    }
    fanout::ask("Continue? [y/N] ", input, out)
}

/// [`go_ahead`] on the process's own stdin and stderr. It asks only when
/// BOTH are a terminal: the question goes to stderr, so a `2>file` run is
/// never left waiting on a prompt nobody sees.
pub(crate) fn confirm(plan: &Plan, yes: bool) -> Result<bool, Box<dyn std::error::Error>> {
    let stdin = std::io::stdin();
    let terminal = stdin.is_terminal() && std::io::stderr().is_terminal();
    Ok(go_ahead(
        plan,
        yes,
        terminal,
        &mut stdin.lock(),
        &mut std::io::stderr(),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hekma_engine::BreachScope;

    fn decision(
        dimension: BreachDimension,
        scope: BreachScope,
        action: BreachAction,
        limit: u64,
        observed: u64,
    ) -> GovernanceDecision {
        GovernanceDecision {
            dimension,
            scope,
            action,
            limit,
            observed,
        }
    }

    fn tokens(action: BreachAction) -> FiredRun {
        FiredRun {
            run_id: "run_01JZ6Q9G3S8V2X7K4M1N5P0R2T".to_string(),
            agent: Some("capped".to_string()),
            fired: vec![decision(
                BreachDimension::Tokens,
                BreachScope::PerRun,
                action,
                100,
                300,
            )],
        }
    }

    fn answer(runs: &[FiredRun], yes: bool, terminal: bool, typed: &str) -> (bool, String, usize) {
        let plan = Plan {
            runs: runs.to_vec(),
            unchecked: Vec::new(),
        };
        answer_plan(&plan, yes, terminal, typed)
    }

    fn answer_plan(plan: &Plan, yes: bool, terminal: bool, typed: &str) -> (bool, String, usize) {
        let mut input = std::io::Cursor::new(typed.as_bytes().to_vec());
        let mut out = Vec::new();
        let go = go_ahead(plan, yes, terminal, &mut input, &mut out).unwrap();
        (
            go,
            String::from_utf8(out).unwrap(),
            input.position() as usize,
        )
    }

    #[test]
    fn the_warning_names_each_run_breach_and_what_the_action_does_next() {
        // Cites int-9er2nz#ac7
        let text = warning(&[tokens(BreachAction::Block)]);
        assert!(text.starts_with("This change breaches at once"), "{text}");
        assert!(
            text.contains(
                "Run run_01JZ6Q9G3S8V2X7K4M1N5P0R2T (agent capped): tokens per-run: 300 used \
                 against the new ceiling 100; Breach Action block: the next call is refused \
                 with HTTP 402"
            ),
            "{text}"
        );
        for (action, effect) in [
            (BreachAction::Warn, "served, with a warning"),
            (BreachAction::Pause, "parked"),
            (BreachAction::Stop, "the Run is stopped"),
            (BreachAction::Block, "refused with HTTP 402"),
        ] {
            assert!(next_call(action).contains(effect), "{action:?}");
            assert!(warning(&[tokens(action)]).contains(effect), "{action:?}");
        }
        // Dollars render through the currency module as estimates; a Run
        // with no known agent is named alone.
        let run = FiredRun {
            run_id: "run_x".to_string(),
            agent: None,
            fired: vec![decision(
                BreachDimension::Dollars,
                BreachScope::Cumulative,
                BreachAction::Pause,
                3_000_000,
                3_200_000,
            )],
        };
        let text = warning(&[run]);
        let used = render_dollars_bare(Micros(3_200_000));
        let ceiling = render_dollars_bare(Micros(3_000_000));
        assert!(
            text.contains(&format!(
                "  Run run_x: dollars cumulative: est. {used} used against the new ceiling est. \
                 {ceiling}; Breach Action pause"
            )),
            "{text}"
        );
    }

    #[test]
    fn a_dry_run_line_names_the_breach_with_the_currency_module() {
        // Cites int-9er2nz#ac4
        let run = tokens(BreachAction::Warn);
        assert_eq!(
            breach_text(&run.fired[0]),
            "tokens per-run at 300 (ceiling 100, warn)"
        );
        let dollars = decision(
            BreachDimension::Dollars,
            BreachScope::PerRun,
            BreachAction::Block,
            1_000_000,
            1_500_000,
        );
        assert_eq!(
            breach_text(&dollars),
            format!(
                "dollars per-run at est. {} (ceiling est. {}, block)",
                render_dollars_bare(Micros(1_500_000)),
                render_dollars_bare(Micros(1_000_000))
            )
        );
    }

    #[test]
    fn nothing_firing_goes_ahead_silently_without_reading_stdin() {
        // Cites int-9er2nz#ac3
        for runs in [
            Vec::new(),
            vec![FiredRun {
                fired: Vec::new(),
                ..tokens(BreachAction::Warn)
            }],
        ] {
            for terminal in [true, false] {
                let (go, shown, read) = answer(&runs, false, terminal, "n\n");
                assert!(go);
                assert_eq!(shown, "");
                assert_eq!(read, 0, "stdin untouched");
            }
        }
    }

    #[test]
    fn yes_warns_and_goes_ahead_without_asking() {
        // Cites int-9er2nz#ac2
        for terminal in [true, false] {
            let (go, shown, read) = answer(&[tokens(BreachAction::Pause)], true, terminal, "n\n");
            assert!(go);
            assert!(shown.contains("breaches at once"), "{shown}");
            assert!(!shown.contains("Continue?"), "{shown}");
            assert!(!shown.contains("no terminal"), "{shown}");
            assert_eq!(read, 0, "stdin untouched");
        }
    }

    #[test]
    fn no_terminal_warns_and_goes_ahead_without_reading_stdin() {
        // Cites int-9er2nz#ac1
        let (go, shown, read) = answer(&[tokens(BreachAction::Block)], false, false, "n\n");
        assert!(go);
        assert!(shown.contains("breaches at once"), "{shown}");
        assert!(shown.ends_with(&format!("{NO_TERMINAL_NOTE}\n")), "{shown}");
        assert!(!shown.contains("Continue?"), "{shown}");
        assert_eq!(read, 0, "a pipe is never read");
    }

    #[test]
    fn a_plan_that_could_not_be_read_is_said_and_asked_like_a_breach() {
        // Cites int-9er2nz#ac6
        let plan = Plan::unchecked("the store is locked");
        let (go, shown, _) = answer_plan(&plan, false, true, "n\n");
        assert!(!go, "a terminal answering no changes nothing");
        assert!(
            shown.contains(
                "Could not check whether this change breaches at once (the store is locked)."
            ),
            "{shown}"
        );
        assert!(!shown.contains("This change breaches"), "{shown}");
        assert!(shown.ends_with("Continue? [y/N] "), "{shown}");
        let (go, _, _) = answer_plan(&plan, false, true, "y\n");
        assert!(go);
        // Cites int-9er2nz#ac1: no terminal says so and goes ahead.
        let (go, shown, read) = answer_plan(&plan, false, false, "n\n");
        assert!(go);
        assert!(shown.contains("Could not check"), "{shown}");
        assert!(shown.ends_with(&format!("{NO_TERMINAL_NOTE}\n")), "{shown}");
        assert_eq!(read, 0);
        // A breach and an unread part are both shown.
        let both = Plan {
            runs: vec![tokens(BreachAction::Block)],
            unchecked: vec!["Run run_x: unreadable".to_string()],
        };
        let (_, shown, _) = answer_plan(&both, true, true, "");
        assert!(shown.contains("This change breaches at once"), "{shown}");
        assert!(shown.contains("(Run run_x: unreadable)"), "{shown}");
    }

    #[test]
    fn a_terminal_is_asked_and_only_yes_goes_ahead() {
        // Cites int-9er2nz#ac6
        for (typed, expected) in [
            ("y\n", true),
            ("Y\n", true),
            ("yes\n", true),
            (" YES \n", true),
            ("\n", false),
            ("n\n", false),
            ("no\n", false),
            ("sure\n", false),
            ("", false),
        ] {
            let (go, shown, _) = answer(&[tokens(BreachAction::Warn)], false, true, typed);
            assert_eq!(go, expected, "{typed:?}");
            assert!(shown.contains("breaches at once"), "{shown}");
            assert!(shown.ends_with("Continue? [y/N] "), "{shown}");
            assert!(!shown.contains("no terminal"), "{shown}");
        }
    }
}
