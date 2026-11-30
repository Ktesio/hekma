+++
id = "int-80ydrx"
kind = "intent"
title = "Deferred: The intake's skips, bound-key labels and re-bases are host diagnostics and partialSuccess only"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-3-inbound-otlp-a...~4#4f79213d"
+++

source_spec: spec-23-3-inbound-otlp-and-observed-runs.md (Design Notes: no new exported counter) summary: The intake's skips, bound-key labels and re-bases are host diagnostics and partialSuccess only; no exported OTLP counter yet. evidence: crates/hekma-host/src/control/auth.rs (AuthDiagnostics::intake). Trigger: otlp-metrics v2 (24-5).

Deferred from: From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
