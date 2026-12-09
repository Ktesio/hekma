+++
id = "dec-73s5jf"
kind = "decision"
title = "The disposition gate is the reach test: wire path, Lease or active Run Key, and an observed Run only with a wire..."
created = "2026-12-09"
links = ["depends_on:int-n64eqj"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/verbs.rs"]
tags = ["runs"]
source = "int-n64eqj build, 2026-12-09"
+++

...path or a Run Key

Islam ruled on 2026-12-09 (item 28.1) that hold, release, reject and reroute work on any Run whose calls reach the metering proxy, not only a Run with a wire path.

- gate() uses the test the sweep and hold_beneath use (RunRecords::reaches_proxy: wire path, Lease or an active Run Key). One exception: an `observed` Run counts only with a wire path or an active Run Key, because the Lease an observed Run holds from telemetry is a heartbeat, not a way to the proxy; holding such a Run would answer success and park nothing (surfaced-not-silent). An endpoint announce's Run holds a Run Key from the start, so it can be held before its first call.
- The four verbs share the gate. Reject and reroute act on a call at the proxy, so they work wherever the call reaches it; reroute needs only a stored route (and the custody-origin rule), not a wire path.
- verb x depth table: `announced (no wire)` and `supervised (no wire)` are "honored while the Run reaches the proxy (an active Run Key or a Lease); otherwise refused, naming why". A self-reported agent's launch always issues a Run Key, so its own Run reaches the proxy. `observed` stays "fails fast", unless a Run Key was issued.
- `hekma hold|release|reject|reroute --dry-run` plans through Engine::plan_disposition, the same gate as the act.
- Not changed: the lifecycle verbs on a Run that owns no process (`agent pause|resume|stop|drain <run id>`, disposition_for) still need a wire path; recorded in the deferred-work ledger.
