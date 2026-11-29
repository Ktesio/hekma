+++
id = "int-k3psph"
kind = "intent"
title = "Deferred: The depth-fallback Anomaly is raised only when a Run's depth changes"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-2-runs-as-first-...~4#bd6ba439"
+++

source_spec: spec-21-2-runs-as-first-class-entities.md (Design Notes: depth changes) summary: The depth-fallback Anomaly is raised only when a Run's depth changes; nothing raises it yet in production, since children are refused unexecutable actions at open and supervised Runs carry their actions in instance configuration. evidence: domain/runs/ops.rs (sync_depth). Trigger: story 21.3 (Policy-inherited Breach Actions fall back to warn with an Anomaly) — raise the same Anomaly from Policy resolution.

Deferred from: Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
