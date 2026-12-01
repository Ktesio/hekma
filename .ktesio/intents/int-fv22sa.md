+++
id = "int-fv22sa"
kind = "intent"
title = "3.5: Read usage and cost honestly, per instance and Fleet-wide"
created = "2026-12-01"
supersedes = ["int-vc561m"]
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-5-read-usage-and-cost-honestly-per-instance-and-fleet-wide.md#150a6f70"
+++

As an Operator, I want token/dollar visibility with headroom, where every dollar is labeled, so that I can trust what I read. (FR-22, FR-23; SM-C3)

Acceptance checks:
ac1: AC-A (verbatim — tokens by scope, dollars, budgets/caps, headroom render human + --json, per instance AND Fleet-wide; totals equal the ledger exactly). Given instances with budgets, Rates, and accrued usage when I read usage per instan... (line 24)
ac2: AC-B (verbatim — every dollar carries its estimated|reconciled label, type-enforced by the single currency module (AD-8), CI grep-lint proves no other module formats currency). And every dollar figure carries its estimated|reconciled l... (line 26)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-5-read-usage-and-cost-honestly-per-instance-and-fleet-wide.md
