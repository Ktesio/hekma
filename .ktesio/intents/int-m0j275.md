+++
id = "int-m0j275"
kind = "intent"
title = "An in-place upgrade hands over agents the old host adopted, and its notice counts only held agents"
created = "2026-12-04"
links = ["depends_on:int-6hyfnh"]
supersedes = ["int-gdcjjk"]
paths = ["crates/hekma-engine/src/domain/registry.rs", "crates/hekma-engine/src/domain/supervisor/reaper.rs", "crates/hekma-engine/src/domain/supervisor/mod.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/lib.rs", "crates/hekma/tests/shim_cli.rs"]
tags = ["docs-port", "handoff", "bug", "status-done"]
+++

Docs-port finding (Websites & Content, ktesio.dev TODO item 26, found at main 284afd81, reproduced 3 of 3): an in-place upgrade (`hekma serve --upgrade`) drops an agent that the old host ADOPTED rather than started. The old host's release (`Registry::release_spawn_owner`) cleared the spawn record's owner but not its adoption lease, which still named the old host; the successor opens while the old host is alive, finds a live leaseholder and skips the record ("adopted by another live engine ... THIS engine holds no handle for it"). The successor's notice still said "1 agent(s) reconnected" (it counted Fleet rows), and the agent ran on unwatched until the next upgrade or stop killed it.

Acceptance:
- ac1: Releasing an agent to its Shim clears both the owner and the adoption lease on its spawn record, so the next engine adopts it at once even while the releasing engine is alive.
- ac2: A host that adopted a Shim-held agent after a crash, then upgraded in place (twice), hands the agent to each successor: it keeps running, answers `send`, and no successor logs a skip.
- ac3: The successor's "took over ... N agent(s) reconnected" notice, and the count it sends the predecessor, count only agents the successor holds a handle for (adopted plus detached), never Fleet rows (AI-18).
- ac4: Any agent the successor's open skipped because another live engine supervises or leases it is named in that notice.
- ac5: docs and CHANGELOG describe the fix.
