+++
id = "les-7gfg2j"
kind = "lesson"
title = "Test a per-OS limit on every CI leg by lowering the limit, not by waiting for that OS's runner"
created = "2026-12-01"
paths = ["crates/hekma/**"]
tags = ["windows", "cross-os", "test"]
source = "_bmad-output/implementation-artifacts/epic-24-retro-2026-12-01.md"
+++

What went wrong: Windows gives the main thread 1 MiB of stack against 8 MiB on Unix. clap frames from 24-1 and 19-5, each fine alone, added up past 1 MiB in Cli::parse() and only windows-latest overflowed.
Do instead: run the real binary under the smaller limit on every leg (ulimit -s 1024), choosing the path at run time, not by cfg, and print the headroom so growth shows before the limit. Do the same for other per-OS budgets (path length, socket path length).
Example: 023f3ca0 runs the CLI on a 16 MiB thread; cli_stack.rs runs under ulimit -s 1024; ledger AI-93.
