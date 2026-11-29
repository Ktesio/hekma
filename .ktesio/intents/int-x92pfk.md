+++
id = "int-x92pfk"
kind = "intent"
title = "Deferred: NTP clock-step resilience for file-age freshness (the production side of the round's clock findings"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-2-liveness-unres...~4#39f9c275"
+++

source_spec: spec-18-2-liveness-unresponsive.md (review round 1, 2026-10-24) summary: NTP clock-step resilience for file-age freshness (the production side of the round's clock findings; the B2a entry above is the test-harness cousin) — file_fresh derives a heartbeat's age from the file's WALL-CLOCK mtime against SystemTime::now(), so a FORWARD NTP step instantly stales every healthy heartbeat (fleet-wide StartWindow → mass unresponsive restarts; the Instant-based window only bounds each blast to one window) and a BACKWARD step grants a hung agent fresh-status for the whole step (a futu...

Deferred from: Deferred from: review round 1 of spec-18-2 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
