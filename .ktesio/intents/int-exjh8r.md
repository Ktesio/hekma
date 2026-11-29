+++
id = "int-exjh8r"
kind = "intent"
title = "13: Engine Correctness & the Supervisor Module Boundary"
created = "2026-11-29"
links = ["depends_on:int-gsn7cv", "depends_on:int-2xe0mp", "depends_on:int-b7tvn6"]
supersedes = ["int-pmta8z"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-09-19 — opened to close the two HIGH retro defects and the twice-carried split study.** Story 13.1 closes epic-5 retro A1 (the `memory.dir` strip gap on the invocation-override path — the one real correctness finding of the epic-5 retro); story 13.2 closes epic-6 retro B1 (the legacy start fallback re-reads `adapter.toml` without renegotiating, bypassing the 6-6 load gate); story 13.3 is the supervisor module-boundary study carried since epic-11 (F-agg2) and named in AD-18's carried debt — its spec-stage deliverable is a bounded-options boundary proposal; implementation of the chosen boundary is ratification-gated per AI-58. All paths post-rename (`crates/hekma-engine`).)

Its stories are child intents this one depends on, with their acceptance checks held verbatim (3 checks across 3 stories).

Stories:
- int-gsn7cv: Story 13.1: Close the memory.dir strip gap on the invocation-override path (epic-5 retro A1)
- int-2xe0mp: Story 13.2: Renegotiate the contract on the legacy start fallback (epic-6 retro B1)
- int-b7tvn6: Story 13.3: Supervisor module boundary — the split study (epic-11 F-agg2, AD-18 carried debt)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1047)
