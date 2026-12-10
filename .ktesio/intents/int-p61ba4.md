+++
id = "int-p61ba4"
kind = "intent"
title = "Deferred: a latch recorded unpaused (the pause could not pause the agent) is lifted only by a raised or cle..."
created = "2026-12-10"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Docs said an agent's budget pause lasts u... 4fba09f2#0d0f2823"
+++

Docs said an agent's budget pause lasts until a resume lifts it. source_spec: docs-port findings item 28 (point 3, intent int-jt96q3) summary: a latch recorded unpaused (the pause could not pause the agent) is lifted only by a raised or cleared ceiling: resume_pause_latches touches only a latch with no outcome stored, and a running agent cannot be resumed anyway. hosting.md, metering-proxy.md and announce.md said "until a resume lifts it". evidence: crates/hekma-engine/src/store/runs_sqlite.rs (PARKED_RUNS_SQL), crates/hekma-engine/src/store/run_store_sqlite.rs (resume_pause_latches). resolved: the three pages and the two code comments say a resume of the paused agent or, where the budget could not pause it, a raised or cleared ceiling. 2026-12-09

Deferred from: From the docs-port findings, item 28 (Websites & Content, ktesio.dev TODO, checked at 86b9cdd and cc2c7748) — 2026-12-09
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46b1cb314225
