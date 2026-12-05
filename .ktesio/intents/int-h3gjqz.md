+++
id = "int-h3gjqz"
kind = "intent"
title = "Raising or clearing a ceiling lifts the breach latch on a Run with no agent"
created = "2026-12-05"
paths = ["crates/hekma-engine/src/domain/runs/limits.rs", "crates/hekma-engine/src/domain/registry_policy.rs"]
tags = ["docs-port", "metering", "bug"]
+++

Docs-port finding item 27 (Websites & Content, ktesio.dev#110, checked at main 6b29bddd): a breach latched under `pause` or `block` on a Run with no agent of its own (a binding's Run, an announced or wire Run) was never lifted. `hekma budget set` raising the ceiling, `--clear` of the ceiling and the Breach Action, and a Policy change all left the `run_latches` row, so new calls stayed parked under pause (timing out) or refused 402 under block. Cause: the re-arm pass ran only `if let Some(instance)` (domain/runs/limits.rs apply_limits, domain/registry_policy.rs the Policy job). The docs already say a raised or reset ceiling clears its breach (`hekma release` clears only the hold). Since the sweep stopped ending paused Runs, such a Run stayed stuck until it ended.

Acceptance:
- ac1: raising a Run-with-no-agent's ceiling above its usage, or clearing the ceiling, lifts its `pause` or `block` latch (the Run limits path).
- ac2: a Policy change that raises the ceiling lifts the `block` latch on a binding's Run, and its next call through the metering proxy is served.
- ac3: raising a binding Run's own ceiling lifts its `pause` latch, and its next call is served at once, not parked.
- ac4: CHANGELOG and RELEASE_NOTES say so.
