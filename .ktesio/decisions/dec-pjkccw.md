+++
id = "dec-pjkccw"
kind = "decision"
title = "Architecture: Consistency Conventions"
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Consistency Conventions#c3c21371"
+++

| Concern | Convention |
| --- | --- |
| Naming | *(2026-10-30)* Run-level verbs are top-level (`hekma ps`, `hekma top`, `hekma budget`, `hekma policy`, `hekma hold`/`release`/`reroute`/`reject`, and the Operator nouns `hekma label` and `hekma binding`), all taking `--selector`, `--limit`, `--cursor`, `--json`, `--dry-run`, `--yes`, and mapping into the frozen 0–6 exit codes; `hekma shim` is internal and hidden (its protocol is versioned, AD-20). Otherwise: glossary terms from the PRD verbatim in code, docs, events (`AgentInstance`, `AgentHome`, `UsageLedger`, `BreachAction`…); crates `ktesio-*`; CLI verbs kebab-case. A new operator capability *on an Agent Instance* is a NOUN GROUP under `kt agent` (`kt agent config …`, `kt agent memory …`) with at most one level of nesting — never a flag bolted onto `register`/`start`, never a new top-level `kt <noun>`; every new verb maps into the existing frozen 0–6 exit-code table without adding a number (Story 5-1 ruling, 2026-07-30) |
| Errors | `thiserror` types in engine (no `miette` inside the lib); `kt` wraps into `miette` diagnostics with remediation hints (ADOPTED pattern); every partial failure names the instance + reason + remediation (NFR-1) |
| IDs & time | Agent Instance names: `^[a-z0-9][a-z0-9_-]*$`, unique per Fleet; Run ids `run_` + ULID (AD-25); token ids are 12 hex chars of the token hash (AD-22); timestamps RFC 3339 UTC everywhere (events, ledger, logs), sub-second in per-call records |
| Adapter kind charset | Adapter `kind` obeys `^[a-z0-9][a-z0-9_-]*$` (same token rule as instance names): native builtin keys (`mock`, `hermes`) and manifest `[adapter] kind` both satisfy it; validated in `ktesio-adapter-api::Manifest::validate` so a malformed kind cannot corrupt DB/CLI tables. It becomes a launch ...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
