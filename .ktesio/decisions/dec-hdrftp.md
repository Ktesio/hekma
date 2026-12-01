+++
id = "dec-hdrftp"
kind = "decision"
title = "Detached adoptions are counted in runs_adopted and named in the notice"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/engine.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Item 24. A start that adopted only detached agents recorded no event and its notice said nothing: a silent gap under the "surfaced, not silent" pattern. Chosen: count them. `HostRecovery` gains `detached` (kept, never in the cleanup list, so a detached start is still never stopped); `runs_adopted` includes them; the event is recorded when only detached agents were adopted; the started notice names them. Event shape unchanged (counts only). Consequence: after any normal restart of a host with a detached agent, a recovery event is recorded; that is the true statement that the host reconnected to it. Test: shim_supervision.rs and the recovery_note unit test.
