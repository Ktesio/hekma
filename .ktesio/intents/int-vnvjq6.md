+++
id = "int-vnvjq6"
kind = "intent"
title = "Deferred: All post-registration pre-section failures (tempdir, Engine::open, snapshot read) are mislabeled ..."
created = "2026-12-03"
links = ["touches:int-mxqttm"]
supersedes = ["int-z5ms8p"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@All post-registration pre-section failure... f7ce798e#c76ec72b"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md summary: All post-registration pre-section failures (tempdir, Engine::open, snapshot read) are mislabeled "registration failed" across all 8 report sections. evidence: Story 6-4 adversarial review (blind-hunter + edge-case-hunter EC1); needs a stage-differentiated error type plus new covered arms — deferred to avoid thinning the 95% coverage margin in this story. resolved: story 15-3 (2026-10-17) — the Stage enum (StateRoot/EngineOpen/Registration/ CapabilitiesRead/SnapshotRead) renders per-stage prefixes on every selected section; all five arms pure-render-pinned, Registration keeps the byte-identical compat prefix, StateRoot has a real unusable-root trigger, SnapshotRead's corruption shapes are helper-level pinned (the engine rewrites the snapshot at registration, so a post-registration corruption is not cheaply reachable through the pipeline).

Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
