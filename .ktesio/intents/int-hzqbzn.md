+++
id = "int-hzqbzn"
kind = "intent"
title = "Deferred: The RUN_NONCE cross-process caveat"
created = "2026-12-03"
links = ["touches:int-9c2ge6"]
supersedes = ["int-wfvrn3"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The RUN_NONCE cross-process caveat ef1c159b#138b5ad4"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade.md summary: The RUN_NONCE cross-process caveat — a documented LIMITATION, to be kept visible: the RunId uniqueness tie-breaker guarantees PER-PROCESS uniqueness only (exactly what a multi-engine single-process host needs); cross-process uniqueness is NOT claimed (separate roots keep separate ledgers; conflation would only matter for merged ledgers, which Ktesio does not do). evidence: Documented on the allowlist entry in crates/ktesio-engine/tests/embed_clean.rs and in the embed-clean section of docs/testing.md; recorded here so a future change that ever merges ledgers (or externally consumes Run ids as globally unique) re-triages the nonce deliberately instead of inheriting the caveat silently.

Deferred from: implementation of spec-7-3-embed-clean-no-tty-no-prompts-blocking-facade (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
