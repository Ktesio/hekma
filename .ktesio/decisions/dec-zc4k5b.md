+++
id = "dec-zc4k5b"
kind = "decision"
title = "Detached reconnections: named in the notice, counted in runs_detached, never an event alone"
created = "2026-12-01"
supersedes = ["dec-hdrftp"]
paths = ["crates/hekma-engine/src/engine.rs"]
tags = ["docs-port-findings"]
+++

Supersedes dec-hdrftp, on the coordinator's ruling after two AI-55 reviews. Detached reconnections do not by themselves record a `recovery` event or set `GET /v0/host`'s `recovery` (a start with a detached agent running would otherwise record one every time). The started notice always names them ("reconnected to N detached agent(s) left running by the previous host: ..."), so the fact is surfaced. When an event is recorded for real work it carries the detached count in its own field `runs_detached`; `runs_adopted` does not include them. Also from the review: `hekma-host --handoff --no-handoff` is refused with exit 2; the roll and the absorption of the per-call files wait for the other file's lock and say on stderr when a moved row could not be removed; a released-then-rerouted call in flight at a kill closes as `pass` (documented, a follow-up); a proxy-level test pins that the hold mark is cleared on release.
