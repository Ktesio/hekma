+++
id = "int-9ntm6e"
kind = "intent"
title = "Story 7.5: Benchmark the performance budgets"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want the NFR-4 numbers measured, not asserted, So that the budgets in the PRD are real. (NFR-4)

Part of Epic 7: Embed the Engine (Hosts).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a 25-instance Fleet fixture **When** the benchmark suite runs in CI (or a designated perf job) **Then** read commands complete <1s, supervision overhead per running instance measures ≤2% CPU and ≤50MB RSS steady-state — or the measured values replace the budgets in PRD/spine via a documented update **And** regressions against the ratified budgets fail the perf job (line 792)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 784)
