//! `--color auto|always|never`, the colour variables and the per-stream
//! decision, end to end through the real `hekma` binary.
//!
//! Every run here strips the colour variables the test runner may carry
//! (`NO_COLOR`, `CLICOLOR_FORCE`, `CLICOLOR`, `TERM`) and sets back only the
//! ones a case names, so a developer's terminal settings never decide a
//! result. Both streams are pipes, so with nothing set no colour is expected:
//! `--color always` or `CLICOLOR_FORCE` is how a case asks for it.
//! `COLUMNS` is pinned too: a pipe's default width is 80 on Unix but 79 on
//! Windows, which would clip the state cell differently.

mod helpers;

use std::path::Path;
use std::process::Command;

use helpers::{KtRun, TestContext};

const ESC: char = '\u{1b}';

/// The variables that rule on colour; each run starts with none of them.
const COLOUR_VARS: [&str; 4] = ["NO_COLOR", "CLICOLOR_FORCE", "CLICOLOR", "TERM"];

fn hekma(args: &[&str], state_dir: &Path, env: &[(&str, &str)]) -> KtRun {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hekma"));
    command
        .args(args)
        .env("KTESIO_NO_UPDATE_CHECK", "1")
        .env("KTESIO_STATE_DIR", state_dir)
        .env("COLUMNS", "120");
    for name in COLOUR_VARS {
        command.env_remove(name);
    }
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().expect("run hekma");
    KtRun {
        success: output.status.success(),
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// A state dir holding one registered `mock` agent, so `agent list` prints a
/// table with a state word in it.
fn fleet() -> (TestContext, std::path::PathBuf) {
    let ctx = TestContext::new();
    let state = ctx.project_dir.join("state");
    let run = hekma(
        &["agent", "register", "demo", "--kind", "mock"],
        &state,
        &[],
    );
    assert_eq!(run.code, Some(0), "register: {}", run.stderr);
    (ctx, state)
}

fn coloured(text: &str) -> bool {
    text.contains(ESC)
}

#[test]
fn clicolor_force_colours_a_pipe_and_the_flag_overrides_every_variable() {
    let (_ctx, state) = fleet();
    let list = ["agent", "list"];

    let plain = hekma(&list, &state, &[]);
    assert_eq!(plain.code, Some(0), "{}", plain.stderr);
    assert!(!coloured(&plain.stdout), "a pipe gets no colour by default");

    let forced = hekma(&list, &state, &[("CLICOLOR_FORCE", "1")]);
    assert!(coloured(&forced.stdout), "CLICOLOR_FORCE colours a pipe");
    // `registered` is dim, SGR 2.
    assert!(
        forced.stdout.contains("\u{1b}[2mregistered\u{1b}[0m"),
        "{:?}",
        forced.stdout
    );

    let never = hekma(
        &["--color", "never", "agent", "list"],
        &state,
        &[("CLICOLOR_FORCE", "1")],
    );
    assert!(
        !coloured(&never.stdout),
        "--color never beats CLICOLOR_FORCE"
    );

    // The flag is global: after the subcommand it rules the same way.
    let always_after = hekma(
        &["agent", "list", "--color", "always"],
        &state,
        &[("NO_COLOR", "1")],
    );
    assert!(
        coloured(&always_after.stdout),
        "--color always beats NO_COLOR"
    );

    // Without the flag, NO_COLOR beats CLICOLOR_FORCE, which beats TERM=dumb.
    let both = hekma(&list, &state, &[("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")]);
    assert!(!coloured(&both.stdout), "NO_COLOR beats CLICOLOR_FORCE");
    let empty_no_color = hekma(&list, &state, &[("NO_COLOR", ""), ("CLICOLOR_FORCE", "1")]);
    assert!(
        !coloured(&empty_no_color.stdout),
        "NO_COLOR counts at any value"
    );
    let dumb = hekma(&list, &state, &[("CLICOLOR_FORCE", "1"), ("TERM", "dumb")]);
    assert!(coloured(&dumb.stdout), "CLICOLOR_FORCE beats TERM=dumb");
    let force_zero = hekma(&list, &state, &[("CLICOLOR_FORCE", "0")]);
    assert!(
        !coloured(&force_zero.stdout),
        "CLICOLOR_FORCE=0 forces nothing"
    );

    // Colour never changes the words: strip the escapes and the text matches.
    assert_eq!(strip_ansi(&forced.stdout), plain.stdout);
}

#[test]
fn json_stdout_and_exit_codes_are_the_same_under_every_colour_setting() {
    let (_ctx, state) = fleet();
    for args in [
        &["agent", "list", "--json"][..],
        &["agent", "show", "demo", "--json"][..],
        &["ps", "--all", "--json"][..],
        &["agent", "show", "nobody", "--json"][..],
    ] {
        let base = hekma(args, &state, &[]);
        for (flag, env) in [
            ("always", &[][..]),
            ("never", &[][..]),
            ("auto", &[("CLICOLOR_FORCE", "1")][..]),
            ("auto", &[("NO_COLOR", "1")][..]),
        ] {
            let mut with_flag = vec!["--color", flag];
            with_flag.extend_from_slice(args);
            let run = hekma(&with_flag, &state, env);
            assert_eq!(
                run.stdout,
                base.stdout,
                "`hekma {}` under {env:?}: stdout must be byte-identical",
                with_flag.join(" ")
            );
            assert!(!coloured(&run.stdout), "--json carries no colour");
            assert_eq!(run.code, base.code, "`hekma {}`", with_flag.join(" "));
        }
    }
}

#[test]
fn an_error_is_styled_for_stderr_even_when_stdout_is_piped() {
    let (_ctx, state) = fleet();
    let missing = ["agent", "show", "nobody"];

    let always = hekma(
        &[&["--color", "always"][..], &missing[..]].concat(),
        &state,
        &[],
    );
    assert_eq!(always.code, Some(3), "not found: {}", always.stderr);
    assert!(
        always.stderr.starts_with("\u{1b}[31m\u{1b}[1m✗\u{1b}[0m "),
        "a red, bold ✗ on stderr: {:?}",
        always.stderr
    );

    let never = hekma(
        &[&["--color", "never"][..], &missing[..]].concat(),
        &state,
        &[("CLICOLOR_FORCE", "1")],
    );
    assert_eq!(never.code, Some(3));
    assert!(never.stderr.starts_with("✗ "), "{:?}", never.stderr);
    assert!(!coloured(&never.stderr));
}

#[test]
fn clap_usage_errors_and_help_obey_the_flag_given_before_parsing() {
    let (_ctx, state) = fleet();

    let never = hekma(
        &["--color", "never", "bogus"],
        &state,
        &[("CLICOLOR_FORCE", "1")],
    );
    assert_eq!(never.code, Some(2), "a usage error: {}", never.stderr);
    assert!(never.stderr.contains("unrecognized subcommand 'bogus'"));
    assert!(!coloured(&never.stderr), "{:?}", never.stderr);

    let always = hekma(&["--color", "always", "bogus"], &state, &[]);
    assert_eq!(always.code, Some(2));
    assert!(
        always.stderr.contains("\u{1b}[1m\u{1b}[31merror:"),
        "clap's error label is red and bold: {:?}",
        always.stderr
    );

    // An invalid --color value is clap's own usage error, uncoloured in a pipe.
    let invalid = hekma(&["--color", "sometimes", "ps"], &state, &[]);
    assert_eq!(invalid.code, Some(2));
    assert!(invalid
        .stderr
        .contains("[possible values: auto, always, never]"));
    assert!(!coloured(&invalid.stderr));

    let help = hekma(
        &["agent", "list", "--help"],
        &state,
        &[("CLICOLOR_FORCE", "1")],
    );
    assert_eq!(help.code, Some(0));
    assert!(
        help.stdout.contains("\u{1b}[36m--json\u{1b}[0m"),
        "a flag you can type is cyan: {:?}",
        help.stdout
    );
    let plain_help = hekma(
        &["agent", "list", "--help", "--color", "never"],
        &state,
        &[("CLICOLOR_FORCE", "1")],
    );
    assert!(!coloured(&plain_help.stdout));
    assert_eq!(strip_ansi(&help.stdout), plain_help.stdout);

    // A bare `hekma` prints the help through the same styles.
    let bare = hekma(&["--color", "always"], &state, &[]);
    assert_eq!(bare.code, Some(0));
    assert!(coloured(&bare.stdout));
}

/// Drop every `ESC [ ... m` sequence.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == ESC {
            for next in chars.by_ref() {
                if next == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
