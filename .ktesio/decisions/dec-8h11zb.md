+++
id = "dec-8h11zb"
kind = "decision"
title = "Architecture: AD-27 — Storage at Run scale: state.db plus a rotating calls store, one writer that runs th..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-27 — Storage at Run scale: state....#63a0d165"
+++

- **Binds:** FR-10, FR-21, FR-22, FR-43, FR-49, FR-50, FR-55, FR-60, NFR-4, NFR-9; AD-6, AD-7, AD-14, AD-17, AD-18, AD-25, AD-26.
- **Prevents:** O(history) reads under the global lock; per-call records bloating hot state; two commit paths for usage; the outbox order breaking; a schema that cannot hold instance-less Runs; Runs growing without bound.
- **Rule:** the **store writer** task owns its own SQLite connection and is the **only writer of state.db** — instance and lifecycle rows included: every write is a message to the writer, which acks after commit, and the Registry connection becomes read-only. It **runs the AD-7 pipeline**: each batch (bounded by 250 ms or 512 events, so the FR-10 flush bound and FR-21 latency hold) commits usage, evaluates budgets in the same transaction, updates latches and dispositions, appends the outbox, publishes the snapshot (AD-25), and sends process Breach Actions to the Supervisor over a channel — the writer never takes `Mutex<Supervisor>`. This supersedes AD-6's one-transaction-per-event rule; the durability bound becomes the batch bound. The coarse mutexes keep guarding instance registry and supervision state.
  - **state.db** gains, on the existing `user_version` chain: `runs` (instance id nullable), `run_labels` (index on key, value), `run_limits`, `run_latches`, `run_dispositions {run id, reason, route, set_by, set_at}`, `run_bindings`, `run_identities`, `policies`, `tokens` (hashes and ids), `transition_events` and `breach_events`, usage rollups per Run and per instance, and the **outbox** (autoincrement, same transaction as the family commit — replacing `outbox.jsonl`). `usage_events` gains a nullable instance id, a call id and a launch generation; dedup keys on (run id, call id) for proxied usage and (run id, launch...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
