+++
id = "dec-295sfr"
kind = "decision"
title = "Architecture: AD-12 — Interaction and log capture are engine-owned"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-12 — Interaction and log capture ...#9e4fbd03"
+++

- **Binds:** FR-24..26, NFR-5
- **Prevents:** per-adapter log formats and lost output while detached.
- **Rule:** the adapter trait exposes an `InteractionChannel` (manifest kind default: stdin pipe in, stdout/stderr capture out; hermes maps to its native channel). The engine captures agent stdout/stderr into per-instance rotated files (10MB × 3), every line timestamped and attributed (`agent-out` | `agent-err` | `engine`). stdout of `kt` is command output; diagnostics go to stderr (ADOPTED).
- **Amended 2026-09-30:** see *Amendments (2026-09-30)* after AD-20.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
