+++
id = "int-bbwj9d"
kind = "intent"
title = "1.3: Bring any simple agent via a manifest adapter"
created = "2026-12-02"
supersedes = ["int-t5g6bs"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-3-bring-any-simple-agent-via-a-manifest-adapter.md#eb8593d9"
+++

As an Operator, I want to register an agent described by a declarative adapter.toml supplied by path, so that I can put my own agents under Ktesio without writing Rust. (FR-1 path registration; FR-27 seed)

Acceptance checks:
ac5: Given the ktesio-adapter-api crate defining the AgentAdapter trait, the manifest schema (types + validation owned by this crate under contract semver, AD-3), and a minimal per-OS Capability Declaration when I register an Agent Instance from a directory containing a valid adapter.toml (exec/args/env templates per lifecycle op, capability declaration, metering-source config, interaction wiring) then registration succeeds and the effective (current-OS) Capability Declaration is visible for the instance.
ac6: And an invalid manifest (missing mandatory section) is rejected with a diagnostic naming the section (FR-27 consequence).
ac7: And the ktesio-conformance crate ships a mock adapter + scripted fake agent used by this and all later lifecycle/governance tests.
ac8: And an adapter whose manifest declares no viable Metering Source is rejected at registration with a clear diagnostic (FR-19 hard line).
ac1: adapter-api is the schema owner (AD-3). ktesio-adapter-api gains its FIRST real code this story: (a) the AgentAdapter trait (declares the lifecycle ops so a native adapter *implements* them and a manifest adapter *carries templates* for them — but NOTHING is executed this story); (b) the CapabilityDeclaration type, keyed per-OS (capability × OS → guaranteed / best-effort / unsupported — as DATA, not #[cfg]); (c) the MeteringSource declaration (self-reported | engine-observed); (d) the adapter.toml manifest schema (serde types + a validate() that enforces mandatory sections) with a contract-version constant (CONTRACT_VERSION semver seed). The engine parses adapter.toml only through this crate's types and defines no schema of its own.
ac9: "register from a directory containing a valid adapter.toml". kt agent register <name> --manifest <dir-or-file> loads + validates the manifest before any filesystem side effect, resolves the current-OS Capability Declaration, persists it with the Agent Instance, and prints (a) the Agent Home path and (b) the effective per-OS Capability Declaration. Registration stays atomic (the AD-6 store + the F2 orphan-row lesson from 1-2): adapter validation is a pure, side-effect-free step that runs and must pass before the row insert / home creation.
ac10: "effective (current-OS) Capability Declaration is visible". "Effective" = the declaration projected onto the current OS via a runtime OS identifier (resolved from std::env::consts::OS, mapped to an OsId enum in adapter-api — NO #[cfg]). The engine persists this projected declaration with the instance and surfaces it: minimally via a new kt agent show <name> (or an addition to kt agent list) that renders each capability's current-OS support level. [ASSUMPTION: surface via a new read command / column; tag the exact shape.]
ac2: missing-mandatory-section rejection names the section. Manifest::validate() returns a typed error whose message names the missing/empty section (e.g. "adapter.toml is missing the required [metering] section" / "[capabilities] declares no capabilities"). The engine maps it to a RegistryError variant; kt renders a miette diagnostic quoting the section. Mandatory sections (this story's seed): the contract-version field, the adapter identity (kind/name), at least the lifecycle op templates the trait requires as data, a non-empty [capabilities] declaration, and a [metering] section with a viable source (AC4).
ac3: the conformance MOCK adapter + scripted fake agent is a REUSABLE FIXTURE. Ship a mock native AgentAdapter implementation in ktesio-conformance plus a scripted fake agent that stays inert this story (no real process spawn — 1-4 owns execution). "Scripted fake agent" = a described/inspectable stand-in (e.g. a struct describing a canned lifecycle-op script, or a tiny inert helper binary/asset that is NOT launched yet). This is the fixture "used by this and all later lifecycle/governance tests," so design it to be imported by later stories (1-4 start/stop, 3.x metering, 6.4 TCK).
ac4: no viable Metering Source → REJECT at registration (FR-19 hard line). An adapter (native or manifest) whose declared metering source is absent / none / not one of the two viable kinds is rejected at registration with a diagnostic naming the missing [metering] section (or the invalid value). This is a HARD line: there is no "register anyway" path. Prove it for both a manifest adapter (missing/invalid [metering]) and — as a unit — the validation predicate directly.

Status: done
Full text: _bmad-output/implementation-artifacts/1-3-bring-any-simple-agent-via-a-manifest-adapter.md
