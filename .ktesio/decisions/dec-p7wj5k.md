+++
id = "dec-p7wj5k"
kind = "decision"
title = "The unattributed Run is compacted like any ended Run; only the legacy Run is exempt"
created = "2026-12-01"
paths = ["docs/architecture.md", "crates/hekma-engine/src/store/retention_sqlite.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 20, bullet 1. The compaction pass skips only the legacy Run (the pre-proxy agent's Run that `proxy_state.legacy_run` names while the legacy root route serves it). Docs, a code comment and a test name wrongly said the unattributed Run was exempt.

Ruling (product call, unattended): the unattributed Run is NOT exempt. It holds no Lease, ends through the silent window, and the next unattributed call opens a fresh Run (its identity row is released at its end). An ended unattributed Run therefore has no live pointer to it, and its usage survives in the compacted summary. Exempting it would keep one full row per silent cycle forever, against the bounded-storage rule (AD-27). The legacy Run is different: `proxy_state` points at it and routes calls through it.

Done: docs/architecture.md, the doc comment on `compact_ended_runs` and the test name now say "legacy"; a new test, `an_ended_unattributed_run_is_compacted_like_any_ended_run`, pins that an ended unattributed Run is compacted (identity cascaded) and the open one stays.
