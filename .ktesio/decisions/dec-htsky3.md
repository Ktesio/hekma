+++
id = "dec-htsky3"
kind = "decision"
title = "Architecture: AD-8 — Estimate honesty is type-enforced"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-8 — Estimate honesty is type-enfo...#1c582524"
+++

- **Binds:** FR-23, SM-C3
- **Prevents:** an unlabeled dollar figure ever reaching a human or a Host.
- **Rule:** exactly one rendering module owns currency formatting; its input type requires an `EstimateLabel` (`estimated` | `reconciled`). No other module formats currency (review + grep-lint enforced).
- **Amended 2026-09-30:** see *Amendments (2026-09-30)* after AD-20.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
