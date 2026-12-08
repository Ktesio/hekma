+++
id = "dec-2zejtv"
kind = "decision"
title = "A summary whose pricing is not known keeps its cost, says so, and a v31 non-zero cost is priced"
created = "2026-12-08"
links = ["implements:dec-pzyra8"]
supersedes = ["dec-1waxdz"]
paths = ["crates/hekma-engine/src/store/retention_sqlite.rs", "crates/hekma/src/cli/run.rs", "docs/runs.md"]
tags = ["retention", "metering"]
+++

Supersedes dec-1waxdz on the wording of the `run show` note and on when `pricing_known` is false: dec-swc35t (commit 05741c3c) changed both without superseding it. Checked at 8b0fbbc4. The rest is unchanged.

Context: the ruling (dec-pzyra8) says rows compacted before the new schema step have no priced flag: render them by the live view's rule where it can be derived, else keep today's rendering and say so (AI-18); `—` for any zero cost was rejected.

Decision: the v31 step marks every existing summary with a non-zero cost priced (`priced = 1`): the live rule's first half (cost > 0) derives it. A zero-cost summary cannot be derived, because the Run's Policy resolution (which held its Rate) was deleted with the Run, so its flag stays NULL. Such a summary keeps its cost `0` (JSON `cost_micros: 0`, `pricing_known: false`), and `hekma run show` keeps `$0.00 (estimated)` and adds the line "whether this Run was priced is not known: a zero cost here may be an unpriced Run".

Public shape: `CompactedRun.cost_micros` becomes `Option<i64>` (None, JSON null, when unpriced) and `CompactedRun.pricing_known: bool` is added (false on such an older zero-cost summary, and on a zero-cost Run compacted with a stored Policy resolution that does not decode, per dec-swc35t; serde default false for a document without it). Chosen over a bare `priced` bool beside a non-optional cost, so the JSON cost is null when unpriced. Breaking within the unreleased hekma-engine 0.12.0.
