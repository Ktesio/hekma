//! The look never reaches a machine reader (plan PRs 2.2–2.6): every
//! `--json` document is byte-identical, and every exit code the same, across
//! `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `TERM=dumb`, a
//! non-UTF-8 locale, `HEKMA_THEME` and `COLUMNS`. Each run strips the
//! variables that rule on the look and sets back only the ones a case names,
//! so the runner's own terminal settings never decide a result.

mod helpers;

use std::path::Path;
use std::process::Command;

use helpers::{KtRun, TestContext};

/// The variables that rule on colour, marks and width; each run starts
/// with none of them.
const LOOK_VARS: [&str; 11] = [
    "NO_COLOR",
    "CLICOLOR_FORCE",
    "CLICOLOR",
    "TERM",
    "HEKMA_THEME",
    "COLORTERM",
    "HEKMA_ASCII",
    "LC_ALL",
    "LC_CTYPE",
    "LANG",
    "COLUMNS",
];

fn hekma(args: &[&str], state_dir: &Path, env: &[(&str, &str)]) -> KtRun {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hekma"));
    command
        .args(args)
        .env("KTESIO_NO_UPDATE_CHECK", "1")
        .env("KTESIO_STATE_DIR", state_dir);
    for name in LOOK_VARS {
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

/// One look: global flags (placed before the command) and the environment
/// it runs in.
type Look = (Vec<&'static str>, Vec<(&'static str, &'static str)>);

/// Every look a person can ask for.
fn looks() -> Vec<Look> {
    vec![
        (vec!["--color", "always"], vec![]),
        (vec!["--color", "never"], vec![]),
        (vec![], vec![("NO_COLOR", "1")]),
        (vec![], vec![("CLICOLOR_FORCE", "1")]),
        (vec![], vec![("HEKMA_ASCII", "1")]),
        (vec![], vec![("HEKMA_ASCII", "0")]),
        (vec![], vec![("TERM", "dumb")]),
        (vec![], vec![("LANG", "C")]),
        (vec![], vec![("LC_ALL", "ja_JP.UTF-8")]),
        (vec![], vec![("HEKMA_THEME", "brand")]),
        (
            vec!["--color", "always"],
            vec![("HEKMA_THEME", "brand"), ("COLORTERM", "truecolor")],
        ),
        (vec![], vec![("COLUMNS", "40")]),
        (vec![], vec![("COLUMNS", "80")]),
        (vec![], vec![("COLUMNS", "200")]),
    ]
}

#[test]
fn every_json_document_and_exit_code_is_the_same_in_every_look() {
    let ctx = TestContext::new();
    let state = ctx.project_dir.join("state");
    let register = hekma(
        &["agent", "register", "demo", "--kind", "mock"],
        &state,
        &[],
    );
    assert_eq!(register.code, Some(0), "register: {}", register.stderr);

    let commands: [&[&str]; 10] = [
        &["agent", "list", "--json"],
        &["agent", "show", "demo", "--json"],
        &["agent", "show", "nobody", "--json"],
        &["agent", "usage", "demo", "--json"],
        &["ps", "--all", "--json"],
        &["policy", "list", "--json"],
        &["policy", "show", "default", "--json"],
        &["run", "sweep", "--json"],
        &["run", "retention", "--json"],
        &["run", "show", "run_ghost", "--json"],
    ];
    for command in commands {
        let plain = hekma(command, &state, &[]);
        // The document stands alone: no usage note follows it (plan PR 2.6).
        assert!(
            !plain.stderr.contains("Usage Ledger") && !plain.stderr.contains("no Rate"),
            "{command:?}: {}",
            plain.stderr
        );
        for (flags, env) in looks() {
            let args: Vec<&str> = flags.iter().chain(command.iter()).copied().collect();
            let looked = hekma(&args, &state, &env);
            assert_eq!(
                looked.code, plain.code,
                "{args:?} {env:?}: the exit code moved: {}",
                looked.stderr
            );
            assert_eq!(
                looked.stdout, plain.stdout,
                "{args:?} {env:?}: the --json document moved"
            );
        }
    }
}

#[test]
fn the_ascii_twins_replace_every_mark_and_the_table_keeps_its_shape() {
    let ctx = TestContext::new();
    let state = ctx.project_dir.join("state");
    let register = hekma(
        &["agent", "register", "demo", "--kind", "mock"],
        &state,
        &[],
    );
    assert_eq!(register.code, Some(0), "register: {}", register.stderr);
    let list = ["agent", "list"];
    let unicode = hekma(&list, &state, &[("HEKMA_ASCII", "0")]);
    assert!(unicode.stdout.starts_with("▸ Fleet"), "{}", unicode.stdout);
    assert!(
        unicode.stdout.contains("○ registered"),
        "{}",
        unicode.stdout
    );
    for env in [
        [("HEKMA_ASCII", "1")],
        [("TERM", "dumb")],
        [("LANG", "en_US.ISO-8859-1")],
    ] {
        let ascii = hekma(&list, &state, &env);
        assert_eq!(ascii.code, Some(0), "{env:?}: {}", ascii.stderr);
        assert!(
            ascii.stdout.starts_with("> Fleet"),
            "{env:?}: {}",
            ascii.stdout
        );
        assert!(
            ascii.stdout.contains("o registered"),
            "{env:?}: {}",
            ascii.stdout
        );
        assert!(ascii.stdout.is_ascii(), "{env:?}: {}", ascii.stdout);
        // One mark swapped for one character: the columns line up the same.
        assert_eq!(
            ascii.stdout.lines().count(),
            unicode.stdout.lines().count(),
            "{env:?}"
        );
    }
}
