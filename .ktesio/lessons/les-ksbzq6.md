+++
id = "les-ksbzq6"
kind = "lesson"
title = "Before a CLI story merges, run its documented examples and one malformed input per flag against the built binary"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/**", "docs/commands.md"]
tags = ["cli", "verification"]
source = "_bmad-output/implementation-artifacts/epic-19-retro-2026-12-01.md"
+++

What went wrong: after 19-4 merged, #497 fixed three hekma calls defects: the table cut ids and start times, from/to refused any numeric offset, and a bad token_id listed nothing instead of being refused. The tests covered the UTC Z happy path only.
Do instead: keep a probe list in the spec (an offset timestamp, a wrong-length id, an empty store, piping to head) and run it with the docs examples on the release binary before the PR leaves draft.
Example: 2026-11-13T09:00:00+01:00 must list the same page as its UTC form; ledger AI-80.
