+++
id = "dec-at2xrh"
kind = "decision"
title = "Detached reconnections record their own recovery event, and the started notice names them"
created = "2026-12-02"
supersedes = ["dec-zc4k5b"]
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-engine/src/domain/recovery.rs", "docs/hosting.md"]
tags = ["docs-port-findings"]
+++

Supersedes dec-zc4k5b on Islam's ruling of 2026-12-02 (relayed by the coordinating session): "no recovery event" for detached reconnections was not accepted. A Service Host start that reconnects to detached agents records the one `recovery` event (kind `recovery`, change `recovered`, schema_version 1, same shape) even when nothing else was reconciled, and `runs_detached` counts them; `runs_adopted` still never includes them, and they are still never cleaned up. The started notice keeps naming them. Consequence, accepted: a host restarted while a detached agent runs records one `recovery` event per start, and `GET /v0/host`'s `recovery` carries it. Unchanged: an in-place upgrade (previous owner still alive) records none and its notice does not name them, and a start with nothing to adopt, reconnect to, clean up or close records none. Everything else dec-zc4k5b recorded (the `--handoff --no-handoff` refusal, the roll and absorption locks, the released-then-rerouted gap, the hold-mark test) stands. Spine: AD-23 amendment 2026-12-02.
