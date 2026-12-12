+++
id = "int-b9wxk2"
kind = "intent"
title = "Item 32: a set resume or release lifts a child whose holder the same set lifts"
created = "2026-12-12"
links = ["implements:dec-qdv10h"]
supersedes = ["int-2278v7"]
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["runs", "status-done"]
+++

Problem: A set `resume` (`hekma agent resume --selector ...`) or `release` (`hekma release --selector ...`) over a held Run and a child held only by it plans every Run before any acts. So the child is refused ("it is held because its parent Run ... is held", exit 4) though the same set lifts that parent, and `hekma run show` then reads the child active. A release set that lists the child first refuses it; one that lists the parent first answers it `unchanged`. The answer depends on set order and contradicts the Run's real state. Ruling dec-qdv10h (extends dec-j6cet5): when the Run that holds a child is in the same set and the set lifts it, the child is lifted too and answers like the others (`resumed`, `released`).

Acceptance checks:
ac1: A set `resume` over a held Run and a child held only by it answers the child `resumed` (exit 0) whichever acts first, and `hekma run show` then reads the child `active`.
ac2: A set `release` over a held Run and a child held only by it answers the child `released` in either set order.
ac3: A child whose holder is outside the set is still refused (`held by parent`, exit 4), and so is one whose holder's act in the same set did not lift it.
ac4: A set `--dry-run` plans such a child as acting, as the act does.
ac5: docs/commands.md and docs/control-api.md say it, including the exit-code bullet, and CHANGELOG and RELEASE_NOTES say it, with no planning ids.
