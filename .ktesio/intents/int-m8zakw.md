+++
id = "int-m8zakw"
kind = "intent"
title = "Drive every capability through the library alone"
created = "2026-12-02"
supersedes = ["int-cs1t0z"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-7-1-drive-every-capability-through-the-library-alone.md#43f071a9"
+++

Problem: FR-31's promise — a host drives the full UJ-3 flow (register→configure→cap→start→breach→pause→stop) through the engine library with no CLI — is unproven. The Blocking facade exists and kt uses it, but no test demonstrates the whole journey library-only, and nothing pins the library path as *behaviorally identical* to the CLI path.

Acceptance checks:
ac1: Given the host test, when it runs, then the full flow completes library-only and every assertion comes from the shared uj3 module.
ac2: Given the CLI journey test, when it runs, then the same flow through documented commands passes the same shared assertions.
ac3: Given the flow's breach leg, when usage crosses the token ceiling (and separately the dollar cap is proven by the shared expectations already covered in cost.rs's matrix), then the instance pauses with BudgetExceeded, the breach event is recorded, and fleet/usage reads report honestly.
ac4: Given the boundary gate, when CI runs, then kt's normal/build graph is unchanged.
ac5: Given the full battery (fmt, clippy, tests, tarpaulin ≥95%, check_docs, test_automation), then everything passes.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-7-1-drive-every-capability-through-the-library-alone.md
