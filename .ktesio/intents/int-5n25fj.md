+++
id = "int-5n25fj"
kind = "intent"
title = "Deferred: Adoption resolves liveness and exit codes via TWO INDEPENDENT reads of the same manifest file"
created = "2026-12-02"
supersedes = ["int-33w2y6"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Adoption resolves liveness and exit codes... 00642021#4adc13d5"
+++

source_spec: spec-18-3-exit-code-classes.md (review round 1, 2026-10-24 — item D1) summary: Adoption resolves liveness and exit codes via TWO INDEPENDENT reads of the same manifest file — adapter_launch_facts is called twice in the adoption path (once for the liveness resolution, once for the classes), so a manifest rewritten between the two reads yields MIXED-GENERATION supervision (liveness from generation A, exit codes from B) for the adopted instance's lifetime. The fix is a read-once resolver variant that resolves every declared section from ONE parsed document — it touches the three-sibling resolver API (resolve_readiness_probe/resolve_liveness_check/resolve_exit_codes all take the manifest path independently), an API-shape change beyond a review patch. evidence: crates/hekma-engine/src/domain/supervisor/reaper.rs — the adoption path's two adapter_launch_facts + read + parse round-trips; the "don't spam the same degradation twice" ordering note only holds because the liveness call happens to run first (blind-hunter finding, review round 1). Trigger: a host reports mixed-generation supervision (a liveness window from one manifest generation governing an exit-code table from another) after a manifest rewrite lands mid-adoption.

Deferred from: review round 1 of spec-18-3 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
