+++
id = "int-dvg635"
kind = "intent"
title = "Deferred: Two indexes cover run_identities(run_id): 21-8's schema v23 adds run_identities_by_run and 24-4's..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-4-scale-substrat...~6#5d310ffc"
+++

source_spec: spec-24-4-scale-substrate-and-the-run-scale-benchmark.md (merge of 21-8's reload fix) summary: Two indexes cover run_identities(run_id): 21-8's schema v23 adds run_identities_by_run and 24-4's retention schema adds idx_run_identities_run. Both are correct; one is redundant write cost. 21-8's own-commit reload skip was dropped in favour of 24-4's equivalent writer_data_version check. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (SCHEMA_V23), crates/hekma-engine/src/store/retention_sqlite.rs. Trigger: the next schema step after 24-4 lands (drop one index).

Deferred from: From the 2026-11-30 merge cascade (21-8 into 24-4)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
