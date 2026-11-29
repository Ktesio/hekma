+++
id = "dec-tmyys4"
kind = "decision"
title = "Architecture: AD-5 — Write-ahead spawn records; orphan adoption on start"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-5 — Write-ahead spawn records; or...#4e3621ca"
+++

- **Binds:** FR-9, FR-10, NFR-1
- **Prevents:** orphan agent processes after an engine crash, and PID-reuse false adoption.
- **Rule:** before exec completes, persist {instance id, PID, process start-time fingerprint}. On engine start, reconcile every record against live processes: fingerprint match → adopt supervision; no match → mark `failed` with last-known cause. No spawn without its record committed first.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
