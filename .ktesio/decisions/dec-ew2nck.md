+++
id = "dec-ew2nck"
kind = "decision"
title = "Lease sweep settings: a stored row, hekma run sweep, PATCH /v0/sweep, the going-silent flag's lifetime"
created = "2026-12-01"
links = ["implements:dec-q9m7d1"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/store/lease_sqlite.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Implements dec-q9m7d1 (Islam's ruling on the Lease sweep). The ruling left these choices open; each follows an existing pattern, and each was made without asking.

1. Where the settings live: a new one-row table `lease_settings` (schema 30: idle window, silent window, scope, updated_at), read by the sweeper inside every tick's writer job, so a change applies at the next tick (within the 5-second sweep interval) with no restart, and survives one. This is the retention pattern (a stored row, a writer job, `GET` plus a change route), chosen over the proxy's `identity_headers` column because the proxy setting is a column of the proxy's own table and carries a serve-flag override, neither of which fits. No row means the engine's own `LeaseOptions` windows and the `wire` scope, so an upgrade changes nothing by itself. The first change writes all three values (an unnamed window freezes at the value in force); the Lease length and the sweep interval are never stored.
2. Names: CLI `hekma run sweep [--scope wire|wire-and-children] [--idle-secs N] [--silent-secs N] [--json]` (no option reads, like `hekma run retention`); route `GET`/`PATCH /v0/sweep` (the proxy route's verb, the retention route's shape: Operator bearer only, unknown fields refused); refusal code `invalid-sweep` (400, CLI exit 2); engine `Engine::lease_settings` / `set_lease_settings`. Windows are in seconds, like `window_secs` and `timeout_ms` elsewhere.
3. Bounds: each window from the engine's sweep interval (5 seconds; 0 and anything shorter refused) to 30 days (2,592,000 seconds). The upper bound is a DEVIATION from dec-q9m7d1, which refused only 0 and windows shorter than the sweep interval; it is kept deliberately (see dec-khnc59) and put to Islam as a deviation. The CLI parser also refuses 0 and anything past 30 days before any host starts; the engine alone knows the sweep interval, so a value from 1 to 4 is its refusal.
4. No event on a settings change (retention's precedent; `proxy_setting` is the proxy's family). The change is visible on `hekma run sweep` and `GET /v0/sweep` (`updated_at`).
5. The end pass (`silent` past the window) is not scoped: only the inactivity pass is. A Run already silent when the scope narrows still ends at the time its `going-silent` flag named; leaving it silent forever would make that time a lie.
6. `going-silent` is raised by every sweep marking (Lease lapse and inactivity alike) and is stripped by `move_to` on any move to a status other than `silent`: back to `active`, `held` (an Operator hold ends the Run's way to the silent window) and `ended` (unlike `failed`, which stays on an ended Run, this flag only means "will end" and `end_cause` says why). The time is `silent_ends_at`, an additive field on the marking event, the Run document and the listing row, computed at read time as the later of `updated_at` and `last_activity_at` plus the silent window in force, the same two times the end pass compares, so a later window change keeps it true. A read surface uses the stored window, else the engine's own `LeaseOptions` window (the registry carries it), so it agrees with the sweeper (dec-khnc59).
7. `hekma ps` shows the flag as `going-silent` in the ANOMALIES column (minimum width raised from 9 to 12 so it never truncates) and the end time as a note line beneath the table, like the bypass notes; `hekma run show` prints an ENDS row; the OTLP counter is the existing `hekma.run.anomalies{hekma.anomaly="going-silent"}` series.
8. Runs silenced by an earlier build have no `going-silent` flag until they next change; no migration back-fills one.
