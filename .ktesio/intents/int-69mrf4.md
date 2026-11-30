+++
id = "int-69mrf4"
kind = "intent"
title = "Deferred: A hint's x-hekma-labels apply only when it creates the Run"
created = "2026-11-30"
supersedes = ["int-gxst2e"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...~2#6110aa8c"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Design Notes: Hints) summary: A hint's x-hekma-labels apply only when it creates the Run; later different labels on the same hint are ignored. Caller label updates come with announce. evidence: domain/runs/wire.rs (ensure_wire_run takes the labels on creation only). Trigger: story 23.2 (announce and Caller label updates). partly-absorbed: story 23-2 (2026-11-13) — a re-announce updates the Caller labels; a bare hint with different labels is still creation-only. Re-pointed trigger: a user report that hint labels must update.

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
