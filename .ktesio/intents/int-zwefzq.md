+++
id = "int-zwefzq"
kind = "intent"
title = "Deferred: AD-18 Steps 2–4 (named scopes with the debt ratchet, the StoreGate splits, SupervisorShared/Ins..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-4-scale-substrat...~2#93e4dd32"
+++

source_spec: spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (Phase 4) summary: AD-18 Steps 2–4 (named scopes with the debt ratchet, the StoreGate splits, SupervisorShared/InstanceState) and Step 1's full 25-instance adversarial fixture are not built yet. Step 0 landed in phase 4a. Step 1's TimedMutex and the tightened 6 s isolation bound landed in phase 4b, where the instrument showed a stuck send holding both engine locks for its whole bound. evidence: crates/hekma-engine/src/engine.rs (bare .lock() sites). Trigger: phase 4 of the story.

Deferred from: From spec-24-4 (scale substrate) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
