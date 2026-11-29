+++
id = "dec-ergg62"
kind = "decision"
title = "Architecture: AD-25 — Runs, labels and Policies are core entities; one owner writes them, one publisher s..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/AD-25 — Runs, labels and Policies ar...#aafcec6f"
+++

- **Binds:** FR-1, FR-18..FR-22, FR-43, FR-45, FR-49, FR-50, FR-52, FR-60; AD-1, AD-6, AD-7, AD-14, AD-15, AD-18, AD-27.
- **Prevents:** a second Run concept growing in the host or the proxy; Policy resolution diverging between CLI, Control API and proxy; lost updates between two snapshot publishers; per-call lookups contending with supervision locks; Run identity colliding across processes.
- **Rule:** the **Run registry** lives in the engine core, separate from `Supervisor`, which keeps only supervised process handles. All Run state is durable in state.db (AD-27) and has **one writer, the store writer**: Run rows {run id, Control Depth, wire-path flag, Run Status, Anomaly flags, optional parent run id (same Node, ≤ 8 levels, no cycles), optional instance id, Lease expiry, timestamps}; labels {key, value, source ∈ bound|caller}; explicit Run limits with their source (operator, Host, Caller); latches; holds; dispositions; bindings (endpoint labels, routes); token hashes. Lock order is fixed: `Registry` → Run registry → `Supervisor`; a Supervisor transition that changes a Run's status sends the change to the writer instead of taking the Run registry lock.
  - **Run ids** are ULIDs (48-bit ms time + 80 random bits from `getrandom`) rendered `run_` + 26 uppercase Crockford base32 chars; legacy `run-<nanos>-<nonce>` ids stay valid as-is. Depth changes keep the id and emit an event; a Restart Policy relaunch keeps the Run. `supervised (no wire)` serializes as depth `supervised` with `wire_path: false` in every surface.
  - **Dispositions:** a Run has a set of active disposition reasons {hold, reject, reroute, breach}; the effective one is the highest — reject (and breach `block`) > hold (and breach `pause`) > reroute > pass. Each verb clears only its own reason;...

Full text: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
