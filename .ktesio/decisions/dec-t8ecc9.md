+++
id = "dec-t8ecc9"
kind = "decision"
title = "Hekma terminal D10: miette diagnostic codes are a stable public surface listed in docs/output.md"
created = "2026-12-12"
links = ["touches:int-enj9yb"]
paths = ["docs/output.md"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

miette diagnostic codes (for example `hekma::agent::not_found`) are shown to users, in the `error`, `why`, `fix`, `code · exit N` block, and are a stable public surface. They are listed in docs/output.md, which the PR that renders them (6.1) creates; renaming or removing a code after that needs a release-note line. The unused miette `fancy` feature is dropped in the same PR, with the boundary tree checked before and after.
