+++
id = "dec-jpc3tj"
kind = "decision"
title = "Architecture: Design Paradigm"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Design Paradigm#6498240d"
+++

**Hexagonal (ports & adapters) around a supervised-process core.** The engine core is pure domain — lifecycle state machine, Usage Ledger, budget evaluation, config resolution — and knows nothing about any specific Agent, OS, or frontend. All variability enters through ports:

- **Downward port:** `AgentAdapter` (the Adapter Contract) — how Agents plug in.
- **Upward port:** the Embedding Interface — the `ktesio-engine` crate's public API; `kt` and Hosts are peer consumers of it.
- **Side ports:** `MeteringSource`, `MemoryBacking`, `StateStore`, `ProcessBackend` (per-OS), `SecretResolver`.

*(Amended 2026-10-30 — control-plane pivot.)* The core now governs **Runs** (PRD Glossary), not only the processes it starts: a Run at any Control Depth (`observed` < `wire` < `announced` < `supervised`) has one identity, one ledger and one Policy resolution, all in the domain core (AD-25). Two runtime parts sit beside it and never take its locks: the **Metering Proxy**, the shared data path every `wire` and deeper Run's model calls cross (AD-26), and one **Shim** per supervised process, which keeps that process alive across Service Host restarts (AD-23). The core publishes what the data path needs as an immutable snapshot; the data path sends back per-call records. Crate and type names below still read `ktesio-*` from the original authoring; the code says `hekma-*` (full rename is separate housekeeping).

Layer ↔ code mapping: core = `ktesio-engine::domain`, ports = `ktesio-engine::ports` + `ktesio-adapter-api`, adapters/frontends = `ktesio-adapters-*`, `ktesio-engine::backends::{unix,windows}`, `kt`.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
