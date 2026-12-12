+++
id = "dec-37q9rg"
kind = "decision"
title = "Hekma terminal D5: NFR-8 sign-off: insta (dev) approved, ratatui (runtime) conditional on the 4.1a proof"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:dec-q24d9p"]
paths = ["crates/hekma/Cargo.toml"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

NFR-8 sign-off (no new heavyweight runtime dependency without architecture sign-off).

- insta (dev-dependency, with `filters`): approved now, ahead of PR 2.1 which first needs it. It is dev-only and adds nothing to the shipped binary. PR 2.1 shows MSRV 1.96.1 and `cargo audit` clean when it adds it.
- ratatui (runtime): approved, conditional on the PR 4.1a proof. It is used through its own crossterm re-export, so `crossterm` is never a direct dependency, and with no `event-stream` and no second crossterm. The proof is in the PR body: MSRV 1.96.1, `cargo audit` (the unsound and unmaintained warnings too), a musl build, Windows, the stripped binary size delta and coverage. If any item fails, the approval lapses and a new decision is needed before ratatui merges.
- No table crate: neither candidate does priority-drop, and the table layout in `crates/hekma/src/ui.rs` already has its own width tests (eight of its 14 tests). `console` stays the colour layer.

Precedents: dec-q24d9p (axum 0.8 NFR-8 review), dec-3xba5j (hand-rolled OTLP exporter). Touches PRs 2.1 and 4.1a.
