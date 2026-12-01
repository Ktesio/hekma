+++
id = "int-pn8e4k"
kind = "intent"
title = "Deferred: A lost Shim's child is not probed and supervised directly (supervised-degraded), and no new Shim ..."
created = "2026-12-01"
supersedes = ["int-s1jac3"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-3-crash-recovery...~2#8bbb673d"
+++

source_spec: spec-24-3-crash-recovery-and-registry-completeness.md (T4: Shim death) summary: A lost Shim's child is not probed and supervised directly (supervised-degraded), and no new Shim is started for its relaunch. Partly resolved 2026-11-14 (phase 2): the child is probed and re-held directly, never relaunched beside itself, and the degradation is noted. Still open: the supervised-degraded Anomaly and a shim lost event, and updating the spawn record. evidence: crates/hekma-engine/src/domain/supervisor/proc.rs. Trigger: 24-3 phase 2. resolved-in-part by story 24-3 (2026-12-01): a lost Sh...

Deferred from: From spec-24-3 (crash recovery and registry completeness) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
