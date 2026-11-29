+++
id = "int-brmbbg"
kind = "intent"
title = "19: Wire Governance for Hosts"
created = "2026-11-29"
links = ["depends_on:int-kn4whm", "depends_on:int-7tnecp", "depends_on:int-4cxqhy", "depends_on:int-8xpmkf"]
supersedes = ["int-9gc4hm"]
tags = ["bmad", "epic", "status-in-progress"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-09-30 — opened via correct-course: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md`.)** The Host enforces money at its own external choke point and wants Hekma's rules there, provably. It also wants Hekma's cooperative meter to fence, to attribute usage to its own units of work, and to reconcile against the Host's figures. Realizes FR-43, FR-44 and FR-45. This is money code: every story gets the AI-55 two-pass review.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (18 checks across 4 stories).

Stories:
- int-kn4whm: Story 19.1: Governance conformance vectors — FOUNDATION, runs first (D5, FR-44)
- int-7tnecp: Story 19.2: The wire fence — a `block` Breach Action (D4, AD-7 amendment)
- int-4cxqhy: Story 19.4: Per-call records for Hosts
- int-8xpmkf: Story 19.5: Reconciliation ingestion — the `reconciled` label's first producer (FR-45, AD-8)

Status: in-progress
Full text: _bmad-output/planning-artifacts/epics.md (line 1268)
