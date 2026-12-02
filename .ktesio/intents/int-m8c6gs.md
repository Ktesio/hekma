+++
id = "int-m8c6gs"
kind = "intent"
title = "Deferred: NTP clock-step resilience for file-age freshness (the production side of the round's clock findings"
created = "2026-12-02"
supersedes = ["int-x92pfk"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@NTP clock-step resilience for file-age fr... 9741eed7#1874633d"
+++

source_spec: spec-18-2-liveness-unresponsive.md (review round 1, 2026-10-24) summary: NTP clock-step resilience for file-age freshness (the production side of the round's clock findings; the B2a entry above is the test-harness cousin) — file_fresh derives a heartbeat's age from the file's WALL-CLOCK mtime against SystemTime::now(), so a FORWARD NTP step instantly stales every healthy heartbeat (fleet-wide StartWindow → mass unresponsive restarts; the Instant-based window only bounds each blast to one window) and a BACKWARD step grants a hung agent fresh-status for the whole step (a future mtime is clamped to age 0 = fresh). Amended at the 18-4 review round (2026-10-24, D3): the DRAIN's idle_file wait rides the SAME file_fresh predicate (2 s slack), so the same distortion applies — a forward step can stale a genuinely-idle agent's marker and burn a drain's bound; a backward step can read a still-working agent's marker as idle and complete the drain early. The drain-level mitigations are documented honesty (the 2 s slack, the bound, the wall-clock note in the manifest docs), not a fix. Deeper mitigations (mtime-monotonic cross-check, or deferring the first post-step failure) ar […] emTime::now(), future-mtime clamp) — shared by the liveness heartbeat AND the drain idle wait (crates/hekma-engine/src/domain/supervisor/drain.rs calls it with DRAIN_IDLE_FRESH_SLACK_MS); the liveness window clock in crates/hekma-engine/src/domain/liveness.rs is Instant-based (monotonic) but the SIGNAL it observes is wall-clock. Trigger: a fleet on stepping-NTP infrastructure reports false liveness windows or missed staleness across a step — or a drain completes/times out wrongly across one.
(167 bytes left out here; the whole entry is in _bmad-output/implementation-artifacts/deferred-work.md)

Deferred from: review round 1 of spec-18-2 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
