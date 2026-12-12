+++
id = "dec-cbbw07"
kind = "decision"
title = "Hekma terminal D2: top is a module in crates/hekma behind the default-on feature top"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:int-rbm9yv"]
paths = ["crates/hekma/Cargo.toml"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

`hekma top` is a module `crates/hekma/src/top/` inside the `hekma` crate, behind the default-on cargo feature `top`. No new crate and no edit to the boundary allowlist.

It is synchronous: threads and `mpsc`, no async and no OS `cfg` in `crates/hekma`, so it stays inside the embed-clean audit. The model, view and input layers are pure and tested with `TestBackend` snapshots, which keeps the 95% coverage gate reachable. CI gains a `--no-default-features` build, clippy and test so the non-`top` path does not rot, and an embed-clean check that `crates/hekma/Cargo.toml` has no `event-stream` feature.

Implements the placement FR-57 and story 21.7 (int-rbm9yv) left open; AD-20 keeps `top` a CLI over the Control API.
