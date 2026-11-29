+++
id = "dec-nv5hys"
kind = "decision"
title = "Architecture: Amendments (2026-10-23) — ratified with sprint-change-proposal-2026-10-23-adoptability.md (..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/Amendments (2026-10-23) — ratified w...#dd541b44"
+++

- **AD-20 (2026-10-23):** the Service Host may also run a read-only OTLP metrics exporter beside
  the Control API (AD-21): same boundary — engine public API + bus subscription only — no engine
  change, no new crate, and it must never block supervision.
- **AD-14 (2026-10-23, clarifying only):** AD-21's OTLP exporter is a third *consumer* of the same
  one event schema (a bus subscriber), not an export view and not an outbox consumer; the outbox
  remains the only durable/acknowledged export surface.
- **AD-8 (2026-10-23):** the estimate label survives into telemetry — any currency-bearing metric
  carries `estimate_state` (`estimated`|`reconciled`); a reconciled figure is a new series, never
  a replacement (AD-21).

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
