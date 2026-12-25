//! `hekma --help`: the commands in groups, with the first three commands to
//! run.
//!
//! clap 4.6 has one heading for all of a command's subcommands
//! (`subcommand_help_heading`), not one per group, so the top-level help is a
//! template written here. Each line's description is read from the command
//! tree as clap would print it, so a description never drifts; a test checks
//! that every visible subcommand sits in exactly one group, so a new command
//! cannot go missing from the help.

use clap::builder::styling::{Style, Styles};
use clap::Command;

/// The top-level commands, in the order the help lists them.
pub(crate) const GROUPS: &[(&str, &[&str])] = &[
    ("Agents", &["agent"]),
    (
        "See what happens",
        &[
            "status",
            "events",
            "why",
            // `hekma top` is behind the default-on `top` feature (D2).
            #[cfg(feature = "top")]
            "top",
        ],
    ),
    ("Runs", &["ps", "run", "label", "budget", "policy"]),
    (
        "Steer on the wire",
        &["hold", "release", "reroute", "reject"],
    ),
    ("Metering proxy", &["binding", "proxy", "calls"]),
    (
        "Host and this binary",
        &["serve", "apply", "doctor", "self-update", "help"],
    ),
];

/// clap's description of its own `help` command.
const HELP_ABOUT: &str = "Print this message or the help of the given subcommand(s)";

/// The three commands a first session runs, in order.
const START_HERE: &[&str] = &[
    "hekma agent register <name> --kind <kind>",
    "hekma agent start <name>",
    "hekma ps",
];

fn styled(style: &Style, text: &str) -> String {
    format!("{}{text}{}", style.render(), style.render_reset())
}

/// The help template for `command` (the top-level `hekma`), its headings and
/// command names in `styles`. clap strips the styles when its output is not
/// coloured.
pub(crate) fn grouped_template(command: &Command, styles: &Styles) -> String {
    let header = styles.get_header();
    let literal = styles.get_literal();
    let width = GROUPS
        .iter()
        .flat_map(|(_, names)| names.iter())
        .map(|name| name.len())
        .max()
        .unwrap_or(0);
    let mut out = String::from("{before-help}{about-with-newline}\n{usage-heading} {usage}\n");
    for (title, names) in GROUPS {
        out.push('\n');
        out.push_str(&styled(header, &format!("{title}:")));
        out.push('\n');
        for name in *names {
            let about = command
                .get_subcommands()
                .find(|sub| sub.get_name() == *name)
                .and_then(|sub| sub.get_about())
                .map(|about| about.to_string())
                // clap adds `help` when it builds the command, after this
                // template is written: its line is clap's own words.
                .unwrap_or_else(|| HELP_ABOUT.to_string());
            let pad = " ".repeat(width - name.len());
            out.push_str(&format!("  {}{pad}  {about}\n", styled(literal, name)));
        }
    }
    out.push('\n');
    out.push_str(&styled(header, "Start here:"));
    out.push('\n');
    for line in START_HERE {
        out.push_str(&format!("  {}\n", styled(literal, line)));
    }
    out.push('\n');
    out.push_str(&styled(header, "Options:"));
    out.push_str("\n{options}{after-help}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Cites int-zmhadn#ac2

    #[test]
    fn every_visible_command_sits_in_exactly_one_group() {
        // `help` is clap's own, added when the command is built.
        let mut command = crate::cli_command_for_tests();
        command.build();
        let visible: Vec<String> = command
            .get_subcommands()
            .filter(|sub| !sub.is_hide_set())
            .map(|sub| sub.get_name().to_string())
            .collect();
        let grouped: Vec<&str> = GROUPS
            .iter()
            .flat_map(|(_, names)| names.iter().copied())
            .collect();
        for name in &visible {
            assert_eq!(
                grouped.iter().filter(|grouped| *grouped == name).count(),
                1,
                "`{name}` must sit in exactly one help group (ui/help.rs GROUPS)"
            );
        }
        for name in &grouped {
            assert!(
                visible.iter().any(|visible| visible == name),
                "`{name}` is grouped but is not a visible command"
            );
        }
    }

    #[test]
    fn the_rendered_help_lists_every_group_command_and_description() {
        let mut command = crate::cli_command_for_tests();
        let help = command.render_help().to_string();
        for (title, names) in GROUPS {
            assert!(help.contains(&format!("{title}:")), "{help}");
            for name in *names {
                assert!(
                    help.lines()
                        .any(|line| line.trim_start().starts_with(&format!("{name} "))),
                    "`{name}` has its own line: {help}"
                );
            }
        }
        assert!(
            help.contains("Manage Agent Instances in the Fleet"),
            "{help}"
        );
        // clap's own `help` line is clap's words, checked against clap.
        let mut built = crate::cli_command_for_tests();
        built.build();
        let clap_help = built
            .find_subcommand("help")
            .and_then(|help| help.get_about())
            .map(|about| about.to_string());
        assert_eq!(clap_help.as_deref(), Some(HELP_ABOUT));
        assert!(help.contains(HELP_ABOUT), "{help}");
        assert!(help.contains("Start here:"), "{help}");
        assert!(
            help.contains("hekma agent register <name> --kind <kind>"),
            "{help}"
        );
        assert!(help.contains("--color <WHEN>"), "{help}");
        assert!(help.contains("Usage: hekma"), "{help}");
        assert!(help.contains("Repository:"), "the footer stays: {help}");
        assert!(
            !help.contains('\u{1b}'),
            "colour off renders plain: {help:?}"
        );
        assert!(
            !help.contains("{options}"),
            "every placeholder is filled: {help}"
        );
    }
}
