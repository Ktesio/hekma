+++
id = "int-y9cenj"
kind = "intent"
title = "Deferred: A lost Shim's child is not probed and supervised directly (supervised-degraded), and no new Shim ..."
created = "2026-12-03"
supersedes = ["int-pn8e4k"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A lost Shim's child is not probed and sup... f32995ae#190e2a69"
+++

source_spec: spec-24-3-crash-recovery-and-registry-completeness.md (T4: Shim death) summary: A lost Shim's child is not probed and supervised directly (supervised-degraded), and no new Shim is started for its relaunch. Partly resolved 2026-11-14 (phase 2): the child is probed and re-held directly, never relaunched beside itself, and the degradation is noted. Still open: the supervised-degraded Anomaly and a shim lost event, and updating the spawn record. evidence: crates/hekma-engine/src/domain/supervisor/proc.rs. Trigger: 24-3 phase 2. resolved-in-part by story 24-3 (2026-12-01): a lost Shim's child is probed and re-held directly, never relaunched beside itself (domain/supervisor/proc.rs); the supervised-degraded Anomaly, a shim lost event and the spawn-record update are not built. Trigger: a request for the Anomaly or event.

Deferred from: From spec-24-3 (crash recovery and registry completeness) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
