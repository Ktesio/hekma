+++
id = "int-mjve4r"
kind = "intent"
title = "Deferred: Phase 2 wired the Shim in on Unix, opt-in (ProcHandle, Shim columns in schema 27, adoption by rec..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-1-one-shim-per-s...#9f14e932"
+++

source_spec: spec-24-1-one-shim-per-supervised-process.md (Phase 2 leftovers) summary: Phase 2 wired the Shim in on Unix, opt-in (ProcHandle, Shim columns in schema 27, adoption by reconnect). Still to build: record-before-launch; the claim rename; EngineEvent::Shim; the Shim's own hardening (subreaper, non-dumpable); a shim command in hekma-host; turning the Shim on by default once O3 is ruled. evidence: crates/hekma-engine/src/domain/supervisor/proc.rs. Trigger: Islam's O3 ruling (ledger question 32).

Deferred from: From spec-24-1 (one Shim per supervised process) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
