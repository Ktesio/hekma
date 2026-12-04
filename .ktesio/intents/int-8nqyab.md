+++
id = "int-8nqyab"
kind = "intent"
title = "The sweep never takes a paused or held Run"
created = "2026-12-04"
links = ["implements:dec-y3pvrs"]
supersedes = ["int-m06vn1"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/store/runs_sqlite.rs"]
tags = ["sweep", "enforcement", "status-done"]
+++

Problem: the Lease/inactivity sweep exempted only Runs with status `held`. A Run whose calls are parked by a breach latched under `pause` (status stays `active`), the existing wire children of a Run an Operator holds, and a child already `silent` when its agent is paused were silenced and then ended (`silent-window`, keys revoked), so a pause or hold lifted itself with no one deciding it — and the identity's next call opened a fresh Run with a fresh per-run budget.

Acceptance checks:
ac1: Given a wire Run with a breach latched under `pause` (on itself or a Run above it, on a Run that owns no process), when the sweep runs past both windows, then neither it nor any open Run beneath it is marked silent or ended; once the latch re-arms they restart their idle window from the lift and are swept again.
ac2: Given an Operator hold on a Run, then every open active or silent Run beneath it that owns no process is set `held` (`parent-paused`) and none is swept; a release moves them back to `active` (`parent-resumed`) unless something else still holds them (their own hold, or a held Run above), from a fresh idle window; releasing a Run under a still-held ancestor leaves it held.
ac3: Given a supervised agent paused while a child Run is `silent`, then the child is set `held` and the sweep does not end it; the resume frees it from a fresh idle window, except a child under its own hold.
ac4: The sweep's indexed reads keep their partial indexes, and parked Runs cannot crowd the batch out (each read asks for the batch plus the parked count).
ac5: docs/announce.md, docs/runs.md and docs/metering-proxy.md say a held or paused Run (Operator hold or pause, or a breach latched under `pause`, on it or above it) is never swept and is swept again from a fresh idle window once released; CHANGELOG.md and docs/RELEASE_NOTES.md carry the Unreleased entry.
ac6: Gates: fmt, clippy, workspace tests and check_docs green.
