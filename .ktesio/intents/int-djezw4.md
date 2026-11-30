+++
id = "int-djezw4"
kind = "intent"
title = "1.2: Register and remove Agent Instances with isolated Agent Homes"
created = "2026-11-29"
supersedes = ["int-dax5g7"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-2-register-and-remove-agent-instances-with-isolated-agent-homes.md#305ee132"
+++

As an Operator, I want to register an Agent Instance under a unique name and remove it cleanly, so that each agent I manage has its own isolated Agent Home and the Fleet stays consistent. (FR-1, FR-2, FR-3)

Acceptance checks:
ac6: Given a fresh engine state (SQLite store introduced here per AD-6: rusqlite bundled, WAL; exact version pinned and recorded per the spine's verification note) when I register an Agent Instance with a unique name then an Agent Home is cre... (line 25)
ac7: And registering a duplicate name fails with a diagnostic naming the conflict and a remediation hint.
ac8: Given two Agent Instances of the same Agent kind when both are registered then their Agent Homes are disjoint and independently configured.
ac9: Given a registered (not running) Agent Instance when I remove it choosing retain or delete then retain leaves the Agent Home intact on disk, delete removes it, and every other Agent Home is byte-identical afterward (FR-2 isolation).
ac10: And removing a running instance requires stop-first or an explicit --force acknowledgment.
ac1: fresh state: "fresh engine state" = no SQLite DB file yet. First engine call must create the state dir, create + migrate the DB (schema v1), and be idempotent on a second run (existing DB opens cleanly, no re-migration side effects).
ac11: empty Usage Ledger: the usage_events table exists and returns zero rows for the new instance. The Usage Ledger is table rows scoped by instance_id, not a file — "empty ledger" is a query result, not a created file (AD-6: ledger is DB-r... (line 34)
ac12: path authority: kt passes only a name (and later, adapter identity) to the engine. kt MUST NOT compute, join, or pass any Agent Home / state-dir path. The engine returns the created Agent Home path for display. Grep-auditable: no agent_h... (line 35)
ac2: duplicate: attempted duplicate registration performs no partial writes — no DB row, no Agent Home directory left behind (transactional; see Dev Notes "Atomicity"). Diagnostic names the conflicting instance name and gives a remediation ... (line 36)
ac3: disjoint homes: two instances of the same kind get distinct Agent Home directories (keyed by instance name, which is unique per Fleet). Writing instance config into one home leaves the other's config file byte-unchanged.
ac4: retain/delete + isolation: the retain-or-delete choice is an explicit caller decision surfaced through both the engine API and kt. Removal always deletes the DB row; delete additionally removes the Agent Home directory tree, retain leave... (line 38)
ac5: running guard — SCOPE BOUNDARY: nothing can actually start/run until Story 1.4 (tokio supervision core). Therefore this story implements the running-instance guard as state-machine validation only: remove on an instance whose Lifecycle... (line 39)
ac13: Layout (spine conventions): unit tests beside modules in the engine; integration tests per crate (crates/ktesio-engine/tests/, crates/kt/tests/).
ac14: Why coverage is at risk and how to hold it: Story 1-1 sat at 95.93% with the engine at ZERO coverable lines. Adding engine logic without covering every branch will pull the workspace under 95. Enumerate and test every RegistryError/Store... (line 209)
ac15: Cover engine logic with engine unit tests (tarpaulin attributes cross-crate integration coverage unevenly — do not lean on kt tests to cover engine branches).
ac16: kt integration tests assert the CLI contract (exit codes, stdout home path, stderr diagnostics) via the CARGO_BIN_EXE_kt harness with KTESIO_STATE_DIR pointed at a TempDir.
ac17: Determinism: RFC 3339 timestamps make row contents time-varying — assert on structure/among-fields, not exact timestamps, or inject a clock. [ASSUMPTION: a fixed/injectable clock is nice-to-have, not required this story.]

Status: done
Full text: _bmad-output/implementation-artifacts/1-2-register-and-remove-agent-instances-with-isolated-agent-homes.md
