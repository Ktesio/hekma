+++
id = "int-qdkrp5"
kind = "intent"
title = "Deferred: Responses through the proxy are buffered whole, so a streamed completion's first token reaches th..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...#2f60dd6a"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Design Notes: Streaming, back-pressure and timeouts) summary: Responses through the proxy are buffered whole, so a streamed completion's first token reaches the client only when the whole response has (time to first token equals the full response time). evidence: metering/proxy/forward.rs (the Limited body collect before relay); docs/metering-proxy.md and docs/testing.md say so. Trigger: wire hold mid-stream (story 23.4) or a time-to-first-token report from a user.

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
