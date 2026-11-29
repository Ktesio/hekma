+++
id = "dec-scb1mj"
kind = "decision"
title = "Architecture: AD-4 — Per-OS process control via ProcessBackend; capabilities are (capability × OS)"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-4 — Per-OS process control via Pr...#cdeb808a"
+++

- **Binds:** FR-5..9, NFR-1, NFR-2
- **Prevents:** Unix-shaped supervision silently lying on Windows (especially pause).
- **Rule:** all process operations go through the `ProcessBackend` port. Unix backend: spawn into a dedicated process group; stop = SIGTERM → SIGKILL after the graceful window (default 30s, per-instance configurable); pause via SIGSTOP/SIGCONT only when the adapter declares `pause: guaranteed-via-signal`. Windows backend: one Job Object per Agent Instance; stop = graceful request → `TerminateJobObject`; pause is adapter-cooperative only. Capability Declarations are keyed per OS; the engine surfaces the *effective* (current-OS) declaration everywhere capabilities are shown.
- **Projection clause (post-impl refinement from 1-3 review F3, ratified by Islam 2026-07-04):** the persisted adapter snapshot in the Agent Home stores the **full** per-OS Capability Declaration, NOT a register-time single-OS projection. The effective (current-OS) declaration is projected onto the **running** OS at READ time (`effective_capabilities` / `kt agent show`), not frozen to the registering OS. This keeps the state directory portable — a home registered on one OS projects correctly when later read on another.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
