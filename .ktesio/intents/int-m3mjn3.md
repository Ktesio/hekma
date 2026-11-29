+++
id = "int-m3mjn3"
kind = "intent"
title = "Deferred: The pre-record window: a supervised launch's Run Key is minted before spawn but committed with th..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...~3#ae4349c9"
+++

source_spec: spec-22-1-run-keys.md (Design Notes: the supervised launch; Ask First 11) summary: The pre-record window: a supervised launch's Run Key is minted before spawn but committed with the launch record (after the ~300 ms startup survival window), so a request presenting it in that window is refused as unknown (fail closed; documented in docs/run-keys.md). An engine crash between spawn and commit leaves a key nobody ever honours. evidence: domain/supervisor/spawn.rs (mint at 2b-run-key; commit in write_spawn_record_new_launch). Trigger: story 24.1 (the Shim commits the spawn record be...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
