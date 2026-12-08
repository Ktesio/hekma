+++
id = "int-gn4dem"
kind = "intent"
title = "A raise or clear lifts, and a lowering fires at once, the breach on a Run with no agent"
created = "2026-12-08"
links = ["implements:dec-927tk3"]
supersedes = ["int-w0h567"]
paths = ["crates/hekma-engine/src/domain/runs/limits.rs", "crates/hekma-engine/src/domain/registry_policy.rs"]
tags = ["docs-port", "metering", "bug", "status-done"]
+++

Docs-port finding item 27 (Websites & Content, ktesio.dev#110, checked at main 6b29bddd): a breach latched under `pause` or `block` on a Run with no agent of its own (a binding's Run, an announced or wire Run) was never lifted. `hekma budget set` raising the ceiling, `--clear` of the ceiling, and a Policy change all left the `run_latches` row, so new calls stayed parked under pause (timing out) or refused 402 under block. Cause: the re-arm pass ran only `if let Some(instance)` (domain/runs/limits.rs apply_limits, domain/registry_policy.rs the Policy job). From the review, ruled by Islam (dec-927tk3): a ceiling lowered to or below such a Run's usage fired only when its next proxied call committed (one more billed call), against the docs' "breaches at once"; now it breaches at once, as for a Run with an agent.

Acceptance:
- ac1: raising a Run-with-no-agent's ceiling above its usage, or clearing the ceiling, lifts its `pause` or `block` latch (the Run limits path), and the dry run reports the re-arm.
- ac2: a Policy change that raises the ceiling lifts the `block` latch on a binding's Run, and its next call through the metering proxy is served.
- ac3: raising a binding Run's own ceiling lifts its `pause` latch, and its next call is served at once, not parked.
- ac4: CHANGELOG and RELEASE_NOTES say so.
- ac5: lowering a Run-with-no-agent's ceiling to or below its usage breaches at once (its dry run reports it), and under `block` its very next call is refused.
