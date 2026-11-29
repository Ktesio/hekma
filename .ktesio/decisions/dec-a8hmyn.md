+++
id = "dec-a8hmyn"
kind = "decision"
title = "Architecture: Workspace Layout"
created = "2026-11-29"
tags = ["bmad"]
source = "docs/architecture.md@Workspace Layout#ce909cbd"
+++

```text
crates/
├── hekma/                     # package "hekma" — the shipping hekma CLI (all current behavior)
├── hekma-engine/          # engine library (registration + adapter resolution live)
├── hekma-adapter-api/     # Adapter Contract: trait, per-OS capability + metering types, manifest schema
├── hekma-adapters-hermes/ # native adapter home (Hermes gateway builtin, launchable)
└── hekma-conformance/     # adapter conformance kit: the TCK harness + mock adapter + fake agent
```

`hekma` may depend only on `hekma-engine`'s public API (plus `hekma-adapter-api` types and the `hekma-adapters-hermes` builtin); CI enforces that dependency boundary. `hekma-adapter-api` depends on nothing internal — it owns the Adapter Contract types and the `adapter.toml` manifest schema (with validation), versioned under a contract-version constant (**frozen at v1, `1.0.0`**: the engine refuses a manifest whose contract major differs from the engine's, naming both versions and the rule — the policy lives at [the Adapter Contract page](adapter-contract.md)). The engine consumes that crate's parsed form and defines no schema of its own. One deliberate hexagonal-boundary exception, stated plainly: the ENGINE takes a normal dependency on `hekma-adapters-hermes` (engine → adapters-hermes, CI-gated by the AD-2 allowlist with its rationale inlined at the gate) — a concrete, launchable adapter lives inside the core crate because the builtin native-adapter table (AD-3) is code the engine's `native()` matcher consults to resolve `--kind hermes`; every other adapter stays outside the engine as manifest data. The `hekma-conformance` kit is a dev/test fixture: the engine and `hekma` reference it as a dev-dependency only, so it never appears in the shippi...

Full text: docs/architecture.md
