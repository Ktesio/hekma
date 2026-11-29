+++
id = "int-9c2ge6"
kind = "intent"
title = "Embed clean — no TTY, no prompts, blocking facade"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md#85838d75"
+++

Problem: FR-34/AD-13 claim the engine embeds cleanly — headless, prompt-free, no global process state, full API behind the blocking facade — but nothing verifies it. A host whose process already runs its own runtime/state cannot afford an engine that collides.

Acceptance checks:
ac1: Given two engines in one process, when both drive the full UJ-3 flow concurrently, then both complete correctly with isolated state, ledgers, and event buses.
ac2: Given the audit tests, when the engine sources gain a stdin read, an interactive prompt, a global handler, or an uncovered async API, then CI fails.
ac3: Given the workspace battery, then everything passes (fmt, clippy, tests, tarpaulin ≥95%, check_docs, test_automation, boundary gate).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md
