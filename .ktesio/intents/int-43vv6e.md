+++
id = "int-43vv6e"
kind = "intent"
title = "Deferred: Instance-less Runs (wire Runs) read zero usage on the listing until 23.1 re-keys the rollups"
created = "2026-12-03"
supersedes = ["int-6813gk"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Instance-less Runs (wire Runs) read zero ... 5906f302#262352b4"
+++

source_spec: spec-21-5-hekma-ps.md (Design Notes: per-row detail) summary: Instance-less Runs (wire Runs) read zero usage on the listing until 23.1 re-keys the rollups — the row's usage block shows an honest zero, never a fabricated figure. Cumulative usage and cumulative headroom appear only on process-owning rows by design. evidence: domain/runs/listing.rs (assemble's instance arm). Trigger: story 23.1 (the shared proxy attributes usage to wire Runs). resolved: story 23-1 (the shared proxy re-keyed the rollups by run id; domain/runs/listing.rs::assemble reads run_rollup_by_id for an instance-less Run, so a wire Run's usage is real; the doc comment above assemble still says zero and is stale) 2026-12-01

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
