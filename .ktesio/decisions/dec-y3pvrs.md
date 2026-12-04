+++
id = "dec-y3pvrs"
kind = "decision"
title = "The sweep never takes a Run whose calls are paused or held"
created = "2026-12-03"
paths = ["crates/hekma-engine/src/store/runs_sqlite.rs", "crates/hekma-engine/src/domain/runs", "crates/hekma-engine/src/metering", "docs/announce.md", "docs/runs.md", "docs/metering-proxy.md"]
tags = ["docs-port", "ruling", "sweep", "enforcement"]
+++

Islam's ruling 2026-12-03 (docs-port item 25, "a pause-held Run can be swept"): change the code. Today only status `held` is exempt from the sweep, so: (1) a wire Run whose breach latched under Breach Action `pause` stays `active`, its parked client gives up, the Run goes silent after the idle window and ends after the silent window with keys revoked, and the identity's next call opens a fresh Run with a fresh per-run budget: the pause lifts with no Operator decision; (2) the existing wire children of a Run an Operator holds keep `active` and are swept; (3) a child already `silent` when its supervised agent is paused stays silent and is ended. Now: a pause or hold set by an Operator or a budget stays until someone lifts it. The sweep skips any Run under a hold or breach-pause latch on itself or an ancestor; a hold cascades to existing wire children as the pause cascade does; the pause cascade includes silent children. Enforcement code: AI-55 two-pass review. Rejected: document that only `held` protects a Run.
