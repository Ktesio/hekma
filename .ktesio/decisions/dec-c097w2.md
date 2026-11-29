+++
id = "dec-c097w2"
kind = "decision"
title = "Architecture: Amendments (2026-09-30) — ratified with sprint-change-proposal-2026-09-30-hosted-platform-r..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/Amendments (2026-09-30) — ratified w...#5a243c34"
+++

- **AD-7 (2026-09-30):**
  - A `block` Breach Action fences further model calls: the pipeline flips a lock-free per-instance
    flag that `forward()` checks, refusing with a typed non-retryable response. No lock is taken in
    the request path, so AD-18's premise holds.
  - A Host-defined **Task** is a budget scope beside per-Run and cumulative.
  - Raising a ceiling re-arms its latch within the Run.
  - Still true: no code path other than the pipeline triggers a Breach Action.
- **AD-8 (2026-09-30):** reconciliation ingestion (FR-45) is the `reconciled` label's first producer.
  Reconciled figures never overwrite estimated rows.
- **AD-12 (2026-09-30):** capture modes `full` (the default, today's behaviour), `metadata` and `off`;
  `agent.log` rotation joins `output.log`'s bound.
- **AD-14 (2026-09-30):** an export view with one global sequence across the event families, pulled by
  cursor. The per-family `resync_events` is unchanged.
- **AD-15 (2026-09-30):**
  - Declared readiness gates `starting → running`.
  - Declared liveness failure is `running → failed` (cause `unresponsive`).
  - Declared exit-code classes: restart-requested exits do not charge the crash loop; clean exits
    are not crashes.
  - A stable window resets the counter.
  - `drain` is a composite (stop new work → bounded wait → stop). It adds no state.
- **AD-18 (2026-09-30):** reopen trigger (1) fired with AD-20's ratification. The decision is
  15.1's, on measurement. (Closed 2026-10-19: measured — re-ratified coarse; see
  *Amendments (2026-10-19)*.)
- **AD-19 (2026-09-30):** removal of the `hermes` kind waits for the service-mode successor (16.5);
  ACP stdio does not run a gateway's API server, scheduler or messaging.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
