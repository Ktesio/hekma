+++
id = "dec-avf61e"
kind = "decision"
title = "Architecture: AD-1 — Hexagonal core; domain logic lives only in the engine core"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-1 — Hexagonal core; domain logic ...#c2185306"
+++

- **Binds:** all
- **Prevents:** business rules (budget math, state transitions, config precedence) duplicating or diverging across CLI, adapters, or OS backends — the failure that breaks SM-1's "identical controls."
- **Rule:** `ktesio-engine::domain` has no dependency on any adapter crate, OS-conditional code, or terminal/UX crate. Anything agent-, OS-, or frontend-specific enters through a port trait.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
