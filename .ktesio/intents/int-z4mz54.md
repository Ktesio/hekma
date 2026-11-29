+++
id = "int-z4mz54"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — Cross-cutting non-functional requirements"
created = "2026-11-29"
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: **NFR-1 Resilience.** An Agent crashing never crashes the Engine or `kt`; after its own crash, on next start the Engine adopts orphaned Agent processes, reattaching to them when Handoff Mode is on (FR-55), and cleans them up only when Handoff Mode is off (NFR-9). Partial failures across the Fleet degrade gracefully with per-instance reasons and remediations (durable gate). (line 680)
ac2: **NFR-2 Cross-platform parity.** Every FR behaves equivalently on Linux, macOS, and Windows. Where an OS lacks a primitive (e.g. POSIX signal semantics on Windows), the Engine provides the closest equivalent and the difference is documented, not silent. Process-control strategy per OS is an architecture deliverable (addendum). (line 681)
ac3: **NFR-3 Test coverage ≥ 95%** on `src/`, enforced in CI (`cargo tarpaulin --fail-under 95`) — carried gate, non-negotiable. (line 682)
ac4: **NFR-4 Performance budgets.** Read commands (Fleet listing, status, usage) complete in <1s on a 25-instance Fleet; Engine supervision overhead per running Agent Instance ≤ 2% CPU steady-state and ≤ 50MB RSS. `[ASSUMPTION: all three numbers are placeholders for architecture to validate.]` *(Amended 2026-10-30.)* Run-scale budgets replace the 25-instance placeholder after the Epic 24 benchmark: read paths are paginated and indexed, and targets are measured at 10k, 100k and 1M Runs, against a design target of 10M Runs per Hub. Until then the placeholders are: the first page of `hekma ps` (and its Control API equivalent) in <1s at 1M Runs, and the Metering Proxy adding ≤10ms p99 to a model call. `[ASSUMPTION: 10M design target and both placeholder numbers.]` (line 683)
ac5: **NFR-9 No unrequested stops.** *(Added 2026-10-30.)* Hekma stops, pauses or blocks a Run only on an explicit verb; a non-`warn` Breach Action or Scent-Check `enforce` configured at any layer (including the FR-21 upgrade write and FR-60 Policies); a failed start, or an Adapter-declared Readiness or Liveness Probe failure, handled under the Restart Policy (FR-5, FR-42); a Service Host shutdown while Handoff Mode is off (FR-41); or, with Handoff Mode off, the Engine's cleanup of orphaned processes after its own crash (NFR-1). A Run's duration and Anomalies never stop a Run. (line 684)
ac6: **NFR-5 Observability.** Engine and per-Agent-Instance logs are structured, timestamped, attributed, and rotation-bounded; stdout is for command output, stderr for diagnostics (carried constitution rule). (line 685)
ac7: **NFR-6 Security & privacy.** Secrets per FR-14; Agent Home isolation per FR-2 is process/filesystem-level, **not** a security sandbox — the boundary is stated in docs. `[NOTE FOR PM: if sandboxing ever becomes a promise, it is a v2+ initiative with real security review; v1 must not imply it.]` (line 686)
ac8: **NFR-7 Documentation currency.** Docs and README update in the same change as behavior (carried gate); the Adapter Contract and Embedding Interface docs version with the code. (line 687)
ac9: **NFR-8 Runtime & dependency policy.** Rust 2021+ single binary for `kt`; Engine as a Rust library crate; dependency additions follow the existing lean policy (clap/miette/indicatif/serde baseline). `[ASSUMPTION: no new heavyweight runtime deps without architecture sign-off.]` (line 688)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
