+++
id = "dec-8s234s"
kind = "decision"
title = "Architecture: AD-11 — MemoryBacking port with two v1 impls"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-11 — MemoryBacking port with two ...#85215acd"
+++

- **Binds:** FR-15..17
- **Prevents:** memory wiring becoming per-agent bespoke glue.
- **Rule:** `filesystem` (engine-managed directory inside the Agent Home; survives restarts byte-identically) and `native` (delegation marker; engine guarantees only Agent Home persistence). Attach/detach permitted only while the Agent Instance is not `running`. The backing descriptor is handed to the adapter at start; richer backings are Deferred behind this port.
- **Delivery clause (Story 5-1 ruling — architect 2026-07-30, decision delegated by Islam):** "handed to the adapter at start" is realized through the AD-9 config seam, NOT through the Adapter Contract: the engine injects the managed path at a reserved engine-namespace unified-config key as an **invocation-override** layer at every start, and the adapter's existing declared `[config]` mapping delivers it into the agent's native mechanism. No `ktesio-adapter-api` change, no `CONTRACT_VERSION` bump, no `SpawnSpec`/`StartLaunch` field — the engine never mints a contract token outside the contract crate. Consequence, binding on every statement of memory guarantees (FR-17/NFR-7): delivery is **offered, not imposed**, and the three levels are never collapsed — (1) *guaranteed*: the managed directory exists inside the Agent Home, survives stop/start and engine restarts byte-identically, and travels with the home; (2) *offered*: the path is injected at the reserved key at every start; (3) *delegated*: whether the agent receives it (the adapter must declare a mapping for that key — an unmapped key is a silent no-op, story 2-2 Decision 6) and what the agent writes there. Because (3) is the adapter's choice, the engine MUST report which side of it an instance is on: a start with a `filesystem` backing attached and no declare...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
