+++
id = "int-gxst2e"
kind = "intent"
title = "Deferred: A hint's x-hekma-labels apply only when it creates the Run"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...~2#66da5793"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Design Notes: Hints) summary: A hint's x-hekma-labels apply only when it creates the Run; later different labels on the same hint are ignored. Caller label updates come with announce. evidence: domain/runs/wire.rs (ensure_wire_run takes the labels on creation only). Trigger: story 23.2 (announce and Caller label updates).

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
