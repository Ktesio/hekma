+++
id = "les-mee3y8"
kind = "lesson"
title = "Re-anchor a perf baseline only from main's CI leg, and name the stories behind every metric that moved more than 10%"
created = "2026-12-01"
paths = ["docs/testing.md", "crates/hekma-engine/examples/perf-budgets.rs"]
tags = ["perf", "ratchet", "baseline"]
source = "_bmad-output/implementation-artifacts/epic-24-retro-2026-12-01.md"
+++

What went wrong: the RSS ratchet (limit 1.407 MiB on a 1.157 MiB baseline) tripped on honest growth; the old baseline came from a local run and had drifted. #485 re-anchored it from main's green CI leg at 5495837 (1.329 MiB), the third re-anchor in 20 days (1.05, 1.16, 1.33 MiB), with no story named for the growth.
Do instead: re-anchor from a main CI run on the gate's runner class, never a laptop. In the PR, attribute each metric that moved more than 10% to the stories that moved it, and treat growth past a threshold as a decision, not a chore.
Example: benches/baselines/perf-ubuntu-x86_64.json in #485; ledger AI-90.
