+++
id = "int-kb7rxd"
kind = "intent"
title = "Story 21.1: The store writer and Run-scale storage (AD-27, NFR-4)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 21: One Control Plane.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: One store writer task with its own connection becomes the only state.db writer: every write is a message acked after commit; the Registry connection becomes read-only. (line 1403)
ac2: The writer runs the AD-7 pipeline in bounded batches (≤ 250 ms or 512 events): usage commit, budget evaluation and latches in the same transaction, outbox append, process Breach Actions sent to the Supervisor over a channel — never under `Mutex<Supervisor>`. (line 1405)
ac3: The outbox moves from `outbox.jsonl` into state.db (same transaction as the family commit), keeping the export contract. (line 1408)
ac4: New port trait for the new reads and writes (`StateStore` stays frozen), shaped for a later external database; keyset pagination helpers; usage rollups per instance. (line 1410)
ac5: Dedup keys gain a launch generation, fixing the adoption sequence-reset undercount. (line 1412)
ac6: A `--serve-shape`-style benchmark harness lands here so every later story measures against NFR-4. (line 1413)
ac7: *(Readiness 2026-10-30.)* Transition and breach records move into `transition_events` and `breach_events`, committed with the outbox row; `instance.log` and `breaches.log` become best-effort mirrors; `resync_events` reads SQLite; the upgrade imports the existing logs once (D1, AD-27). (line 1414)
ac8: The writer takes no engine mutex; acked writes flush at once (the 250 ms / 512 bound is for unacked streams); the ack wait is bounded at 1 s, then a typed retryable error; the caller applies returned process actions before releasing its locks (D2, AD-27). (line 1417)
ac9: `run_latches` keyed by the run id string (no foreign key until 21.2), seeded on upgrade from `breaches.log` for each live instance's current run. (line 1420)
ac10: Until 21.4 the single-writer rule holds per engine process; cross-process writes keep `BEGIN IMMEDIATE` and the busy timeout. (line 1422)
ac11: The spec states 21.1's own NFR-4 pass criterion and the harness's seed shape. (line 1424)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1402)
