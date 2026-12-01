+++
id = "int-wwnpts"
kind = "intent"
title = "Deferred: No EngineEvent::Handoff family and no per-Run report of processes lost across the hand-over"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-2-handoff-mode-a...~3#f8d0c7e2"
+++

source_spec: spec-24-2-handoff-mode-and-in-place-upgrades.md (T7: the hand-over report and events) summary: No EngineEvent::Handoff family and no per-Run report of processes lost across the hand-over. The predecessor and successor note the released and reconnected counts instead. evidence: crates/hekma-host/src/lib.rs. Trigger: the next 24-2 phase.

Deferred from: From spec-24-2 (Handoff Mode and in-place upgrades) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
