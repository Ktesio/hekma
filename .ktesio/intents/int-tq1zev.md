+++
id = "int-tq1zev"
kind = "intent"
title = "18: Service-Grade Lifecycle"
created = "2026-11-29"
links = ["depends_on:int-y23t8j", "depends_on:int-da4cy1", "depends_on:int-n529bv", "depends_on:int-f7k161", "depends_on:int-42fb3h"]
supersedes = ["int-y900x2"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-09-30 — opened via correct-course: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md`.)** A service agent is ready later than its process exists, can hang while alive, asks its supervisor to restart it with an exit code, and must drain before a stop. None of that is expressible today. Realizes FR-42 as an additive Adapter Contract minor (v1.1.0). Per the contract's own rule, an older engine still rejects a newer same-major manifest that uses a new section — this is stated on the release surface (AI-55).

Its stories are child intents this one depends on, with their acceptance checks held verbatim (15 checks across 5 stories).

Stories:
- int-y23t8j: Story 18.1: Readiness probes
- int-da4cy1: Story 18.2: Liveness and the unresponsive failure
- int-n529bv: Story 18.3: Exit-code classes and the stable-window reset
- int-f7k161: Story 18.4: Cooperative pause commands and the drain verb
- int-42fb3h: Story 18.5: A service-mode gateway as a manifest adapter

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1227)
