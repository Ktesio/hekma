+++
id = "int-d0rts5"
kind = "intent"
title = "17: Service Host"
created = "2026-11-29"
links = ["depends_on:int-fvq9g4", "depends_on:int-hyn6z2", "depends_on:int-hrprxm", "depends_on:int-rg006a", "depends_on:int-nc9tf5"]
supersedes = ["int-a26zyp"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-09-30 — opened via correct-course: `sprint-change-proposal-2026-09-30-hosted-platform-readiness.md`.)** The first production Host — a hosted container platform, the UJ-3 archetype — needs supervision that outlives a command and a local surface to drive it. AI-20 deferred exactly this "as a deliberate future epic when embedder demand … materializes"; PRD §13 Q6 asked for its delivery path. Realizes FR-41. Batch-epic shape (the 10–14 precedent): full ACs are derived at the spec stage.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (17 checks across 5 stories).

Stories:
- int-fvq9g4: Story 17.1: Host-mode spec — the shim crate and the lock model (D1, D2; spec stage, AI-58)
- int-hyn6z2: Story 17.2: `hekma serve` — the long-running host
- int-hrprxm: Story 17.3: Control API v0 (D3)
- int-rg006a: Story 17.4: Export for ephemeral hosts — the outbox and log capture modes
- int-nc9tf5: Story 17.5: Static Linux release and the container recipe

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1174)
