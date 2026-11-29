+++
id = "dec-kxd2v5"
kind = "decision"
title = "Architecture: AD-24 — Nodes and Hub"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-24 — Nodes and Hub#6c8f9d37"
+++

- **Binds:** FR-58, AD-20, AD-21.
- **Prevents:** Epic 25 work starting without a stable decision number, or a Hub reusing the outbox's single ack cursor.
- **Rule:** reserved — nothing is decided beyond PRD FR-58's consequences and the Node credential class in AD-20's matrix; no story may build Hub behaviour until this AD is drafted. Inputs it must settle: rollup endpoint and cursor, Hub merge, Hub-routed verbs with Selectors, per-Node auth, partition behaviour.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
