+++
id = "int-7hgchv"
kind = "intent"
title = "Deferred: The --ps-seed rows are all child Runs (process_owner = 0), so the bench never measures an owner r..."
created = "2026-12-02"
supersedes = ["int-9bjag8"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The --ps-seed rows are all child Runs (pr... bd4d179f#021486ce"
+++

source_spec: spec-21-5-hekma-ps.md (adversarial review 1, L7 — owner rows) summary: The --ps-seed rows are all child Runs (process_owner = 0), so the bench never measures an owner row's extra usage_rollup_instance read. The read is one primary-key probe per owner row, and at most one owner per instance is open (the partial unique index), so a 50-row page pays it at most 50 times; the report block keeps its house story/budget_source keys like the default and serve blocks. evidence: domain/runs/listing.rs (seed_perf_rows, assemble), examples/perf-budgets.rs (ps_seed_rows). Trigger: story 24.4's ladder (seed one open owner per instance and ended owners in the window).

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
