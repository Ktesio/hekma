+++
id = "int-693y2e"
kind = "intent"
title = "Pin the fanout exit mapper's AgentNotFound own-class arm"
created = "2026-11-30"
paths = ["crates/hekma/src/cli/fanout.rs"]
tags = ["coverage"]
+++

Problem: the fanout exit mapper's `reclassed()` path has an own-class arm for a partial-failure summary whose first refusal was an `AgentNotFound`: the summary keeps that class instead of folding into the broader NotFound family's `RunNotFound`. Folding would keep exit code 3 while silently changing the summary's class. The existing reclass loop only pins exit codes, so this arm had no test of its own — a lone coverage-census miss beside a 21x-hit guard.

Acceptance checks:
ac1: `cargo test -p hekma --lib an_agent_not_found_first_refusal_keeps_its_own_class_in_the_summary` passes — the reclass result stays `AgentNotFound`, carries the summary message, and classifies as exit code 3.

Scope: tests only, `crates/hekma/src/cli/fanout.rs`. No production change.
