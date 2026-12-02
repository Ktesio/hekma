+++
id = "dec-29g67c"
kind = "decision"
title = "Unattributed Run compaction: the identity row cascades, the next call mints fresh"
created = "2026-12-01"
supersedes = ["dec-p7wj5k"]
paths = ["crates/hekma-engine/src/store/retention_sqlite.rs"]
tags = ["docs-port-findings"]
+++

Supersedes dec-p7wj5k on one point. That decision said the unattributed Run's identity row is released at the Run's end. Code (`wire.rs` `ensure_wire_run`) says an ended Run keeps its identity row until the next call releases it. The ruling stands (the unattributed Run is compacted like any ended Run; only the legacy Run is exempt) and the reasoning is corrected: compaction deletes the ended Run and its identity row cascades with it, after which the next unattributed call finds no identity and mints a fresh Run. The test now seeds the real ('proxy','unattributed') identity row and pins that fresh mint.
