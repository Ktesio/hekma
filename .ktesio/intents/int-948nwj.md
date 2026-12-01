+++
id = "int-948nwj"
kind = "intent"
title = "Deferred: A Run launched directly (no Shim) stays unreported rather than storing unavailable (no-shim)"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-4-bypass-detecti...~4#c5cfb8dd"
+++

source_spec: spec-22-4-bypass-detection-in-the-shim.md (T5: the no-shim state) summary: A Run launched directly (no Shim) stays unreported rather than storing unavailable (no-shim). evidence: crates/hekma-engine/src/domain/supervisor/mod.rs (record_bypass_reports). Trigger: Handoff Mode making the Shim the default, when a direct launch becomes the exception worth naming.

Deferred from: From spec-22-4 (bypass detection in the Shim) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
