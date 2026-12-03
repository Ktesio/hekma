+++
id = "dec-pzyra8"
kind = "decision"
title = "A compacted Run remembers whether it was priced; unpriced shows the honest absence"
created = "2026-12-03"
paths = ["crates/hekma-engine/src/domain/runs/retention.rs", "crates/hekma-engine/src/store/retention_sqlite.rs", "crates/hekma/src/cli/run.rs", "docs/runs.md", "docs/control-api.md"]
tags = ["docs-port", "ruling", "retention", "metering"]
+++

Islam's ruling 2026-12-03 (docs-port item 25): change the code. A Run with no resolved Rate shows `—` for dollars while live (the honest absence token, never a fabricated 0), but its compacted summary kept only cost_micros (non-optional, unwrap_or_default) and `hekma run show` printed `$0.00 (estimated)`, with `cost_micros: 0` in the JSON (and the 410 `compacted_run` body). Now compaction records whether the Run was priced (a one-way schema step on the compacted summary table); an unpriced summary renders `—` and its JSON cost is null. Rows compacted before the step have no flag: render them by the rule the live view uses where it can be derived, else keep today's rendering and say so (AI-18). Rejected: `—` for any zero cost; document that the summary cannot tell unpriced from free.
