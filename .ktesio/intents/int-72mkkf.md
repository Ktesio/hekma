+++
id = "int-72mkkf"
kind = "intent"
title = "10: Consolidate & Harden the Embedding Surface"
created = "2026-11-29"
links = ["depends_on:int-430q7b", "depends_on:int-jgysc3", "depends_on:int-gctn9q"]
supersedes = ["int-epz1ee"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: The post-release hardening pass: pay down the deferrals the epic-7 suites accumulated, give hosts a first-class diagnostic surface, and turn the event bus's documented crash-window limitation into a one-call remedy. Opened 2026-09-10 by sprint change proposal (sprint-change-proposal-2026-09-10.md, Islam-approved).

Its stories are child intents this one depends on, with their acceptance checks held verbatim (3 checks across 3 stories).

Stories:
- int-430q7b: Story 10.1: One test-support home for the embedding suites
- int-jgysc3: Story 10.2: Host-provided diagnostic sink
- int-gctn9q: Story 10.3: Event-bus resync helper + ratified subscriber-active budget

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 956)
