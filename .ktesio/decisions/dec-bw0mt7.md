+++
id = "dec-bw0mt7"
kind = "decision"
title = "Architecture: Engine modules"
created = "2026-11-29"
tags = ["bmad"]
source = "docs/architecture.md@Workspace Layout/Engine modules#10b1af41"
+++

The engine follows a hexagonal layout (domain core + ports + backing implementations). Registration and the agent lifecycle (start/stop) are live:

```text
crates/hekma-engine/src/
├── lib.rs      # re-exports the public API (the Embedding Interface)
├── engine.rs   # the async Engine handle + its blocking() facade (owns the tokio runtime + the supervisor)
├── acp/        # the ACP v1 client transport (AD-19): ndJSON/JSON-RPC codec, the handshake client, session-update routing, the connection state machine
├── adapter/    # adapter resolution: native builtins + manifest loader/validator; also resolves the start launch (exec/args/env)
├── domain/     # core: LifecycleState, the transition table + events, AgentInstance, the Registry service, the Supervisor
├── ports/      # hexagonal ports: StateStore + ProcessBackend traits (+ SpawnSpec/StopOutcome/ProcessStatus/errors)
├── backends/   # the ONLY OS-conditional code: unix/ (process groups + signals) and windows/ (Job Objects), selected per OS
├── store/      # SQLite StateStore implementation + schema/migrations (internal)
├── paths.rs    # engine-only path authority (state dir + Agent Home), resolved cross-platform
└── time.rs     # RFC 3339 UTC timestamp formatting
```

> **Isolation honesty.** Agent Home organizes and isolates an agent's files.
> It is not a security sandbox: supervised agents run as normal processes with
> your user's permissions.

The engine is the sole path authority: it computes the state-directory location and each Agent Home layout; `hekma` receives paths from the API and never constructs them. All registry and lifecycle state lives in one SQLite database (WAL journaling, `synchronous=NORMAL`, foreign keys on) under the engine state ...

Full text: docs/architecture.md
