+++
id = "int-qdnwzr"
kind = "intent"
title = "Deferred: A breach latched under pause holds a wire Run's calls but does not flip its status to held (a ver..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-4-wire-hold-rele...~6#5c764a2a"
+++

source_spec: spec-23-4-wire-hold-release-reroute-reject.md (Design Notes: a breach pause) summary: A breach latched under pause holds a wire Run's calls but does not flip its status to held (a verb hold does); 23-2's sweeper may mark such a Run silent while its calls are parked. evidence: domain/runs/snapshot.rs (Disposition::of_latches), domain/runs/lease.rs. Trigger: an Operator report of a breach-held Run shown silent.

Deferred from: From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
