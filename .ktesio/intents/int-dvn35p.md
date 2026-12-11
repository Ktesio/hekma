+++
id = "int-dvn35p"
kind = "intent"
title = "Deferred: only kept, silent, not parked Runs are revived, at most 500 a pass"
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = '_bmad-output/implementation-artifacts/deferred-work.md@"Returns to active at the next sweep tick... 59db9ae8#c191ebce'
+++

"Returns to active at the next sweep tick" left out parked Runs and the batch cap. source_spec: docs-port findings item 29 (point 4) summary: only kept, silent, not parked Runs are revived, at most 500 a pass. evidence: crates/hekma-engine/src/domain/runs/lease.rs (SWEEP_BATCH). resolved: announce.md, control-api.md and CHANGELOG say so. 2026-12-10

Deferred from: From the docs-port findings, item 29 (Websites & Content, ktesio.dev TODO, checked at cc2c7748 and 46b1cb31) — 2026-12-10
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
