+++
id = "int-5k3qd6"
kind = "intent"
title = "The schema-20 upgrade seeds last activity with the upgrade time"
created = "2026-12-04"
links = ["implements:dec-x24ngk"]
supersedes = ["int-0wa11z"]
paths = ["crates/hekma-engine/src/store/runs_sqlite.rs", "CHANGELOG.md"]
tags = ["sweep", "schema", "status-done"]
+++

Problem: The schema-20 migration seeded each open Run's last_activity_at from updated_at. Older builds never touched updated_at on a proxied call, so the sweeper's first tick (within about 5 s of the first host start) marked every open wire Run not updated in 15 minutes `silent` with the `going-silent` Anomaly, busy ones included, and ended those with no call after the 60-minute silent window. The CHANGELOG promised no Run's status changes at upgrade. hekma-engine 0.12.0 is unreleased, so the v20 migration itself changes.

Acceptance checks:
ac1: Given a pre-v20 store with an open wire Run last updated 2 h ago, when it migrates and the first sweep runs, then the Run stays `active` with no `going-silent` Anomaly.
ac2: Given the same migration, then the Run's last_activity_at is the migration's own time (RFC 3339 UTC, whole seconds, the stored shape the sweep compares as text), not its updated_at.
ac3: CHANGELOG, RELEASE_NOTES and architecture describe the seed as the upgrade's time, so every open Run starts a fresh idle window.
