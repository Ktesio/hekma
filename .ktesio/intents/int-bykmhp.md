+++
id = "int-bykmhp"
kind = "intent"
title = "Deferred: The proxy binds 127.0.0.1 only"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...~3#cd5250bc"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Design Notes: Bind and auth posture) summary: The proxy binds 127.0.0.1 only; IPv6 loopback (::1) is not served. evidence: metering/proxy/mod.rs (the loopback check refuses any other address). Trigger: a user report that needs ::1.

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
