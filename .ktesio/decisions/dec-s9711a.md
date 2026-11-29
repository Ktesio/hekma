+++
id = "dec-s9711a"
kind = "decision"
title = "Architecture: AD-14 — One event schema, two consumers"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-14 — One event schema, two consumers#7d0437b9"
+++

- **Binds:** FR-8, FR-9, FR-21, FR-26, FR-33
- **Prevents:** the CLI's `--json` and the Host event stream drifting into two dialects.
- **Rule:** engine events (state transitions, crash/restart, usage updates, breaches) are versioned serde structs published over the subscription API; `kt --json` serializes the same structs. Schema changes follow the Embedding Interface semver rules (AD-2).
- **Amended 2026-09-30:** see *Amendments (2026-09-30)* after AD-20.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
