+++
id = "dec-x24ngk"
kind = "decision"
title = "The schema-20 migration seeds last_activity_at with the migration time, not updated_at"
created = "2026-12-03"
paths = ["crates/hekma-engine/src/store/runs_sqlite.rs", "CHANGELOG.md"]
tags = ["docs-port", "ruling", "sweep", "schema"]
+++

Islam's ruling 2026-12-03 (docs-port item 25): change the code. The v20 migration seeded each open Run's last_activity_at from updated_at; older builds never touched updated_at on a proxied call, so the first sweep (within 5 s of the first start) marked every open wire Run idle for over 15 minutes `silent` (going-silent anomaly), busy ones included, and ended those with no call after the silent window. Now the seed is the migration's own time, so every open Run starts a fresh idle window at upgrade and the CHANGELOG's "No Run's status or depth changes at upgrade" holds through the first sweep. hekma-engine 0.12.0 is unreleased, so the v20 migration itself changes. Rejected: document the first-sweep effect.
