+++
id = "int-nxwfkr"
kind = "intent"
title = "Deferred: The intake's skips, bound-key labels and re-bases are host diagnostics and partialSuccess only"
created = "2026-12-03"
supersedes = ["int-g14fty"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The intake's skips, bound-key labels and ... 2403085d#f94ac30a"
+++

source_spec: spec-23-3-inbound-otlp-and-observed-runs.md (Design Notes: no new exported counter) summary: The intake's skips, bound-key labels and re-bases are host diagnostics and partialSuccess only; no exported OTLP counter yet. evidence: crates/hekma-host/src/control/auth.rs (AuthDiagnostics::intake). Trigger: otlp-metrics v2 (24-5). RESOLVED 2026-11-14 by 24-5 (otlp-metrics v2). resolved-in-part by story 24-5 (2026-12-01): the intake's skips export as hekma.telemetry.received{outcome=skipped} (otlp/v2.rs); bound-key labels and counter re-bases remain host diagnostics only (AuthDiagnostics::intake). Trigger: a request to export those two.

Deferred from: From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
