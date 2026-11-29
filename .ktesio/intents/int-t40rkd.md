+++
id = "int-t40rkd"
kind = "intent"
title = "Story 1.3: Bring any simple agent via a manifest adapter"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to register an agent described by a declarative `adapter.toml` supplied by path, So that I can put my own agents under Ktesio without writing Rust. (FR-1 path registration; FR-27 seed)

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** the `ktesio-adapter-api` crate defining the AgentAdapter trait, the manifest schema (types + validation owned by this crate under contract semver, AD-3), and a minimal per-OS Capability Declaration **When** I register an Agent Instance from a directory containing a valid `adapter.toml` (exec/args/env templates per lifecycle op, capability declaration, metering-source config, interaction wiring) **Then** registration succeeds and the effective (current-OS) Capability Declaration is visible for the instance **And** an invalid manifest (missing mandatory section) is rejected with a diagnostic naming the section (FR-27 consequence) **And** the `ktesio-conformance` crate ships a mock adapter + scripted fake agent used by this and all later lifecycle/governance tests **And** an adapter whose manifest declares no viable Metering Source is rejected at registration with a clear diagnostic (FR-19 hard line) (line 337)

Status: done
Story file: _bmad-output/implementation-artifacts/1-3-bring-any-simple-agent-via-a-manifest-adapter.md
Full text: _bmad-output/planning-artifacts/epics.md (line 329)
