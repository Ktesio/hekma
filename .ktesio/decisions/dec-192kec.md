+++
id = "dec-192kec"
kind = "decision"
title = "Compacted Run: reconcile refused with run-compacted, submissions stay readable"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/registry.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Ruling (code): a compacted Run's reconciliation is refused with a named error; reading its submissions keeps working.

Finding: compaction deletes the runs row but keeps `compacted_runs` and `run_reconciliations` (no foreign key). Both reconcile and the submissions listing looked up the Run's row, so a compacted Run answered `run-not-found` (404): wrong (the Run existed) and unhelpful.

Decision: (1) listing: if the row is gone but a compacted summary exists, return the stored submissions (they are kept ledger evidence; hiding them loses information without gain). (2) reconcile: refused with new `RunError::RunCompacted`, code `run-compacted`, 409 on the API, exit 4 on the CLI, message names compaction and where the totals live. Why refuse and not accept: the Run's estimated totals are no longer a live figure to drift against (the Run view is gone), and `hekma run show` of a compacted Run shows its summary only, so a new submission could never be shown beside its estimate; accepting would store figures nothing displays. A retry of an already stored reference is also refused (a replay needs nothing, but a consistent refusal is simpler to document).

Does not touch GET /v0/runs/{id} (retention group owns that route). Does not make `hekma run show` of a compacted Run print submissions (the API lists them).
