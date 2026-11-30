+++
id = "int-dm2pn7"
kind = "intent"
title = "1.3: Bring any simple agent via a manifest adapter"
created = "2026-11-29"
supersedes = ["int-v9zzpe"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-3-bring-any-simple-agent-via-a-manifest-adapter.md#86bb6aad"
+++

As an Operator, I want to register an agent described by a declarative adapter.toml supplied by path, so that I can put my own agents under Ktesio without writing Rust. (FR-1 path registration; FR-27 seed)

Acceptance checks:
ac5: Given the ktesio-adapter-api crate defining the AgentAdapter trait, the manifest schema (types + validation owned by this crate under contract semver, AD-3), and a minimal per-OS Capability Declaration when I register an Agent Instance f... (line 25)
ac6: And an invalid manifest (missing mandatory section) is rejected with a diagnostic naming the section (FR-27 consequence).
ac7: And the ktesio-conformance crate ships a mock adapter + scripted fake agent used by this and all later lifecycle/governance tests.
ac8: And an adapter whose manifest declares no viable Metering Source is rejected at registration with a clear diagnostic (FR-19 hard line).
ac1: adapter-api is the schema owner (AD-3). ktesio-adapter-api gains its FIRST real code this story: (a) the AgentAdapter trait (declares the lifecycle ops so a native adapter *implements* them and a manifest adapter *carries templates* for ... (line 32)
ac9: "register from a directory containing a valid adapter.toml". kt agent register <name> --manifest <dir-or-file> loads + validates the manifest before any filesystem side effect, resolves the current-OS Capability Declaration, persists it ... (line 33)
ac10: "effective (current-OS) Capability Declaration is visible". "Effective" = the declaration projected onto the current OS via a runtime OS identifier (resolved from std::env::consts::OS, mapped to an OsId enum in adapter-api — NO #[cfg])... (line 34)
ac2: missing-mandatory-section rejection names the section. Manifest::validate() returns a typed error whose message names the missing/empty section (e.g. "adapter.toml is missing the required [metering] section" / "[capabilities] declares no... (line 35)
ac3: the conformance MOCK adapter + scripted fake agent is a REUSABLE FIXTURE. Ship a mock native AgentAdapter implementation in ktesio-conformance plus a scripted fake agent that stays inert this story (no real process spawn — 1-4 owns exe... (line 36)
ac4: no viable Metering Source → REJECT at registration (FR-19 hard line). An adapter (native or manifest) whose declared metering source is absent / none / not one of the two viable kinds is rejected at registration with a diagnostic namin... (line 37)
ac11: Layout: unit tests beside modules in adapter-api, conformance, and engine; integration tests per crate (crates/ktesio-engine/tests/, crates/kt/tests/).
ac12: Why coverage is at risk: three crates gain real code. adapter-api's validate() has many rejection branches (each mandatory section, malformed TOML, unknown field, no-viable-metering) — enumerate and hit every one, each asserting the se... (line 190)
ac13: Per-OS projection is testable on every CI OS because it is data — drive all three OsId values in unit tests (do NOT gate them behind the running OS).
ac14: kt integration tests assert the CLI contract (exit codes, stdout home path + capabilities, stderr diagnostics) via the CARGO_BIN_EXE_kt + KTESIO_STATE_DIR harness.
ac15: Determinism: keep fixture adapter.toml content inline in tests (write to a TempDir), assert on structure. RFC3339 timestamps remain time-varying — assert on structure, not exact values (1-2 convention).

Status: done
Full text: _bmad-output/implementation-artifacts/1-3-bring-any-simple-agent-via-a-manifest-adapter.md
