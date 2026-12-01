+++
id = "dec-hbmyn9"
kind = "decision"
title = "CLI automatic reconcile reference covers source and note"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/run.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Ruling (code): the CLI's automatic reconcile reference covers every field a replay compares.

Finding: without `--ref`, `hekma run reconcile` built `cli-<in>-<out>-<cached>-<cost>`, while the engine replays only when the whole stored request (source and note included) equals the new one. Changing only `--note` or `--source` reused the reference with different figures and was refused as a conflict (exit 4), although the operator changed a field on purpose.

Decision: the reference gains `-<12 hex>`, a SHA-256 prefix over source, a separator and the note, whenever the source is not `host` or a note is given. The default form (source `host`, no note) is byte-identical to earlier releases, so a retry of an older default submission still replays. An identical re-run is a replay; a changed figure, source or note is a new submission. A retry of an older `--source provider` or noted submission now stores one more identical-figure submission (harmless: the newest wins and the figures match); it never conflicts.

Not chosen: always suffixing (breaks every existing default reference); making the engine ignore note on replay (a note is part of the stored figure set; the engine's strict comparison is the safer ledger rule); a wire-level conflict-tolerant mode.

Test: `the_automatic_reference_covers_every_field_a_replay_compares` (unit), `a_reconciliation_routes_through_the_host_and_shows_beside_the_estimate` (CLI, both cases).
