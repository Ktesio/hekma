+++
id = "int-s8h720"
kind = "intent"
title = "Deferred: <state-dir>/serve.log, where every auto-started host appends its output, is never rotated or trimmed"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-4-one-data-path-...~5#ad98eaf2"
+++

source_spec: spec-21-4-one-data-path-owner.md (independent review, finding 7) summary: <state-dir>/serve.log, where every auto-started host appends its output, is never rotated or trimmed. evidence: crates/hekma-host/src/local.rs (spawn_detached opens it append-only). Trigger: the first report of a large serve.log, or the log-capture bound work for host logs — rotate at a size bound like the agent logs.

Deferred from: Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
