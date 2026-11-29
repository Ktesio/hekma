+++
id = "int-b4ctxb"
kind = "intent"
title = "20: Adoptability"
created = "2026-11-29"
links = ["depends_on:int-2rjhc2", "depends_on:int-s5tq34", "depends_on:int-sbpkrg"]
supersedes = ["int-6whmqz"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-10-23 — opened via correct-course: `sprint-change-proposal-2026-10-23-adoptability.md`.)** The brainstorm trigger: Hekma runs agents well, but a newcomer's first hour lacks the artifacts adoption runs on — governance metrics do not feed an existing Grafana/Datadog stack, there is no recipe for running a governed bot in CI, and no validated index of which agents run under Hekma today. Islam approved the epic 2026-10-23 (standard OTLP; gallery in docs; the ten-agent seed list; D1 = the hand-rolled OTLP/HTTP+JSON exporter per AD-21; D2 = the PRD §6 amendment; D3 = in-repo CI recipe). Realizes FR-46, FR-47 and FR-48. Purely additive: this epic does not disturb Epics 18 or 19 — no story touches the lifecycle declarations, the fence, Task scope, the vectors, or reconciliation beyond reading their outputs. Batch-epic shape (the 10–14 precedent): full ACs are derived at the spec stage. 20.1 is a public-exposition + privacy-surface story: AI-55 two-pass review applies.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (19 checks across 3 stories).

Stories:
- int-2rjhc2: Story 20.1: OTLP telemetry export (FR-46, AD-21)
- int-s5tq34: Story 20.2: Agents in CI — the GitHub Actions recipe (FR-47)
- int-sbpkrg: Story 20.3: The adapter gallery (FR-48)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1326)
