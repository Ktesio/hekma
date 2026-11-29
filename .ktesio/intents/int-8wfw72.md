+++
id = "int-8wfw72"
kind = "intent"
title = "11-4 Docs & process batch — engineering patterns, contributor notes, CLI diagnostic/list polish"
created = "2026-11-29"
tags = ["bmad", "type-chore", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-11-4-docs-and-process-batch.md#1013423a"
+++

Problem: Nine retro items (AI-18/19/21/22/25/30/34/43/45) record documentation and small-surface debts: the engine's signature honest-state pattern and the deferred-as-unreachable review rule live only in retro prose, the away-mode recovery drill is tribal knowledge, contributor docs don't explain the MSRV/stable toolchain split, config get rejects table prefixes without naming the children, the config_json docstring names accessors that don't exist, cargo doc --document-private-items fails on kt, the human list's Metering-Source split is documented ambiguously, and the Usage column's dolla...

Acceptance checks:
ac1: Given AGENTS.md, when a new session loads it, then the surfaced-not-silent pattern, the AI-19 review rule, and the away-mode drill are present as tracked instructions with working code references
ac2: Given kt agent config get <name> budget where budget.* leaves exist, when it runs, then stderr names the leaves and the exit is non-zero
ac3: Given the rustdoc command with -D warnings, when it runs, then it exits 0
ac4: Given kt agent list with dollar usage, when rendered, then the Usage header carries the estimate qualifier and the cell shows the bare dollar; show is unchanged
ac5: Given the full battery, when run at story end, then all green

Status: done
Full text: _bmad-output/implementation-artifacts/spec-11-4-docs-and-process-batch.md
