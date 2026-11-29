+++
id = "dec-atzsv7"
kind = "decision"
title = "Architecture: AD-3 — Two adapter kinds, one trait"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-3 — Two adapter kinds, one trait#a7fe559e"
+++

- **Binds:** FR-1, FR-27..30, §4.7
- **Prevents:** a second, incompatible extension mechanism emerging (dylibs, embedded scripting) and per-agent one-off integration code inside the engine.
- **Rule:** every Agent integrates as an `AgentAdapter` implementation of exactly one kind: **native** (Rust impl compiled into the workspace: `hermes`, conformance `mock`) or **manifest** (a directory with `adapter.toml` declaring lifecycle exec/args/env templates, capability declaration, metering-source config, interaction wiring — loadable by path at registration). No dynamic library loading. The generic manifest executor lives in the engine; manifests carry no code. The manifest schema is itself part of the Adapter Contract: its types and validation are defined only in `ktesio-adapter-api` and versioned under the same contract semver — the engine executor consumes that crate's parsed form and never defines its own schema.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
