+++
id = "dec-meme17"
kind = "decision"
title = "Detached reconnections record their own recovery event, and the start and takeover notices name them"
created = "2026-12-08"
supersedes = ["dec-at2xrh"]
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-engine/src/domain/recovery.rs", "docs/hosting.md"]
tags = ["docs-port-findings"]
+++

Supersedes dec-at2xrh on one sentence: it said an in-place upgrade's notice does not name detached agents, and the upgrade fix of 2026-12-04 made it name them. Islam's ruling of 2026-12-02 on the recovery event is unchanged. Checked at 8b0fbbc4.

Supersedes dec-zc4k5b on Islam's ruling of 2026-12-02 (relayed by the coordinating session): "no recovery event" for detached reconnections was not accepted. A Service Host start that reconnects to detached agents records the one `recovery` event (kind `recovery`, change `recovered`, schema_version 1, same shape) even when nothing else was reconciled, and `runs_detached` counts them; `runs_adopted` still never includes them, and they are still never cleaned up. The started notice keeps naming them. Consequence, accepted: a host restarted while a detached agent runs records one `recovery` event per start, and `GET /v0/host`'s `recovery` carries it. An in-place upgrade (previous owner still alive) records none, but its `took over` notice names each detached agent as `<name> (detached)` (commit 5a278dd9, int-gdcjjk ac3); and a start with nothing to adopt, reconnect to, clean up or close records none. (The sentence before is unchanged from dec-at2xrh.) Everything else dec-zc4k5b recorded (the `--handoff --no-handoff` refusal, the roll and absorption locks, the released-then-rerouted gap, the hold-mark test) stands. Spine: AD-23 amendment 2026-12-02.
