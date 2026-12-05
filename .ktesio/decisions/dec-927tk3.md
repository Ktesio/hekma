+++
id = "dec-927tk3"
kind = "decision"
title = "A lowered ceiling bites at once on a Run with no agent too"
created = "2026-12-05"
links = ["implements:int-h3gjqz"]
paths = ["crates/hekma-engine/src/domain/runs/limits.rs"]
tags = ["docs-port", "ruling", "metering"]
+++

Islam's ruling 2026-12-05 (docs-port item 27, from the latch fix's review): change the code. A ceiling lowered to or below a Run's usage breaches at once for a Run with an agent (supervised here); for a Run with no agent of its own (a binding's Run) it fired only when its next proxied call committed, so one more call was forwarded and billed, against commands.md, policies.md and control-api.md ("breaches at once"). Now the same breach-at-once evaluation runs for a Run with no agent (the pipeline already evaluates such Runs with no instance name), in the latch-fix PR. Rejected: document that it waits a call. Companion ruling: the CLI confirms a change that bites at once (separate decision).
