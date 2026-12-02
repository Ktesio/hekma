+++
id = "int-kebzr7"
kind = "intent"
title = "Deferred: A fake_agent fixture flag for a TRUE 7→75→7 interleave"
created = "2026-12-02"
supersedes = ["int-83vq70"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A fake_agent fixture flag for a TRUE 7→... cea0a3bd#ba2dd1cd"
+++

source_spec: spec-18-3-exit-code-classes.md (review round 1, 2026-10-24 — patch-round finding) summary: A fake_agent fixture flag for a TRUE 7→75→7 interleave — per-launch exit selection. Today launch args are snapshotted at registration (a manifest rewrite cannot change a chain's relaunch args) and --crash-times bounds crashes to the FIRST N launches, so an armed self-crash always lands BEFORE any declared --exit-with on the same launch and the declared exit fires on EVERY launch. The result: charged crashes can only precede requested recycles in a chain, and the review's ideal drill — build a requested-recycle streak, then charge a STABLE crash, then prove the streak was forgiven (depth restarts at 1) — is unbuildable. The review round pinned the mechanics instead: the B3 rework (7,7,75,75) kills the charging/zeroing mutants and pins the surfaced depth, and the streak-drop is unconditional in plan_restart (A2/A6). A flag like --exit-with-launches "4:=75" (exit-with only on launch N+) — or an exit bound tied to the crash-state counter — would unlock the true interleave drill. evidence: crates/hekma-conformance/src/bin/fake_agent.rs — --exit-with fires unconditionally in the linger loop for every launch; effective_crash_after bounds only the crash; the C5 cross-check deliberately keeps bounded --crash-times configs legal at any deadline (the B3 shape depends on it); crates/hekma-engine/tests/exit_codes.rs restart_requested_exit_relaunches_without_charging_the_counter documents the shape deviation. Trigger: a story needs to prove stable-crash streak forgiveness end-to-end, or the review of a future restart-policy story asks for a charged-crash-after-recycles drill.

Deferred from: review round 1 of spec-18-3 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
