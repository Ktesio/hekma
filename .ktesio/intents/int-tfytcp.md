+++
id = "int-tfytcp"
kind = "intent"
title = "Deferred: An unauthenticated remote call is answered without reading its body and its connection closes (co..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-5-authenticated-...~3#e0281117"
+++

source_spec: spec-22-5-authenticated-proxy-beyond-loopback.md (Tasks 5: the body bound, and the no-leak sweep) summary: An unauthenticated remote call is answered without reading its body and its connection closes (connection: close); the spec's sentinel no-leak sweep across a kill -9 and restart is covered by the reopen leg (revoked across a reopen) and the strip assertion, not by a byte scan of the state directory. evidence: metering/proxy/forward.rs, the end-to-end test. Trigger: the independent security review.

Deferred from: From spec-22-5 (the authenticated proxy beyond loopback) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
