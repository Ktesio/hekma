+++
id = "int-58sgje"
kind = "intent"
title = "12: Durable Detach & the Production-Usable Observed Channel"
created = "2026-11-29"
links = ["depends_on:int-7vnyk0", "depends_on:int-j9kddp", "depends_on:int-jppj0j", "depends_on:int-fb92ze"]
supersedes = ["int-37qmdt"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-09-15 — OPENED by Islam's ratification, "recommended across the board", of `ai-20-ai-47-product-calls-2026-09-15.md`.)** AI-20 and AI-47 — the two product calls epic-11's §6 gated — decided: detach via the adoption path (option b), streaming usage parse lands before the rustls TLS upstream, provider schemas defer behind a parse seam, and the stranded observed-drain defer (epic-11 retro F3) folds in as 12-4. Execution order: 12-1 (independent, highest user-facing value) → 12-2 → 12-3 → 12-4.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (4 checks across 4 stories).

Stories:
- int-7vnyk0: Story 12.1: Detached start survives the CLI exit (AI-20, ratified option b)
- int-j9kddp: Story 12.2: Streaming usage parse (AI-47b)
- int-jppj0j: Story 12.3: HTTPS upstream via vendored rustls+ring (AI-47a)
- int-fb92ze: Story 12.4: Observed-drain durability (retro F3 fold)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1013)
