+++
id = "int-hmreqk"
kind = "intent"
title = "Deferred: An agent that re-emits a self-reported usage line it first emitted before an adoption is counted ..."
created = "2026-12-02"
supersedes = ["int-97b1pj"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@An agent that re-emits a self-reported us... a93389c3#b16a9db1"
+++

source_spec: spec-21-1-the-store-writer-and-run-scale-storage.md (Design Notes: launch generation) summary: An agent that re-emits a self-reported usage line it first emitted before an adoption is counted again, because the adoption bumped the launch generation in the dedup key. The engine itself never re-reads such a line (the drain anchors at end of file on adoption), and the error is an overcount, AD-8's safe direction. evidence: store/run_store_sqlite.rs (idx_usage_events_dedup on instance, run, generation, sequence); supervisor/reaper.rs bumps the generation at adoption. Trigger: story 21.2 (a Run that spans relaunches) — decide whether self-reported rows key on the agent process's launch and observed rows on the engine's attach. re-deferred by story 21-2 (2026-11-02): the Run now spans relaunches but the dedup key is unchanged (instance, run, generation, sequence); the overcount stays the safe direction. New trigger: story 23.1, when proxied usage keys on call ids and self-reported usage is the only sequence-keyed source.

Deferred from: implementation of spec-21-1-the-store-writer-and-run-scale-storage (2026-10-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
