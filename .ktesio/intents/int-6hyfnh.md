+++
id = "int-6hyfnh"
kind = "intent"
title = "Handoff Mode and in-place upgrades: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-24-2-handoff-mode-and-in-place-upgrades.md@Tasks & Acceptance (2)/#355c0e15"
+++

Part of: Handoff Mode and in-place upgrades

Acceptance checks:
ac14: Given any handoff or upgrade path, then every event, notice, --json line and log the sequence produces carries no secret, token, bearer or Run Key (token ids only), user-facing text carries no planning ids, and check_docs.py's vocabulary holds.
ac15: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass on all three OS legs; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed on the security review's §7 and this spec's threat list, plus the AI-55 release-surface pass over the default flip and the new flags/routes) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-24-2-handoff-mode-and-in-place-upgrades.md (line 64)
