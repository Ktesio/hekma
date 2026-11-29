+++
id = "int-c4w11e"
kind = "intent"
title = "14: ACP Backend Support"
created = "2026-11-29"
links = ["depends_on:int-ww7sg7", "depends_on:int-d9basy", "depends_on:int-pq20x3", "depends_on:int-09071y", "depends_on:int-25a5g0", "depends_on:int-vmkwck"]
supersedes = ["int-hfzz18"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-09-19 — opened via correct-course from Islam's directive; Sprint Change Proposal: `sprint-change-proposal-2026-09-19-acp.md`, APPROVED with decisions D1–D6.)** Any agent speaking the Agent Client Protocol (ACP, Zed's JSON-RPC-over-stdio standard, v1) becomes a Hekma backend through a new builtin `acp` kind — minimal integration friction, no per-agent adapter authoring. Serves SM-1 (cross-agent operability) and SM-5 (adapter effort ~zero for ACP-capable agents); adds FR-40 to the PRD. The frozen adapter contract v1 is NOT engaged (builtin kinds don't negotiate — epic-6 retro B3 precedent). All paths post-rename (`crates/hekma-*`). Batch-epic shape (10–13 precedent).

Its stories are child intents this one depends on, with their acceptance checks held verbatim (7 checks across 6 stories).

Stories:
- int-ww7sg7: Story 14.1: ACP transport core — the builtin `acp` kind (D1, D3, D6)
- int-d9basy: Story 14.2: Sessions across lifetimes (D4)
- int-pq20x3: Story 14.3: ACP usage acquisition — tiered, honest (D2, AMENDED: metering is critical)
- int-09071y: Story 14.6: Cached tokens across the metering pipeline (D8, ACP-independent — FOUNDATION)
- int-25a5g0: Story 14.5: Hermes-kind deprecation path (D7 — Islam's amendment, Hermes speaks ACP)
- int-vmkwck: Story 14.4: Verification & docs

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1097)
