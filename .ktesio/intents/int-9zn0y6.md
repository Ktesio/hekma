+++
id = "int-9zn0y6"
kind = "intent"
title = "Deferred: No user-facing doc that model is a silent no-op for the hermes kind (Decision 6)"
created = "2026-12-03"
links = ["touches:int-gdsy83"]
supersedes = ["int-vscfra"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~5#949863d2"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-2-round1-triage-fixes.md summary: No user-facing doc that model is a silent no-op for the hermes kind (Decision 6) — discoverable only in code comments/tests. evidence: docs/commands.md hermes paragraph documents HERMES_HOME mapping but not the deliberately unmapped model key; pre-existing gap unrelated to the 13 triaged findings. resolved: PR #152 (docs/editorial) 2026-09-04 — the hermes paragraph now names model as a deliberately unmapped key.

Deferred from: Deferred from: one-shot blind-hunter pass on the round-1 triage fixes (2026-08-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
