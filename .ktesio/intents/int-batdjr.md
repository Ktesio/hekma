+++
id = "int-batdjr"
kind = "intent"
title = "21: One Control Plane"
created = "2026-11-29"
links = ["depends_on:int-kb7rxd", "depends_on:int-59s0b7", "depends_on:int-eq1004", "depends_on:int-tyfadf", "depends_on:int-mn1je3", "depends_on:int-p6xd0z", "depends_on:int-rbm9yv", "depends_on:int-r2dzsc", "depends_on:int-3gc8tx"]
supersedes = ["int-6tnb2f"]
tags = ["bmad", "epic", "status-in-progress"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-10-30 — opened via correct-course: `sprint-change-proposal-2026-10-30-control-plane-pivot.md`.)** Hekma becomes the control plane for agent workloads: every agent workload is a Run that the same verbs, Control API and telemetry can see and steer. This epic lays the foundations the rest of the horizon stands on — one writer, the Run registry, Policies, one data-path owner — and the operator surfaces on top. Realizes FR-49, FR-50, FR-57, FR-60 and the FR-21 / FR-41 amendments (UJ-4, UJ-5). Batch-epic shape: full ACs are derived at the spec stage. 21.1 and 21.3 are money code (AI-55 two-pass review). **Build order across Epics 19 and 21–25** *(21.9 inserted by the readiness gate, 2026-10-30)*: 21.1 → 21.2 → 21.9 → 21.3 → 21.4 → 21.5 → 21.6 → 22.1 → 23.1 → 19.4 → 22.2 → 22.3 → 23.2 → 23.3 → 23.4 → 21.7 → 21.8 → 22.5 → 24.1 → 22.4 → 24.2 → 24.3 → 24.4 → 24.5 → 25. Story 19.2 may run at any time but lands before 21.3 (Policies order `block`); 19.5 follows 19.4. Decisions behind these stories: `implementation-readiness-2026-10-30.md`.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (51 checks across 9 stories).

Stories:
- int-kb7rxd: Story 21.1: The store writer and Run-scale storage (AD-27, NFR-4)
- int-59s0b7: Story 21.2: Runs as first-class entities (FR-49, FR-43, AD-25)
- int-eq1004: Story 21.3: Policies, the default Policy and the `warn` default (FR-60, FR-21, AD-7, AD-25)
- int-tyfadf: Story 21.4: One data-path owner — the CLI routes through a local Service Host (FR-41, AD-20)
- int-mn1je3: Story 21.5: `hekma ps` and Run listing (FR-50)
- int-p6xd0z: Story 21.6: Selectors on every verb and `hekma budget` (FR-50)
- int-rbm9yv: Story 21.7: `hekma top` (FR-57)
- int-r2dzsc: Story 21.8: Gateway complement — identity headers and recipes (FR-51, PRD §8)
- int-3gc8tx: Story 21.9: Bound labels — `hekma label` (FR-49, FR-60, AD-20, AD-25)

Status: in-progress
Full text: _bmad-output/planning-artifacts/epics.md (line 1387)
