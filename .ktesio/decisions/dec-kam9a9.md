+++
id = "dec-kam9a9"
kind = "decision"
title = "Compacted Run: a stored reference replays; only a new reference is refused"
created = "2026-12-01"
supersedes = ["dec-192kec"]
paths = ["crates/hekma-engine/src/domain/registry.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Supersedes dec-192kec on one point: a retry of an already stored reference on a compacted Run replays, not refused.

Reason: a script submits, the host times out after storing it, retention compacts the Run, the script retries and would get exit 4 although the submission was stored. The engine reads the stored reference first: identical figures answer `replayed: true`, other figures answer `reconciliation-conflict`, and only a NEW reference on a compacted Run is refused `run-compacted`. Everything else in dec-192kec stands (listing keeps working; message now points to `GET /v0/runs/{id}/reconciliation`, which is what shows the submissions; `hekma run show` does not).
