+++
id = "dec-24fx28"
kind = "decision"
title = "Architecture: Invariants & Rules"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules#415bc25d"
+++

```mermaid
graph TD
    KT[kt CLI bin] -->|public API only| ENG[ktesio-engine lib]
    HOST[Host embedding] -->|public API only| ENG
    HERMES[ktesio-adapters-hermes] --> API[ktesio-adapter-api]
    MOCK[ktesio-conformance mock + TCK] --> API
    MANIFEST[manifest adapters adapter.toml] -.declarative, loaded by.-> ENG
    ENG --> API
    KT -.types only.-> API
    subgraph forbidden
        direction LR
        X1[engine → kt]:::bad
        X2[engine → any concrete adapter]:::bad
        X3[adapter → engine internals]:::bad
    end
    classDef bad stroke:#f66,stroke-dasharray: 3 3;
```

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
