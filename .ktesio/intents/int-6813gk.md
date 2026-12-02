+++
id = "int-6813gk"
kind = "intent"
title = "Deferred: Instance-less Runs (wire Runs) read zero usage on the listing until 23.1 re-keys the rollups"
created = "2026-12-01"
supersedes = ["int-d2ffh6"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-5-hekma-ps.md (D...~3#db7ba4f0"
+++

source_spec: spec-21-5-hekma-ps.md (Design Notes: per-row detail) summary: Instance-less Runs (wire Runs) read zero usage on the listing until 23.1 re-keys the rollups — the row's usage block shows an honest zero, never a fabricated figure. Cumulative usage and cumulative headroom appear only on process-owning rows by design. evidence: domain/runs/listing.rs (assemble's instance arm). Trigger: story 23.1 (the shared proxy attributes usage to wire Runs). resolved: story 23-1 (the shared proxy re-keyed the rollups by run id; domain/runs/listing.rs::assemble reads run_rollup_by_id for an ins...

Deferred from: Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
