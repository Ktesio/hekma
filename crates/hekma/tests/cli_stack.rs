//! The CLI must run on a Windows-sized (1 MiB) main-thread stack budget.
//!
//! Regression for the 24-1 x 19-5 merge: clap's derive expands the whole
//! subcommand tree into builder functions whose dev-profile frames add up to
//! ~1 MiB, so on Windows (1 MiB main thread) `hekma` overflowed its stack
//! inside `Cli::parse()` on EVERY command — while the Unix legs (8 MiB) stayed
//! green. `hekma::main_entry` therefore runs the CLI on its own big-stack
//! thread. This test pins that on the Unix legs too, by running the real
//! dev-profile binary under a 1 MiB `ulimit -s` — the Windows main-thread
//! size — so the next subcommand that tips the sum fails here, not only on
//! `windows-latest`. On Windows there is no `ulimit`, and none is needed: the
//! PE header's 1 MiB main-thread stack IS the budget, so the binary runs
//! directly. The split is data-driven (`current_os_key`), never `cfg`, so the
//! test runs on all three legs.

use std::process::Command;

#[test]
fn the_cli_runs_with_a_one_mebibyte_main_thread_stack() {
    let exe = env!("CARGO_BIN_EXE_hekma");
    for args in [
        "--version",
        "--help",
        "agent list --help",
        "agent register demo --help",
    ] {
        let mut command = if hekma_conformance::test_support::current_os_key() == "windows" {
            let mut direct = Command::new(exe);
            direct.args(args.split(' '));
            direct
        } else {
            let mut shell = Command::new("sh");
            shell
                .arg("-c")
                .arg(format!("ulimit -s 1024 && exec \"$0\" {args}"))
                .arg(exe);
            shell
        };
        let output = command
            .env("KTESIO_NO_UPDATE_CHECK", "1")
            .output()
            .expect("run hekma");
        assert!(
            output.status.success(),
            "`hekma {args}` under a 1 MiB main-thread stack must succeed \
             (the CLI runs on its own big-stack thread); status={:?} stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
