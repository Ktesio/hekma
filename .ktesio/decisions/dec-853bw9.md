+++
id = "dec-853bw9"
kind = "decision"
title = "ended_run_cutoff takes the stored Run window in days"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/runs/listing.rs", "CHANGELOG.md"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 20, bullet 3. `ended_run_cutoff(now)`, exported to embedders, used a fixed seven days while the listing and the compaction pass read the stored Run window.

Ruling (unattended): keep the export, since it is the one pure helper embedders and tests use to build the cutoff string, and make it take the window: `ended_run_cutoff(now_unix_secs, run_retention_days)`. A free function cannot read the store, so the caller passes `Engine::retention`'s `settings.run_retention_days`, the same value the listing reads. It delegates to `retention::cutoff_for`, so there is one cutoff computation. This is a breaking change to a public function, taken within the unreleased 0.12.0 (the same release that introduced it) and noted in the changelog. The in-repo callers (ps_cli, retention_cli) now pass the days directly instead of the `now + 7 days - days` trick.

Done: listing.rs with a test over 7, 30 and 1 days and the epoch clamp.
