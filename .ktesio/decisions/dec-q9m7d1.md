+++
id = "dec-q9m7d1"
kind = "decision"
title = "Lease sweep scope: wire Runs by default, operator-set scope and windows, a going-silent Anomaly"
created = "2026-11-30"
paths = ["crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/runs/lease.rs", "docs/announce.md", "docs/runs.md", "docs/hosting.md"]
tags = ["leases", "sweep", "docs-port-findings"]
source = "Islam, 2026-11-30, via session local_cc82da01"
+++

Ruled by Islam on 2026-11-30, relayed by the Hekma codebase review session. This settles finding 4 of the hekma.ktesio.dev docs ports (ktesio.dev TODO.md, Upstream item 14).

Context: `SWEEP_INACTIVE_SQL` swept every open Run that isn't process-owning and has no Lease. Child Runs opened through `POST /v0/runs` have no `last_activity_at` until their first call or heartbeat. After that they went silent after 15 idle minutes and ended 60 minutes later, with their keys revoked, even while their supervised parent was still running. Schema v20 seeds `last_activity_at = updated_at` for every open Run, so every child open at upgrade went silent at the first sweep. The 23-2 spec names only wire Runs (a binding's Run, splits, hint children, the unattributed Run) and Lease-holding announced Runs.

Decision:
1. By default the inactivity sweep covers only wire Runs: depth `wire`, no Lease. Opened children are never swept by default; they end when closed or when their parent ends. With that scope, the v20 seed silences only stale wire Runs, as intended.
2. The sweep scope is an operator setting: `wire` (the default) or `wire-and-children` (also opened children with no Lease).
3. The two windows are operator settings: idle-to-silent (default 15 min, `WIRE_INACTIVITY_SECS`) and silent-to-end (default 60 min, `SILENT_WINDOW_SECS`). They are stored in the host's settings and read and changed from the CLI. The defaults don't change. Values that make no sense are refused: 0, or a window shorter than the sweep interval.
4. When the sweep marks a Run `silent`, it raises a `going-silent` Anomaly that names when the Run will end. The Anomaly shows in `hekma ps`, `run show` and the event stream, and as an OTLP counter. It clears when the Run returns to `active`. There is no heads-up before the Run goes silent.

Tests: a table test pinning which depths the sweep reads under each scope; the settings' refusals; the Anomaly's raise and clear. The docs change in the same PR.
