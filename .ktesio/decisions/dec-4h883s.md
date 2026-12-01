+++
id = "dec-4h883s"
kind = "decision"
title = "Stale not-yet strings in the CLI now describe the live behaviour"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/runs/verbs.rs", "crates/hekma/src/lib.rs", "crates/hekma/src/cli/binding.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 12/16 (stale strings). Messages now say what is true: the pause/stop/resume/drain refusal on a Run whose calls do not pass through the metering proxy (an observed Run, or an announced child with no wire path) says there is nothing to hold or refuse, with "an observed" for the article; the lifecycle verbs' help describes the live wire verbs; `binding route add` points to `hekma reroute`; the binding's custodied-key note and help describe the live custody; `run open --breach-action` lists warn, pause, stop and block (the last three when the calls pass through the proxy). Left to the docs group: the docs lines that repeat the stale wording (commands.md binding custody and route lines, the --breach-action row, control-api.md route line, metering-proxy.md routes line).
