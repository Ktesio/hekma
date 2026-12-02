+++
id = "int-qa5x6f"
kind = "intent"
title = "A service-mode gateway as a manifest adapter — the reference manifest, the gateway fake, four TCK section..."
created = "2026-12-02"
supersedes = ["int-9hwbqj"]
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-18-5-gateway-manifest-tck.md#4f3d1dfa"
+++

Problem: Epic 18 shipped its four service-grade behaviors story by story — readiness gating (18-1), declared liveness (18-2), exit-code classes (18-3), cooperative pause + drain (18-4) — each proven by engine-suite drills against minimal fixtures. What does not exist is the epic's INTEGRATION PROOF: one real gateway-shaped service agent that declares ALL of it at once, and a Conformance Test Kit that holds ANY adapter to the same behaviors section by section. The TCK today (8 sections) still describes the pre-epic lifecycle (its crash leg even hardcodes the "300ms readiness window" worl...

Acceptance checks:
ac1: Given the reference gateway manifest, the conformance run reports all twelve sections pass — one subject exercising readiness gating, declared liveness, exit classes, and the drain composite end-to-end (the epic integration proof, CI-green).
ac2: Given a subject that declares NONE of the four, the new sections report not_applicable with reasons naming the missing declarations (never fabricated passes, never penalized absences) — pinned.
ac3: Given the kit's gateway manifest text and docs/manifest.md's reference example, both show the same five declarations (the docs example is the kit's shape — no drift in the section set).
ac4: Given the hermes deprecation surface after this story, the notes state the successor has landed and removal stays at a future MAJOR; hermes behavior is unchanged (pinned by the existing hermes suite passing untouched).
ac5: Given handoff: the four house gates pass; coverage ≥ 95%; no engine-crate behavior changes (the diff touches conformance + docs only — plus at most the fixture's minimal unifying flag, recorded).

Status: review
Full text: _bmad-output/implementation-artifacts/spec-18-5-gateway-manifest-tck.md
