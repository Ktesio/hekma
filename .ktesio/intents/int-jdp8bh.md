+++
id = "int-jdp8bh"
kind = "intent"
title = "An agent's pause holds every Run it started, even through an ended Run"
created = "2026-12-05"
links = ["implements:dec-8gcj5g"]
paths = ["crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/runs/ops.rs"]
tags = ["enforcement", "docs-port"]
+++

Problem: the walk that decides whether a Run is held stopped at the first ended Run above it (`held_ancestor`, the sweep's parked read `PARKED_RUNS_SQL`, and through `still_held` the lift beneath an ended Run, `free_below_ended`). That is right for an Operator hold or a breach `pause` latch on a Run that ends: the Runs beneath it are freed. It is wrong for an agent's pause. Pause supervised agent A, whose child Run B has a child C, all inside the agent. When B closes while A is paused, C went back to `active` (`parent-resumed`): the sweep could silence and end it (keys revoked, under `wire-and-children`), and `hekma release C` was accepted, though the agent that started it was still paused. The same held when B had already ended before the pause: the pause held C, but a release of C was accepted. Ruled 2026-12-05: an agent's pause holds every Run the agent started, even through an ended Run.

Acceptance checks:
ac1: Given paused agent A with child B and grandchild C inside it, when B ends while A is paused, then C stays `held`, the sweep (`wire-and-children` scope, past both windows) neither silences nor ends it, and a release of C is refused with a message naming A and `hekma agent resume <agent>`; resuming A frees C (`parent-resumed`).
ac2: Given agent A with an ended child B and an open grandchild C, when A is paused, then C is `held` and a release of C is refused the same way, until A resumes.
ac3: The sweep's parked read and the hold walk agree: an open `active` Run beneath a paused agent that the pause cascade does not set `held` (another instance's Run) is spared by the sweep through an ended Run, and `held_ancestor` names the paused agent for it; the parked read keeps its partial indexes (the plan test).
ac4: An Operator hold, or a breach latched under `pause`, on a Run that ends still frees the Runs beneath it; an Operator hold on a Run above an ended Run does not reach the Runs beneath the ended one; an Operator hold on a child inside a paused agent that ends leaves the Runs beneath it held by the agent's pause.
ac5: docs/runs.md, docs/announce.md and docs/metering-proxy.md say an agent's pause holds every Run the agent started even when one between has ended, while an Operator hold (or a breach `pause`) on a Run that ends frees the Runs beneath it; CHANGELOG.md and docs/RELEASE_NOTES.md carry the Unreleased entry.
ac6: Gates: fmt, clippy, workspace tests and check_docs green.
