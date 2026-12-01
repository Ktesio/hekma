+++
id = "dec-khnc59"
kind = "decision"
title = "Sweep review round: a heartbeat grants an opened child no Lease, every Run starts with its creation as activity"
created = "2026-12-01"
links = ["implements:dec-q9m7d1", "touches:dec-ew2nck"]
paths = ["crates/hekma-engine/src/domain/runs/announce.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/runs/lease.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Review round on the Lease sweep (dec-q9m7d1, dec-ew2nck). Two holes let an opened child be swept or missed against the ruling "opened children are never swept by default"; the rulings below are the coordinator's, applied.

1. A heartbeat grants no Lease to an opened child. `announce::heartbeat` called `note_activity(grant = true)`, which gave ANY Run a 60-second Lease, so an opened child that heartbeated once was then swept by the Lease pass under the default scope (the Lease pass reads every depth). Now only a Run at depth `wire` is granted a Lease by a heartbeat (the documented behaviour for a wire Run, kept); a Run holding a Lease extends it; an opened child (depth `announced` or `observed`, no Lease, not created by an announce, which always grants one at creation) records `last_activity_at` only. Under `wire-and-children` that recorded activity is what keeps the child alive: it is swept only once the idle window has passed since its last heartbeat or call. Announced Runs keep their Lease behaviour. docs/runs.md and docs/control-api.md say which Runs are granted one.
2. Every open Run is stamped with `last_activity_at = created_at` at insert (`insert_run`). It was NULL until a first call or heartbeat, and a NULL never compares as idle, so `wire-and-children` never read a child that was opened after schema 20 and never called. The v20 seed (`last_activity_at = updated_at` for Runs open at the upgrade) and the default `wire` scope are unaffected; both keep their tests. An ended Run has no activity. No migration back-fills NULLs: nothing shipped before this build, so only pre-release databases hold them.

Read surfaces now carry the engine's own `LeaseOptions` (the registry holds them, set at open), so `silent_ends_at` on `run show`, the Run document and the listing agrees with the sweeper's fallback when no Operator setting is stored; it used to fall back to the library default.

Deviation, kept on purpose: dec-q9m7d1 refused only a window of 0 or shorter than the sweep interval. dec-ew2nck also refuses a window above 30 days (2,592,000 seconds), which the ruling did not ask for; the coordinator has put it to Islam as a deviation. It is kept because a window of years makes the stored setting a way to silence the sweep without saying so, and `u64::MAX` overflows the end-time arithmetic.

Second review round. `held_ancestor` now names the nearest ancestor that really holds the Run: one with its OWN `hold` disposition, or a process-owning Run that is `held` (a paused process). An ancestor held only by the cascade (`parent-paused` from something higher) or by having been opened under a hold is skipped, so a three-level case (paused agent G, cascaded P, C) names G with `hekma agent resume <name>` rather than P, and a child under an ancestor held by nothing releases for real. The remedy follows the reason: an own hold gets `hekma run release <id>`, a paused process the agent's resume.

A read-only engine (`Engine::open_read_only`, the CLI's path) takes only a state directory, so it has no `LeaseOptions` and keeps the library defaults for the read-side `silent_ends_at`; an embedder's non-default windows are shown by it only once stored as an Operator setting (docs/hosting.md says so). The writing engine, which the sweeper runs in, carries its own options to every read surface.
