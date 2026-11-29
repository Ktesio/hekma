+++
id = "dec-rzj84t"
kind = "decision"
title = "Architecture: Structural Seed"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Structural Seed#e0e0f05a"
+++

```text
ktesio/                          # workspace root (existing repo)
  Cargo.toml                     # [workspace]
  crates/
    ktesio-engine/               # lib; public API = Embedding Interface
      src/domain/                # state machine, ledger, budgets, config resolution (AD-1)
      src/ports/                 # AgentAdapter re-export, MeteringSource, MemoryBacking, StateStore, ProcessBackend, SecretResolver
      src/backends/unix/         # process group + signals (AD-4)
      src/backends/windows/      # job objects (AD-4)
      src/store/                 # SQLite StateStore impl (AD-6)
      src/metering/              # pipeline + shared Metering Proxy (AD-7, AD-26)
      src/runs/                  # Run registry, Policy resolution, snapshot (AD-25)
      src/store/writer.rs        # store writer: batches, pipeline, publish (AD-27)
      src/shim/                  # Shim logic; OS parts in backends (AD-23)
      src/skills/                # skills-provisioning machinery, built fresh (AD-16)
      src/events.rs              # versioned event structs (AD-14)
    ktesio-adapter-api/          # Adapter Contract: traits, CapabilityDeclaration, manifest schema (AD-3)
    ktesio-adapters-hermes/      # native reference adapter (FR-28)
    ktesio-conformance/          # TCK + mock adapter (FR-27; SM-1 interim basis)
    kt/                          # bin (`hekma`); blocking facade consumer; Control API client when a host runs (AD-20)
    hekma-host/                  # Service Host: Control API, OTLP exporter + receiver (AD-20, AD-21, AD-28)
  _bmad-output/                  # planning artifacts (gitignored)
```

```mermaid
graph LR
    subgraph operator
        OP[Operator terminal]
    end
    subgraph host
        HP[Host platform]
    end
    OP --> KT...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
