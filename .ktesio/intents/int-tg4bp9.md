+++
id = "int-tg4bp9"
kind = "intent"
title = "Deferred: Cumulative ceilings bind an Agent Instance, which a wire Run lacks, so a Policy cumulative ceilin..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...~4#e5a43330"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Design Notes: Pricing wire Runs) summary: Cumulative ceilings bind an Agent Instance, which a wire Run lacks, so a Policy cumulative ceiling matching a binding's Runs is "not applicable" and never fires; only per-run ceilings and those of the Runs above apply. evidence: domain/runs/policy.rs (cumulative scope keyed by instance). Trigger: a Host asking for a binding-level all-time ceiling.

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
