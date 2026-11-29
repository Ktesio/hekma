+++
id = "int-heqpwk"
kind = "intent"
title = "Migrate Hekma's planning from BMAD to Ktesio Build"
created = "2026-11-29"
tags = ["migration"]
+++

Description: Move Hekma's planning from BMAD to Ktesio Build without losing a spec, story, PRD requirement, architecture note or decision, so every later change starts from ktb records.

Acceptance checks:
ac1: Every BMAD planning document is imported as a record that keeps its source link: the PRD, the epics and their stories, the story and spec files, deferred work, architecture, change proposals and decisions.
ac2: Every acceptance check is held verbatim with its source line: each PRD FR's testable consequences and dated amendment notes, the NFRs and success measures, and each epics.md story's criteria.
ac3: Work the BMAD tracker or a spec file marks done counts as done in Ktesio Build, each claim backed by a check that reads the tracker or the spec's own status.
ac4: BMAD's scaffolding is removed, with nothing tracked still pointing at a removed path, and BMAD's documents stay.
ac5: `ktb check --all` reports no findings and `ktb doctor` reports no conflicting workflow.
