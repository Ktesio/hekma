+++
id = "int-vc561m"
kind = "intent"
title = "3.5: Read usage and cost honestly, per instance and Fleet-wide"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/implementation-artifacts/3-5-read-usage-and-cost-honestly-per-instance-and-fleet-wide.md#9ffac622"
+++

As an Operator, I want token/dollar visibility with headroom, where every dollar is labeled, so that I can trust what I read. (FR-22, FR-23; SM-C3)

Acceptance checks:
ac1: AC-A (verbatim — tokens by scope, dollars, budgets/caps, headroom render human + --json, per instance AND Fleet-wide; totals equal the ledger exactly). Given instances with budgets, Rates, and accrued usage when I read usage per instan... (line 24)
ac2: AC-B (verbatim — every dollar carries its estimated|reconciled label, type-enforced by the single currency module (AD-8), CI grep-lint proves no other module formats currency). And every dollar figure carries its estimated|reconciled l... (line 26)
ac3: The Fleet-WIDE aggregate is a FleetTotals — total tokens (input/output) + total derived dollars across ALL instances (AC-A — FR-22 "Fleet-wide"; the greenfield). A FleetTotals struct (record the module — RECOMMENDED domain::fleet, ... (line 30)
ac4: Zero-not-absent: an unmetered / no-Rate instance contributes an honest 0, never a fabrication or an omission (AC-A, AC-B — the honesty crux; AD-8, FR-23, SM-C3). THE load-bearing honesty rule of the aggregate. When summing the Fleet: (... (line 32)
ac5: The mixed / estimated / partial Fleet dollar total is LABELED honestly — never presented as exact (AC-B — AD-8, FR-23, SM-C3; the crux). The Fleet-wide total_dollars must be honest about three kinds of imprecision, and the rule is: i... (line 34)
ac6: No unlabeled dollar; the currency-gate discipline extends to the aggregate (AC-B — AD-8, FR-23). The Fleet-wide dollar figure — like every dollar in the system — becomes a $X.XX human string ONLY through domain::cost::render_dollar... (line 36)
ac7: Provenance is visible; the aggregate does not imply false precision (AC-A, AC-B — FR-19 "Metering Source visible", FR-22, SM-C3). A reader of the Fleet-wide total can see WHAT was aggregated: the per-instance metering_source (self-repo... (line 38)
ac8: The per-instance read is FORMALIZED + regression-locked, not rebuilt (AC-A — FR-22; the "largely built" surface). The per-instance usage+cost view is already composed by fleet_entry_for (engine.rs:430) and rendered by kt agent list/sho... (line 40)
ac9: The FleetListing document carries the aggregate; --json shape stays stable + versioned (AC-A — AD-14). The kt agent list --json document is a versioned FleetListing { schema_version, instances: Vec<FleetEntry> } (domain/fleet.rs:336, F... (line 42)
ac10: Output discipline + honest scoping notes (AD-12, NFR-5, NFR-7 — the LAST-story forward-reference cleanup). The usage/cost figures + the Fleet-wide total ride STDOUT (the kt agent list/show table + the --json document); any diagnostic (... (line 44)

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/3-5-read-usage-and-cost-honestly-per-instance-and-fleet-wide.md
