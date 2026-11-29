+++
id = "dec-0k3jeg"
kind = "decision"
title = "Architecture: AD-13 — Async-first engine on tokio; blocking facade for sync callers"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-13 — Async-first engine on tokio;...#9d26984d"
+++

- **Binds:** all engine internals; FR-33, FR-34
- **Prevents:** hand-rolled cross-platform thread supervision (higher risk than the dependency) and a Host-hostile blocking API.
- **Rule:** engine internals run on tokio (multi-thread). The Embedding Interface exposes async methods plus a thin `blocking()` facade; `kt` uses the facade. No engine API may require a TTY or prompt (FR-34) — interactivity lives in `kt` only.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
