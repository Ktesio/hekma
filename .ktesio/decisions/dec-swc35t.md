+++
id = "dec-swc35t"
kind = "decision"
title = "Compaction reads only a Run's Rate and never fails on an unreadable Policy resolution"
created = "2026-12-03"
links = ["implements:dec-pzyra8"]
paths = ["crates/hekma-engine/src/store/retention_sqlite.rs", "crates/hekma-engine/src/store/retention_task.rs"]
tags = ["retention", "metering"]
+++

Context: review of the compacted-priced fix found that compaction decoded the whole run_policy row (resolution and inputs). One undecodable row rolled back the 250-Run writer job, and since every pass restarts from the oldest candidate, compaction would stop for good while the pass said "the next pass carries on" (AI-18).

Decision: compaction decodes only the stored resolution, and only to see whether a Rate resolved. A row that does not decode never fails the job. A cost above zero still prices the Run (the live rule's first half). A zero cost is stored as not known (`priced` NULL, `pricing_known: false`), and the retention pass emits one diagnostic naming those Runs. `hekma run show` shows the same note as for a summary compacted before schema 31, worded without a dollar figure (AD-8), and the note fires whenever `pricing_known` is false.
