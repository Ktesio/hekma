+++
id = "dec-sxbq32"
kind = "decision"
title = "Architecture: Capability → Architecture Map"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Capability → Architecture Map#41f8c09a"
+++

| Capability / Area | Lives in | Governed by |
| --- | --- | --- |
| Registration & Fleet (FR-1..4) | engine `domain` + `store` | AD-1, AD-6, AD-15 |
| Lifecycle (FR-5..10) | `domain` state machine + `backends` | AD-4, AD-5, AD-15 |
| Config & secrets (FR-11..14) | `domain::config` + `SecretResolver` | AD-9, AD-10 |
| Memory wiring (FR-15..17) | `ports::MemoryBacking` + impls | AD-11 |
| Token/cost governance (FR-18..23) | `metering` + `domain::budgets` + `store` | AD-6, AD-7, AD-8 |
| Interaction & logs (FR-24..26) | adapter `InteractionChannel` + engine capture | AD-12, AD-14 |
| Adapter Contract (FR-27..30) | `ktesio-adapter-api` + `ktesio-conformance` | AD-2, AD-3 |
| Embedding (FR-31..34) | `ktesio-engine` public API | AD-2, AD-13, AD-14 |
| Skills provisioning (FR-35..36) | `engine::skills` (built fresh) | AD-16 |
| Migration/deprecation (FR-37..39) | Epic 9 release-boundary removal + docs (no kt shims) | AD-16 (corrected), Epic 9, PRD §7 |
| Cross-platform parity (NFR-2) | `backends` only | AD-4, conventions |
| Engine concurrency / lock model | `engine::EngineInner` (two coarse mutexes), Run registry, store writer | AD-17, AD-18, AD-25, AD-27 |
| Coverage/docs gates (NFR-3/7) | CI | ADOPTED constraints |
| Runs, labels, Policies (FR-49, FR-50, FR-60) | engine core Run registry + `domain::policy` + state.db | AD-25, AD-27 |
| Discovery, announce, Leases (FR-51, FR-52) | Metering Proxy + Control API announce routes | AD-20, AD-25, AD-26 |
| Run Keys, custody, scent (FR-53) | credential resolver + proxy + `SecretResolver` engine-held class | AD-20, AD-22, AD-26 |
| Bypass detection (FR-54) | Shim, per OS in `backends/` | AD-23 |
| Inbound OTLP, `observed` Runs (FR-51, FR-52) | host OTLP receiver | AD-28 |
| Wire hold / reroute / reject (FR-43, FR-56) | Metering...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
