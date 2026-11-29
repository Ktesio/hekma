+++
id = "int-h9k7n9"
kind = "intent"
title = "11-6 Supervision & operations decisions — the non-decision items, decisions surfaced"
created = "2026-11-29"
tags = ["bmad", "type-chore", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-11-6-supervision-and-ops-decisions.md#a802419e"
+++

Problem: Story 11-6 was ratified as the owner of five supervision/operations items, three of which (AI-20 daemon/detach, AI-47 HTTPS upstream, AI-36 Dependabot triage) the change proposal §6 explicitly gates on Islam's product decisions. The remaining two (AI-46 adoption stranding — overlapping 11-3 — and AI-48 tracing exposure) are implementable without a call.

Acceptance checks:
ac1: Given the tracker, when read, then AI-46 is done with landing evidence, AI-48's checkpoint exists in docs, and AI-20/AI-47 remain open with dated decision notes
ac2: Given check_docs, when run, then green

Status: done
Full text: _bmad-output/implementation-artifacts/spec-11-6-supervision-and-ops-decisions.md
