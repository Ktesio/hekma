+++
id = "int-g56ycz"
kind = "intent"
title = "Deferred: a pass stopped by a shutdown counts each batch (add_compacted_runs) but never reaches note_compac..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma run retention hid the Runs a cut-sh... 8d016608#2f03fcb9"
+++

hekma run retention hid the Runs a cut-short first pass compacted. source_spec: docs-port findings item 27 (item 3) summary: a pass stopped by a shutdown counts each batch (add_compacted_runs) but never reaches note_compaction, so last_pass_at stays NULL while runs_compacted is above zero. render_retention_text in crates/hekma/src/cli/run.rs matched only on last_pass_at and printed no pass yet, dropping the count. --json and GET /v0/retention always carried it. evidence: test a_first_pass_cut_short_still_shows_the_runs_it_compacted (crates/hekma/tests/retention_cli.rs) failed before the fix with compaction        no pass yet (...). resolved: the text says no pass has finished yet and shows the count; control-api.md and the CompactionState doc say a cut-short pass still counts its Runs 2026-12-05

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
