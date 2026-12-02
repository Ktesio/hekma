+++
id = "int-n5jrzq"
kind = "intent"
title = "Deferred: No OTLP counter for unscented calls yet"
created = "2026-12-01"
supersedes = ["int-y30h3q"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-3-scent-check-mo...#28608729"
+++

source_spec: spec-22-3-scent-check-modes.md (Ask First O7) summary: No OTLP counter for unscented calls yet; the count surfaces through the unscented Anomaly, the proxy's counters and its once-a-minute note. evidence: metering/proxy/forward.rs unscented_served / unscented_refused. Trigger: otlp-metrics v2 (24-5). RESOLVED 2026-11-14 by 24-5 (otlp-metrics v2). resolved: story 24-5 (hekma.calls.unscented with outcome served/refused, crates/hekma-host/src/otlp/v2.rs) 2026-12-01

Deferred from: From spec-22-3 (Scent-Check Modes) — build, 2026-11-13
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md
