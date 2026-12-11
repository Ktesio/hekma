+++
id = "int-754m7g"
kind = "intent"
title = "Item 31: a set resume or release words still_parked from the state after the whole set acted"
created = "2026-12-11"
links = ["implements:dec-j6cet5"]
supersedes = ["int-sm5vxj"]
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["runs", "bug", "status-done"]
+++

Problem: a set `resume` or `release` words each Run's `still_parked` right after that Run's own act, from the state at that moment, so a Run is told its calls stay parked for a reason the same set then lifts: a held child told "a Run above it is held" while the set resumes its parent (and `hekma run show` then reads it `active`), a child listed before its parent in a `release`, and a Run inside an engine-observed agent told "its agent is paused" while the set resumes the agent's own Run. Docs-port item 31, point 1.

Acceptance checks:
ac1: A set `resume` over a held Run and its held child answers the child with no `still_parked` once the set has resumed both, whichever acts first.
ac2: A set `release` listing a held child before its held parent answers the child with no `still_parked`; a Run that stays parked still says why, and a refused Run keeps its refusal.
ac3: docs/control-api.md and docs/commands.md say a set result's `still_parked` is written once the whole set has acted.
ac4: CHANGELOG and RELEASE_NOTES say it; no planning ids.
ac5: A set `resume` over a Run inside an agent and the agent's own Run answers the inner Run with no `still_parked` in either order, not "its agent is paused".
