+++
id = "dec-aff5hz"
kind = "decision"
title = "Architecture: AD-9 — Layered TOML config with persisted provenance"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-9 — Layered TOML config with pers...#0a5238a9"
+++

- **Binds:** FR-11..13
- **Prevents:** per-agent config dialects and unanswerable "what actually applied?" debugging.
- **Rule:** TOML at every layer; precedence engine-defaults < adapter (kind) defaults < Agent Home instance config < invocation overrides. Start resolves to an `EffectiveConfig` snapshot persisted in the Agent Home, every value tagged with its source layer. Unknown keys are rejected except under the pass-through namespace `agent.*`, delivered verbatim and rendered as unvalidated.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
