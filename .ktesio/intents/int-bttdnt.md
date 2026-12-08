+++
id = "int-bttdnt"
kind = "intent"
title = "Deferred: The v20 migration seeded each open Run's last_activity_at from updated_at"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The schema-20 upgrade silenced busy wire ... 09f20d31#7f68fc15"
+++

The schema-20 upgrade silenced busy wire Runs at the first sweep. source_spec: docs-port findings item 25 (decision dec-x24ngk, Islam's ruling 2026-12-03) summary: The v20 migration seeded each open Run's last_activity_at from updated_at. Older builds never moved updated_at on a proxied call, so the sweeper's first tick (within 5 s of the first host start) marked every open wire Run not updated in 15 minutes silent with the going-silent Anomaly, busy ones included, and ended those with no call after the 60-minute silent window. The CHANGELOG said no Run's status changes at upgrade. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (SCHEMA_V20, migrate_v20), CHANGELOG.md (the Leases block). Ruled: change the code, not the docs. resolved: the v20 migration seeds last_activity_at with its own time (crate::time::now_rfc3339(), the stored shape the sweep compares as text), so every open Run starts a fresh idle window at upgrade; CHANGELOG, RELEASE_NOTES and architecture say so; test a_busy_wire_run_open_at_the_v20_upgrade_is_not_silenced_by_the_first_sweep 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
