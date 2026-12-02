+++
id = "int-50xdts"
kind = "intent"
title = "Memory attach/detach × start atomicity: durable-store transactions closing the cross-process windows"
created = "2026-12-02"
supersedes = ["int-nmbtgv"]
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-15-6-memory-atomicity.md#02c9461f"
+++

Problem: The memory-backing attach/detach mutations and the supervisor's start-path backing snapshot are not mutually atomic ACROSS PROCESSES — the real CLI shape is one Engine per command sharing a state dir, so hekma agent start in one terminal races hekma agent memory attach in another: (a) attach landing after start's backing read but before spawn (row says attached, agent launched without the dir), (b) detach clearing the row after the read but before launch (agent launched with a stale dir), (c) attach/detach's terminal-state guard check landing in the gap before the row write (a ba...

Acceptance checks:
ac1: Given two Engines on one root with attach interleaved anywhere in start's read→transition window, then EITHER start launches with the attached dir (attach committed before the snapshot) OR start rejects typed+retryable — never a launched agent contradicting the row; and an attach committing after the transition refuses side-effect-free.
ac2: Given detach interleaved symmetrically, then the same dichotomy holds.
ac3: Given a lifecycle transition landing inside attach's guard→write gap, then the attach refuses with the row unchanged (the pinned no-side-effect trio stays green).
ac4: Given two concurrent store writers, then the loser waits the bounded busy_timeout and surfaces the typed busy error (never raw SQLITE_BUSY).
ac5: Given the single-Engine battery, then every pinned memory/registry/supervisor/CLI test above stays green unmodified (except deliberate re-derivation pins named in the PR).
ac6: Gates: fmt/clippy/workspace tests/check_docs green.

Status: implemented
Full text: _bmad-output/implementation-artifacts/spec-15-6-memory-atomicity.md
