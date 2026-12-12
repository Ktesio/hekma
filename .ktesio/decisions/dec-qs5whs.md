+++
id = "dec-qs5whs"
kind = "decision"
title = "Hekma terminal D7: --json on agent start/register/remove/send first, the bare state word goes one release later"
created = "2026-12-12"
links = ["touches:int-enj9yb"]
paths = ["crates/hekma/src/cli/agent.rs"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

`--json` on `agent start`, `register`, `remove` and `send` ships first. The bare state word that `agent start` prints after its `✓ Started` line is removed one release later, so in 0.13.0 it stays and goes in 0.14.0 with a release-note line. Applies to PR 6.4.

Why: those verbs have no `--json` today, so scripts can only read the human text; they need the document before the text changes.

Supersedes: the engineer's first recommendation (remove the bare word in 0.13.0, in the same release that adds `--json`), which the plan's first part reversed.
