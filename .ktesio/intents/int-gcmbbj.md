+++
id = "int-gcmbbj"
kind = "intent"
title = "Deferred: Once the predecessor has sent its socket and lock, a successor failure is not rolled back"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-2-handoff-mode-a...#a9d452ab"
+++

source_spec: spec-24-2-handoff-mode-and-in-place-upgrades.md (T5: rollback after the offer) summary: Once the predecessor has sent its socket and lock, a successor failure is not rolled back. The predecessor exits non-zero, and the next hekma command starts a host that reconnects to the Shims. The metering proxy is unserved until then. evidence: crates/hekma-host/src/lib.rs (hand_over). Trigger: a successor failure seen in the field, or the crash-recovery story (24-3).

Deferred from: From spec-24-2 (Handoff Mode and in-place upgrades) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
