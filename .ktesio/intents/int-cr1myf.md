+++
id = "int-cr1myf"
kind = "intent"
title = "Deferred: The OTLP exporter accepts http:// endpoints ONLY in v1"
created = "2026-12-01"
supersedes = ["int-9r1jds"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-1-otlp-telemetry...#cd876798"
+++

source_spec: spec-20-1-otlp-telemetry-export.md (pre-decided gate: https deferred) summary: The OTLP exporter accepts http:// endpoints ONLY in v1; an https:// value is a typed startup refusal naming the deferral. Reopens when a user names an https collector as a real need — the work is a TLS connector on the host's POST client (the engine's metering listener already proves the hyper-rustls shape, vendored roots) plus a self-signed-root test seam, all inside crates/hekma-host/src/otlp/client.rs. evidence: crates/hekma-host/src/otlp/client.rs build_post_url (the https arm returns the named...

Deferred from: Deferred from: implementation of spec-20-1-otlp-telemetry-export (2026-10-25)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md
