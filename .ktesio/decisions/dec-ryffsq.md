+++
id = "dec-ryffsq"
kind = "decision"
title = "Lease sweep scope: wire Runs by default, operator-set scope and windows, a going-silent Anomaly; children end with..."
created = "2026-12-08"
links = ["depends_on:dec-x24ngk"]
supersedes = ["dec-q9m7d1"]
paths = ["crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/runs/lease.rs", "docs/announce.md", "docs/runs.md", "docs/hosting.md"]
tags = ["leases", "sweep", "docs-port-findings"]
source = "Islam, 2026-11-30, via session local_cc82da01"
+++

...any parent

Supersedes dec-q9m7d1. Islam's ruling 2026-12-08, asked directly by AskUserQuestion ("With any parent"): an opened child Run ends when its parent ends, whatever the parent is, not only when the parent is a supervised agent. Closing a grouping Run must end the Runs opened under it.

THE CODE DOES NOT DO THIS YET (checked at 8b0fbbc4): only the children inside a process end with the Run that owns it (`domain/runs/ops.rs`, `close`), and a child of a Run that owns no process outlives it. docs/runs.md and docs/announce.md describe the code as it is. The fix is tracked as an open intent.

Ruled by Islam on 2026-11-30 and unchanged:
1. By default the inactivity sweep covers only wire Runs: depth `wire`, no Lease. Opened children are never swept by default; they end when closed or when their parent ends.
2. The sweep scope is an operator setting: `wire` (the default) or `wire-and-children` (also opened children with no Lease).
3. The two windows are operator settings: idle-to-silent (default 15 min) and silent-to-end (default 60 min), stored in the host's settings and read and changed from the CLI. 0, or a window shorter than the sweep interval, is refused.
4. When the sweep marks a Run `silent`, it raises a `going-silent` Anomaly that names when the Run will end. It shows in `hekma ps`, `run show`, the event stream and as an OTLP counter, and clears when the Run returns to `active`. There is no heads-up before the Run goes silent.

Corrections to details of the old text: the schema-20 upgrade now seeds `last_activity_at` with the upgrade time (dec-x24ngk), and a `silent` Run under a latched `pause` is spared while still showing the end time, a known open item in deferred-work.md.
