+++
id = "int-9v32fb"
kind = "intent"
title = "1.2: Register and remove Agent Instances with isolated Agent Homes"
created = "2026-12-02"
supersedes = ["int-esmx6d"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-2-register-and-remove-agent-instances-with-isolated-agent-homes.md#261e182c"
+++

As an Operator, I want to register an Agent Instance under a unique name and remove it cleanly, so that each agent I manage has its own isolated Agent Home and the Fleet stays consistent. (FR-1, FR-2, FR-3)

Acceptance checks:
ac6: Given a fresh engine state (SQLite store introduced here per AD-6: rusqlite bundled, WAL; exact version pinned and recorded per the spine's verification note) when I register an Agent Instance with a unique name then an Agent Home is created with instance config and an empty Usage Ledger, the instance enters Lifecycle State registered, and all paths are computed only by the engine (path-authority convention).
ac7: And registering a duplicate name fails with a diagnostic naming the conflict and a remediation hint.
ac8: Given two Agent Instances of the same Agent kind when both are registered then their Agent Homes are disjoint and independently configured.
ac9: Given a registered (not running) Agent Instance when I remove it choosing retain or delete then retain leaves the Agent Home intact on disk, delete removes it, and every other Agent Home is byte-identical afterward (FR-2 isolation).
ac10: And removing a running instance requires stop-first or an explicit --force acknowledgment.
ac1: fresh state: "fresh engine state" = no SQLite DB file yet. First engine call must create the state dir, create + migrate the DB (schema v1), and be idempotent on a second run (existing DB opens cleanly, no re-migration side effects).
ac11: empty Usage Ledger: the usage_events table exists and returns zero rows for the new instance. The Usage Ledger is table rows scoped by instance_id, not a file — "empty ledger" is a query result, not a created file (AD-6: ledger is DB-resident; only bulky artifacts are files).
ac12: path authority: kt passes only a name (and later, adapter identity) to the engine. kt MUST NOT compute, join, or pass any Agent Home / state-dir path. The engine returns the created Agent Home path for display. Grep-auditable: no agent_home/state_dir path construction in crates/kt/.
ac2: duplicate: attempted duplicate registration performs no partial writes — no DB row, no Agent Home directory left behind (transactional; see Dev Notes "Atomicity"). Diagnostic names the conflicting instance name and gives a remediation hint (e.g. "choose a different name or remove the existing instance with kt agent remove <name>").
ac3: disjoint homes: two instances of the same kind get distinct Agent Home directories (keyed by instance name, which is unique per Fleet). Writing instance config into one home leaves the other's config file byte-unchanged.
ac4: retain/delete + isolation: the retain-or-delete choice is an explicit caller decision surfaced through both the engine API and kt. Removal always deletes the DB row; delete additionally removes the Agent Home directory tree, retain leaves it on disk. Isolation proof: capture a checksum of a second instance's Agent Home before removing the first; assert byte-identical after.
ac5: running guard — SCOPE BOUNDARY: nothing can actually start/run until Story 1.4 (tokio supervision core). Therefore this story implements the running-instance guard as state-machine validation only: remove on an instance whose Lifecycle State is running returns a distinct, typed error unless --force is set. Because a real running instance cannot be produced yet, this path is proven by directly seeding an instance row in running state via the StateStore in tests and asserting the guard fires (and that --force bypasses it). Real running-instance teardown (actually stopping the process before removal) lands in Story 1.4/1.6. State this boundary in the code comment on the guard.

Status: done
Full text: _bmad-output/implementation-artifacts/1-2-register-and-remove-agent-instances-with-isolated-agent-homes.md
