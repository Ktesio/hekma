+++
id = "dec-gjva44"
kind = "decision"
title = "A Run's own Scent-Check Mode alone is a limits change"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/runs/mod.rs", "crates/hekma-engine/src/domain/runs/limits.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port finding 13 (ktesio.dev TODO, Upstream item 13): `PATCH /v0/runs/{id}/limits` with only `{"scent_check": "enforce"}` was refused `400 invalid-request` ("name at least one limit to set or clear"), because `RunLimits::is_set` ignores `scent_check` and `RunLimitChange::validate` saw an empty change.

Decision: fix the code, and keep `is_set` meaning "a money field is set" (a ceiling of either scope or the Breach Action). A new `RunLimits::is_any_set` also counts the Scent-Check Mode. `validate`, `only_clears` (so a mode set beside a clear is not a pure clear), the budget read's "layer is empty" skip (`caller_limits` was dropped from the JSON when it held only a mode) and `hekma budget show`'s "set by the Caller" line use `is_any_set`.

Why not widen `is_set` itself: the store writes a layer's action row only when `is_set()` holds, and a Caller layer holding only a mode must not gain an action row; the other callers (open-time Caller ceilings, `keys.rs`) are about ceilings.

Not changed: a mode still cannot be cleared (`clear` has no `scent-check` field; the Operator and Host set modes on Policies and get `400 invalid-request` naming `hekma policy change`), and `hekma budget set` has no `--scent-check` flag (only the Run's own Caller sets one, through its Run Key), so the CLI needed no new flag; its display now shows a Caller's mode.
