+++
id = "int-th8539"
kind = "intent"
title = "Deferred: Bus delivery is at-most-once in the crash window"
created = "2026-12-03"
links = ["touches:int-fafyvf"]
supersedes = ["int-8jcreq"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Bus delivery is at-most-once in the crash... 1d9f8c1c#a82f53b8"
+++

source_spec: _bmad-output/implementation-artifacts/spec-7-2-subscribe-to-engine-events-with-stable-schemas.md summary: Bus delivery is at-most-once in the crash window — a process crash between a durable event append and its bus publish loses that ONE event from the stream (the durable logs stay complete). A resync/gap-detection helper (e.g. a per-instance commit cursor a host could use to detect a gap and re-read through the query APIs) is DEFERRED, not built in-story. evidence: EC1-3 crash-window findings on the 7-2 review triage. Append-then-publish is the story's ratified order ("never publish what did not commit" — pinned by the VG1 append-failure silence tests); closing the window would need either publish-before-append (violates the committed-truth guarantee) or a durable per-subscriber cursor (a new persistence surface, inside the spec's Never list). The recourse is documented on the bus module and in docs/architecture.md: the query APIs (transition_events, budget_breach_events, ledger reads) return the committed truth regardless of any crash. resolved: story 10-3 shipped the helper — Engine::resync_events / Blocking::resync_events + ResyncCursor (committed transitions/breaches/ledger rows → EngineEvents, exact per-family commit order, torn-tail tolerant, cursor-idempotent), acceptance-tested in crates/ktesio-engine/tests/resync_events.rs and documented in docs/embedding.md + testing.md and the bus module docs (2026-09-10)

Deferred from: implementation of spec-7-2-subscribe-to-engine-events-with-stable-schemas (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
