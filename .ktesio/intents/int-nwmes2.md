+++
id = "int-nwmes2"
kind = "intent"
title = "Deferred: hekma.bypass.detected is not emitted: bypass detection (22-4) is not built yet (24-5 was built be..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-5-otlp-metrics-v...#aff34196"
+++

source_spec: spec-24-5-otlp-metrics-v2.md (Tasks: the bypass feed) summary: hekma.bypass.detected is not emitted: bypass detection (22-4) is not built yet (24-5 was built before 24-1 and 22-4). The family, its hekma.provider.host attribute and its exemplars join when 22-4 lands. evidence: crates/hekma-host/src/otlp/v2.rs (module docs). Trigger: 22-4's build. Resolved 2026-11-14 by the 22-4 build: hekma.bypass.detected is emitted (by hekma.provider.host, depth and allow-listed labels, the Run as exemplar), counting the bypass Anomaly only.

Deferred from: From spec-24-5 (otlp-metrics v2) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
