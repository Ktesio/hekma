+++
id = "int-empgg2"
kind = "intent"
title = "Story 1.2: Register and remove Agent Instances with isolated Agent Homes"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want to register an Agent Instance under a unique name and remove it cleanly, So that each agent I manage has its own isolated home and the Fleet stays consistent. (FR-1, FR-2, FR-3)

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a fresh engine state (SQLite store introduced here per AD-6: rusqlite bundled, WAL; exact version pinned and recorded per the spine's verification note) **When** I register an Agent Instance with a unique name **Then** an Agent Home is created with instance config and an empty Usage Ledger, the instance enters Lifecycle State `registered`, and all paths are computed only by the engine (path-authority convention) **And** registering a duplicate name fails with a diagnostic naming the conflict and a remediation hint (line 317)
ac2: **Given** two Agent Instances of the same Agent kind **When** both are registered **Then** their Agent Homes are disjoint and independently configured (line 321)
ac3: **Given** a registered (not running) Agent Instance **When** I remove it choosing retain or delete **Then** retain leaves the Agent Home intact on disk, delete removes it, and every other Agent Home is byte-identical afterward (FR-2 isolation) **And** removing a `running` instance requires stop-first or an explicit `--force` acknowledgment (line 324)

Status: done
Story file: _bmad-output/implementation-artifacts/1-2-register-and-remove-agent-instances-with-isolated-agent-homes.md
Full text: _bmad-output/planning-artifacts/epics.md (line 309)
