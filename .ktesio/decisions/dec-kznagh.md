+++
id = "dec-kznagh"
kind = "decision"
title = "Hekma terminal D9: human output may change in a minor release; --json and exit codes stay frozen"
created = "2026-12-12"
links = ["touches:int-enj9yb", "touches:dec-769521"]
tags = ["hekma-terminal"]
source = "Islam goal 2026-12-12, go with your recommendations"
ref = "_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md"
+++

Ruled by Islam on 2026-12-12 through his goal "Apply the entire plan, go with your recommendations", which adopts the recommendation of the terminal plan (_bmad-output/planning-artifacts/terminal-experience-2026-12-12.md). Goal intent: int-enj9yb.

Human-readable output may change in a minor release, with a release-note line. `--json` documents and exit codes stay frozen, and so does the stdout/stderr split of docs/commands.md. The tests that guard this: every `--json` command is byte-identical on stdout and unchanged in exit code across `--color`, `NO_COLOR`, `CLICOLOR_FORCE`, `HEKMA_ASCII`, `HEKMA_THEME` and `COLUMNS=40/80/132`, and the only stderr change is the removed usage note.
