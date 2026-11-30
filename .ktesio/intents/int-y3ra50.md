+++
id = "int-y3ra50"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: 5. Cross-Cutting NFRs"
created = "2026-11-29"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@5. Cross-Cutting NFRs/#b16fc74b"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac1: NFR-1 Resilience. An Agent crashing never crashes the Engine or kt; after its own crash, on next start the Engine adopts orphaned Agent processes, reattaching to them when Handoff Mode is on (FR-55), and cleans them up only when Handoff ... (line 680)
ac2: NFR-2 Cross-platform parity. Every FR behaves equivalently on Linux, macOS, and Windows. Where an OS lacks a primitive (e.g. POSIX signal semantics on Windows), the Engine provides the closest equivalent and the difference is documented,... (line 681)
ac3: NFR-3 Test coverage ≥ 95% on src/, enforced in CI (cargo tarpaulin --fail-under 95) — carried gate, non-negotiable.
ac4: NFR-4 Performance budgets. Read commands (Fleet listing, status, usage) complete in <1s on a 25-instance Fleet; Engine supervision overhead per running Agent Instance ≤ 2% CPU steady-state and ≤ 50MB RSS. [ASSUMPTION: all three numbe... (line 683)
ac5: NFR-9 No unrequested stops. *(Added 2026-10-30.)* Hekma stops, pauses or blocks a Run only on an explicit verb; a non-warn Breach Action or Scent-Check enforce configured at any layer (including the FR-21 upgrade write and FR-60 Policies... (line 684)
ac6: NFR-5 Observability. Engine and per-Agent-Instance logs are structured, timestamped, attributed, and rotation-bounded; stdout is for command output, stderr for diagnostics (carried constitution rule).
ac7: NFR-6 Security & privacy. Secrets per FR-14; Agent Home isolation per FR-2 is process/filesystem-level, not a security sandbox — the boundary is stated in docs. [NOTE FOR PM: if sandboxing ever becomes a promise, it is a v2+ initiative... (line 686)
ac8: NFR-7 Documentation currency. Docs and README update in the same change as behavior (carried gate); the Adapter Contract and Embedding Interface docs version with the code.
ac9: NFR-8 Runtime & dependency policy. Rust 2021+ single binary for kt; Engine as a Rust library crate; dependency additions follow the existing lean policy (clap/miette/indicatif/serde baseline). [ASSUMPTION: no new heavyweight runtime deps... (line 688)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 680)
