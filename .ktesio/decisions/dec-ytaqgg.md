+++
id = "dec-ytaqgg"
kind = "decision"
title = "Architecture: AD-6 — SQLite is the one state store; Agent Homes hold bulky artifacts"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-6 — SQLite is the one state store...#2c36a379"
+++

- **Binds:** FR-10, FR-18..22, NFR-4
- **Prevents:** concurrent `kt`/embedded-host access corrupting JSON state files; ledger data loss on crash.
- **Rule:** all registry, lifecycle, budget, and Usage Ledger state lives in one SQLite database (rusqlite, bundled SQLite, WAL, `synchronous=NORMAL`) under the engine state dir. Usage Ledger = append-only `usage_events` + rollup aggregates; one transaction per usage event (durability loss bound ≤1s, superseding the PRD's ≤5s placeholder). Logs, memory dirs, Skill Sets, and effective-config snapshots are files inside the Agent Home — never blobs in the DB.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
