+++
id = "dec-1waxdz"
kind = "decision"
title = "A summary compacted before schema 31 is priced by its cost; a zero keeps $0.00 and says pricing is unknown"
created = "2026-12-03"
links = ["implements:dec-pzyra8"]
paths = ["crates/hekma-engine/src/store/retention_sqlite.rs", "crates/hekma/src/cli/run.rs", "docs/runs.md"]
tags = ["retention", "metering"]
+++

Context: the ruling (dec-pzyra8) says rows compacted before the new schema step have no priced flag: render them by the live view's rule where it can be derived, else keep today's rendering and say so (AI-18); `—` for any zero cost was rejected.

Decision: the v31 step marks every existing summary with a non-zero cost priced (`priced = 1`): the live rule's first half (cost > 0) derives it. A zero-cost summary cannot be derived, because the Run's Policy resolution (which held its Rate) was deleted with the Run, so its flag stays NULL. Such a summary keeps its cost `0` (JSON `cost_micros: 0`, `pricing_known: false`), and `hekma run show` keeps `$0.00 (estimated)` and adds a line saying the summary was compacted before Hekma recorded pricing, so the `$0.00` may be an unpriced Run.

Public shape: `CompactedRun.cost_micros` becomes `Option<i64>` (None, JSON null, when unpriced) and `CompactedRun.pricing_known: bool` is added (false only on such an older zero-cost summary; serde default false for a document without it). Chosen over a bare `priced` bool beside a non-optional cost, so the JSON cost is null when unpriced. Breaking within the unreleased hekma-engine 0.12.0.
