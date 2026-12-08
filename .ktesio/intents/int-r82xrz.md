+++
id = "int-r82xrz"
kind = "intent"
title = "Deferred: hekma.bypass.detected is not emitted: bypass detection (22-4) is not built yet (24-5 was built be..."
created = "2026-12-08"
supersedes = ["int-9rqhcc"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma.bypass.detected is not emitted: byp... 9d684bdd#7d9d8b8f"
+++

source_spec: spec-24-5-otlp-metrics-v2.md (Tasks: the bypass feed) summary: hekma.bypass.detected is not emitted: bypass detection (22-4) is not built yet (24-5 was built before 24-1 and 22-4). The family, its hekma.provider.host attribute and its exemplars join when 22-4 lands. evidence: crates/hekma-host/src/otlp/v2.rs (module docs). Trigger: 22-4's build. Resolved 2026-11-14 by the 22-4 build: hekma.bypass.detected is emitted (by hekma.provider.host, depth and allow-listed labels, the Run as exemplar), counting the bypass Anomaly only. resolved: story 22-4 (hekma.bypass.detected is emitted by hekma.provider.host, crates/hekma-host/src/otlp/v2.rs) 2026-12-01

Deferred from: From spec-24-5 (otlp-metrics v2) — build, 2026-11-14
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
