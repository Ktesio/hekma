+++
id = "dec-qdv10h"
kind = "decision"
title = "A set resume or release lifts a child whose holder the same set lifts"
created = "2026-12-11"
links = ["touches:dec-j6cet5"]
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["runs"]
+++

Decision (Islam, 2026-12-11, ruling on docs-port item 32, point 1; extends option A, `dec-j6cet5`): when the Run that holds a child (a held or paused ancestor, the one a refusal would name) is in the same set and the set lifts it, a set `resume` resumes the child too: the child answers like the others (`resumed`), and the command exits 0. A child whose holder is outside the set is still refused as today (`held by parent`, exit 4). The same rule applies to a set `release`, whatever the set order, including a release set that lists the child before its parent. A child a set `release` frees this way answers `released`, like the others, whichever of the two the set lists first (Islam, 2026-12-11, chose `released` over `unchanged`, asked by the Hekma item-32 session).

Why: each Run of a set is planned before any acts, so `hekma agent resume --selector …` over a held Run and the child it holds refused the child ("it is held because its parent Run … is held"), exit 4, while `hekma run show` then read the child `active`. The row must match what `hekma run show` reads afterwards, the same principle as option A. A `release` set that listed the parent first already answered the child without a refusal; one that listed the child first refused it, so the answer depended on set order.

How: a member refused only because a Run above it holds it, where that holder is a member of the same set, waits until the rest of the set has acted, then is planned again and acts (shallower members first); if its holder did not lift (that Run's own act was refused), it is refused as before.

Options not taken: keep the refusal and document it (the row would contradict `hekma run show`); refuse the whole set (punishes the rest for one child).
