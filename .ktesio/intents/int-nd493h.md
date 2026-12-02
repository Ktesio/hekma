+++
id = "int-nd493h"
kind = "intent"
title = "Deferred: Cross-engine revocation propagation: a second engine on the same state dir (an embedder beside he..."
created = "2026-12-02"
supersedes = ["int-nzkgsa"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Cross-engine revocation propagation: a se... b66601bb#4745b57f"
+++

source_spec: spec-22-1-run-keys.md (Design Notes: the snapshot index) summary: Cross-engine revocation propagation: a second engine on the same state dir (an embedder beside hekma serve) publishes its own snapshot, so a revocation it commits reaches the host's snapshot only on the host's next open. Harmless for the Control API — every Run Key action is a write that re-validates the key's row inside its job, and a snapshot miss falls back to one store read (Engine::credential_state) — but a proxy that reads only the snapshot would honour a key another engine revoked. evidence: domain/runs/keys.rs (caller_check), crates/hekma-host/src/control/auth.rs (authorize's store fallback, now on the engine's lock-free credential reader). Trigger: story 23.1 (the proxy reads only the snapshot) and story 24.4 (snapshot scale and cross-process publication).

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
