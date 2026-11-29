+++
id = "dec-5kkgd2"
kind = "decision"
title = "Architecture: Deferred"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Deferred#92243db6"
+++

- **Adapter registry / remote adapter distribution** — v1 is bundled + path-loaded manifests; distribution design waits for real third-party demand (PRD §9.2).
- **Non-OpenAI-compatible metering schemas** — behind `MeteringSource` (AD-7 assumption).
- **OS-keychain secrets backend** — behind `SecretResolver` (AD-10).
- **Per-window budgets (daily/monthly)** — ledger schema already timestamped; evaluator extension only (PRD FR-18 note).
- **Richer Memory Backings** (vector stores, tiered) — behind `MemoryBacking` (AD-11).
- **Sandboxing** — explicit v1 non-goal (PRD §8, NFR-6); revisit only as a versioned initiative.
- **opencode adapter as shipped code** — v1.x per Islam's ruling; the paper conformance mapping (FR-29) lands during contract-freeze work.
- *(Scheduled 2026-09-30 and removed from this list: the Service/IPC transport → AD-20 / Epic 17; reconciliation ingestion → Story 19.5. Epic/story numbers renumbered 2026-10-19 from 15/17.5 — epic numbers 15/16 were consumed on main by the autonomous Fibery-backlog tranches.)*
- **Privilege separation and attested egress** — narrowed 2026-10-30, not superseded: key custody (AD-22) and bypass detection (PRD FR-54) cover the accidental and env-inherited cases; running agents as a separate OS user, which stops a hostile same-user process reading secrets, waits for a Host topology that needs it.
- *(Scheduled 2026-10-30 — control plane:)* **multi-route upstreams** leave this list (reroute, AD-26); **exemplars** leave it (AD-21 v2). Newly deferred: **OTLP protobuf/gRPC receiver** (AD-28), **an external database backend** behind AD-27's port (until a Hub or fleet needs it), **incremental SSE relay** (trigger: mid-stream hold or time-to-first-token), **traces/spans** (until the dated PRD §6 amendme...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
