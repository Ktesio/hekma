+++
id = "int-8xtv08"
kind = "intent"
title = "Deferred: A ::1 bind of the proxy stays deferred (23-1's entry)"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-5-authenticated-...#010bbf75"
+++

source_spec: spec-22-5-authenticated-proxy-beyond-loopback.md (Deferrals) summary: A ::1 bind of the proxy stays deferred (23-1's entry); the classification lands (a ::1 peer is loopback, :: and 0.0.0.0 never are). Certificate provisioning and in-process rotation, mutual TLS, and the proxy-access OTLP counter are not built. evidence: metering/proxy/mod.rs (peer_is_loopback), docs/metering-proxy.md (What is still planned). Trigger: an Operator asking for rotation or mTLS; 24-5 for the counter.

Deferred from: From spec-22-5 (the authenticated proxy beyond loopback) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
