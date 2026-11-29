+++
id = "int-nzkgsa"
kind = "intent"
title = "Deferred: Cross-engine revocation propagation: a second engine on the same state dir (an embedder beside he..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...~5#a8053904"
+++

source_spec: spec-22-1-run-keys.md (Design Notes: the snapshot index) summary: Cross-engine revocation propagation: a second engine on the same state dir (an embedder beside hekma serve) publishes its own snapshot, so a revocation it commits reaches the host's snapshot only on the host's next open. Harmless for the Control API — every Run Key action is a write that re-validates the key's row inside its job, and a snapshot miss falls back to one store read (Engine::credential_state) — but a proxy that reads only the snapshot would honour a key another engine revoked. evidence: domain/run...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
