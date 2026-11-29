+++
id = "dec-m0twk2"
kind = "decision"
title = "Architecture: Amendments (2026-10-30) — ratified with sprint-change-proposal-2026-10-30-control-plane-piv..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/Amendments (2026-10-30) — ratified w...#b3fd73d8"
+++

```mermaid
graph LR
    subgraph clients [agent workloads]
        SUP[supervised agent]
        FW[framework flow · wire / announced]
        OBS[client sending only OTLP · observed]
    end
    subgraph node [one machine]
        subgraph sh [hekma serve · engine-owning process]
            PX[Metering Proxy · off-lock]
            CORE[engine core: Run registry · Policy resolution · ledger · supervisor]
            SNAP[(published snapshot)]
            W[store writer]
            API[Control API · OTLP exporter]
        end
        SH1[Shim] --> SUP
        DB[(state.db)]
        CS[(calls store)]
    end
    SUP -- model calls --> PX
    FW -- model calls + Run Key --> PX
    OBS -- OTLP --> API
    PX -- reads --> SNAP
    W -- publishes --> SNAP
    PX -- per-call records --> W
    W --> DB
    W --> CS
    CORE <-->|socket / named pipe| SH1
    API --> CORE
    PX -- custodied key --> PROV[model provider]
```

- **AD-4 (2026-10-30):** supervised processes run under Shims (AD-23); the OS backends run inside the Shim. Recorded drift, owned by the Shim stories: Windows "graceful" stop is a wait with no graceful request, and an adopted Windows process is stopped by `TerminateProcess` without its job (descendants survive); attached Windows agents die with the engine through kill-on-close while Unix agents survive — the Shim makes both OSes survive.
- **AD-5 (2026-10-30):** the record is committed before the Shim launches the child (the code commits after exec plus a 300 ms watch today — an orphan window this closes). Without Handoff Mode, an orphan found after a crash is cleaned up and its Run ended with the cause (PRD FR-55, NFR-9); with it, the Shim is reattached.
- **AD-6 (2026-10-30):** extended by AD-27, whose store writer batches usage (bounded a...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
