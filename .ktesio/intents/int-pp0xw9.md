+++
id = "int-pp0xw9"
kind = "intent"
title = "Deferred: A call held at the proxy whose Run Key is revoked before release must be rejected at release with..."
created = "2026-12-01"
supersedes = ["int-mt8x7v"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...~2#679a962e"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: R1.7 held calls) summary: A call held at the proxy whose Run Key is revoked before release must be rejected at release with the typed revoked-credential response, never forwarded. No call can be held yet. evidence: domain/runs/keys.rs (revocation commits and publishes before ack; a held-call path will need to re-read the key index at release). Trigger: story 23.4 (wire hold/release). resolved: story 23-4 (metering/proxy/forward.rs re-validates a released held call against the CURRENT snapshot: a revoked key answers WireError::CredentialRevoked ...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
