+++
id = "int-hbpgd1"
kind = "intent"
title = "Story 3.5: Read usage and cost honestly, per instance and Fleet-wide"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want token/dollar visibility with headroom, where every dollar is labeled, So that I can trust what I read. (FR-22, FR-23; SM-C3)

Part of Epic 3: Bound Tokens and Dollars (Cost Governance).

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** instances with budgets, Rates, and accrued usage **When** I read usage per instance or Fleet-wide **Then** tokens by scope, derived dollars, active budgets/caps, and headroom render human-readable and `--json`, and output totals equal the Usage Ledger exactly **And** every dollar figure carries its `estimated`|`reconciled` label, enforced at the type level by the single currency-rendering module (AD-8) with a CI grep-lint proving no other module formats currency (line 543)

Status: done
Story file: _bmad-output/implementation-artifacts/3-5-read-usage-and-cost-honestly-per-instance-and-fleet-wide.md
Full text: _bmad-output/planning-artifacts/epics.md (line 535)
