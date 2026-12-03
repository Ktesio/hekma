+++
id = "int-fmhm2s"
kind = "intent"
title = "Deferred: A call held at the proxy whose Run Key is revoked before release must be rejected at release with..."
created = "2026-12-03"
supersedes = ["int-pp0xw9"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A call held at the proxy whose Run Key is... 26a96e9c#7d8b3de3"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: R1.7 held calls) summary: A call held at the proxy whose Run Key is revoked before release must be rejected at release with the typed revoked-credential response, never forwarded. No call can be held yet. evidence: domain/runs/keys.rs (revocation commits and publishes before ack; a held-call path will need to re-read the key index at release). Trigger: story 23.4 (wire hold/release). resolved: story 23-4 (metering/proxy/forward.rs re-validates a released held call against the CURRENT snapshot: a revoked key answers WireError::CredentialRevoked and is never forwarded, R1.7) 2026-12-01

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
