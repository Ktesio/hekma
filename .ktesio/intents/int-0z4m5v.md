+++
id = "int-0z4m5v"
kind = "intent"
title = "2: Configure Any Agent One Way"
created = "2026-11-29"
links = ["depends_on:int-sf5hy4", "depends_on:int-gd0qm6", "depends_on:int-20dmwq", "depends_on:int-beqt2d"]
supersedes = ["int-95rjan"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: One layered TOML configuration model with provenance and safe secrets, for every agent.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (6 checks across 4 stories).

Stories:
- int-sf5hy4: Story 2.1: Set configuration once, with deterministic layers
- int-gd0qm6: Story 2.2: Map unified config to each agent's native mechanism
- int-20dmwq: Story 2.3: Inspect the effective config with per-value provenance
- int-beqt2d: Story 2.4: Keep secrets out of everything

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 409)
