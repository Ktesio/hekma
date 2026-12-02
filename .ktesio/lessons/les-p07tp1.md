+++
id = "les-p07tp1"
kind = "lesson"
title = "A stacked story that adds a field to a shared view type fixes every fixture literal in that commit"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/**", "crates/hekma-engine/src/domain/runs/**"]
tags = ["fixtures", "stacked-prs"]
source = "_bmad-output/implementation-artifacts/epic-22-retro-2026-12-01.md"
+++

What went wrong: 22-x stories each added a field (custody, bypass, public_url) to a shared Run view; the next merge-down broke another story's run view or Discovery fixture, costing separate fix commits on 2026-11-18.
Do instead: before pushing, grep the tests for the type's struct literal and update every fixture in the same commit as the field.
Example: af325dc9 and 0f170d8a.
