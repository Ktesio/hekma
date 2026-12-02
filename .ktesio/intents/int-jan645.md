+++
id = "int-jan645"
kind = "intent"
title = "Deferred: Fleet surfaces (list/show/--json) carry no detached/supervision-mode indicator, so an operator ca..."
created = "2026-12-02"
supersedes = ["int-fky77h"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Fleet surfaces (list/show/--json) carry n... ee8779dc#530ae0dc"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: Fleet surfaces (list/show/--json) carry no detached/supervision-mode indicator, so an operator cannot see which running instances survive command exit or sit in the enforcement window. evidence: epic-12 step-04 blind-hunter (round 2, 2026-09-15) — the honesty lives only in the one-time start stderr note; a visible cell/field (the honest — cell pattern) is a product-surface decision. resolved: story 15-2 (PR #281 / 9a2ceaa, 2026-10-17) — the fleet surfaces carry the supervision indicator: list/show render the detached cell and --json the matching field, so instances surviving command exit (or sitting in the enforcement window) are visible in the fleet view (cli/agent.rs, "Story 15-2 (Fibery 176): the supervision indicator").

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
