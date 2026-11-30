+++
id = "int-6p5gkr"
kind = "intent"
title = "Deferred: No Selector or subtree filter over calls: run= lists one Run's own calls, never its children's"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-4-per-call-recor...~2#01cc19e0"
+++

source_spec: spec-19-4-per-call-records-for-hosts.md (Design Notes: Deferred-work decisions) summary: No Selector or subtree filter over calls: run= lists one Run's own calls, never its children's. evidence: the records carry a run id but no Run chain or labels. Trigger: a Host asking for fleet-wide or parent-rollup call views (needs a label or chain join, a calls-store step).

Deferred from: From spec-19-4 (per-call records for Hosts) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
