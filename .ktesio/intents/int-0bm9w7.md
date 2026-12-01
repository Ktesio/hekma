+++
id = "int-0bm9w7"
kind = "intent"
title = "Deferred: A held call is parked before its body is read, so held calls cost connections, not buffered bytes"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-4-wire-hold-rele...~4#19c1f1c3"
+++

source_spec: spec-23-4-wire-hold-release-reroute-reject.md (Tasks: the held-byte budget) summary: A held call is parked before its body is read, so held calls cost connections, not buffered bytes; the max_held_bytes budget is not needed and not built. The per-Run cap bounds held connections. evidence: metering/proxy/forward.rs. Trigger: none (recorded for the spec's change log).

Deferred from: From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
