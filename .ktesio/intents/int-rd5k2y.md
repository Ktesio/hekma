+++
id = "int-rd5k2y"
kind = "intent"
title = "24: Operability at Scale"
created = "2026-11-29"
links = ["depends_on:int-j4tews", "depends_on:int-0y580c", "depends_on:int-p4d8hf", "depends_on:int-58etsg", "depends_on:int-rg1tyf"]
supersedes = ["int-gqrkgz"]
tags = ["bmad", "epic", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-10-30 — opened via correct-course.)** Hekma is never the reason prod stops: agents survive Service Host restarts, upgrades and crashes, and every surface holds at a million Runs. Realizes FR-55, FR-59, NFR-9 and the NFR-4 amendment.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (20 checks across 5 stories).

Stories:
- int-j4tews: Story 24.1: One Shim per supervised process (AD-23)
- int-0y580c: Story 24.2: Handoff Mode and in-place upgrades (FR-55, FR-41, AD-20, AD-23, AD-26)
- int-p4d8hf: Story 24.3: Crash recovery and registry completeness (FR-55, NFR-1, NFR-9)
- int-58etsg: Story 24.4: Scale substrate and the Run-scale benchmark (NFR-4, AD-18, AD-25, AD-27)
- int-rg1tyf: Story 24.5: `otlp-metrics v2` (FR-59, AD-21)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1618)
