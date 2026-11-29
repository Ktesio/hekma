+++
id = "int-qcfq8d"
kind = "intent"
title = "5.1: Attach a managed filesystem Memory Backing"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/5-1-attach-a-managed-filesystem-memory-backing.md#1454800b"
+++

As an Operator, I want to attach an engine-managed filesystem Memory Backing to an Agent Instance with one command, so that agent memory persists under my control regardless of the agent's native memory story. (FR-15, FR-16 filesystem half)

Acceptance checks:
ac1: attach creates the managed directory under path authority and the descriptor reaches the adapter at start Given a registered, not-running Agent Instance When I attach a filesystem Memory Backing Then the engine creates the managed direct... (line 29)
ac2: adapter-kind parity And the same attach command sequence works identically on the mock adapter and a manifest adapter
ac3: no hot-swap And attach/detach on a running instance is rejected
ac4: byte-identical survival across stop/start AND engine restarts Given stop/start cycles and engine restarts When the instance runs again Then the managed directory's contents survive byte-identically
ac5: DC-1 (path authority, AD-2 + conventions row). The managed directory path is computed ONLY inside crates/ktesio-engine/src/paths.rs (a new MEMORY_DIR const + an EnginePaths accessor). kt never constructs it and never joins "memory" itsel... (line 47)
ac6: DC-2 (persistence, AD-6). The attachment is persisted in the ONE SQLite state DB as typed columns (never a serde-JSON blob), keyed by instance_id with ON DELETE CASCADE, behind an additive SCHEMA_V5 migration and a SCHEMA_VERSION bump 4 ... (line 48)
ac7: DC-3 (state guard is pure state-machine validation). The attach/detach guard is decided from the persisted LifecycleState alone — no live process required — so it is deterministically testable via Registry::seed_instance exactly like... (line 49)
ac8: DC-4 (frozen exit-code contract, story 4-3 / PRD §7). Every new failure mode maps into the existing frozen 0–6 table — no new numbers. Required mapping: rejected-because-running → 4 (invalid state, joining AgentNotRunning/AgentRun... (line 50)
ac9: DC-5 (no adapter-contract change). CONTRACT_VERSION stays "0.4.0"; ktesio-adapter-api::Manifest gains no field and no [memory] section (see "Descriptor delivery" — decided mechanism is the existing AD-9 config seam). Manifest is #[serd... (line 51)
ac10: DC-6 (no frozen wire shape edited). No --json document or content type frozen by story 4-3 (FleetListing, FleetEntry, FleetTotals, UsageView, BudgetView, ShowDocument, UsageDocument, FleetUsageDocument, ConfigDocument, ConfigLeaf, LogLin... (line 52)
ac11: DC-7 (engine does not copy, seed, or migrate directory CONTENTS). Byte-identical survival (AC4) is achieved by the engine never touching the contents — not by copy/restore logic. Creation is create_dir_all on one directory; there is no... (line 53)
ac12: DC-8 (OS-cfg gate). No #[cfg(unix|windows|target_os|target_family)] is added outside crates//backends/. Directory creation uses path-agnostic std::fs; tests branch on runtime OsId::current(), never on cfg!. Unix-style permission hardenin... (line 54)
ac13: DC-10 (delivery honesty — from the Q-1 ruling; spine AD-11 Delivery clause). Delivery is *offered, not imposed*: the engine injects the path at the reserved key, and the adapter's declared [config] mapping decides whether the agent rec... (line 55)
ac14: DC-9 (determinism). No test sleeps to await state. Poll committed, observable state: the on-disk file/dir, the instance log, the DB via a public read, or fake_agent --dump's written key/value lines. (Epic 2 retro AI-35/38; restated 4-1:1... (line 56)

Status: done
Full text: _bmad-output/implementation-artifacts/5-1-attach-a-managed-filesystem-memory-backing.md
