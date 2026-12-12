+++
id = "int-xne1bw"
kind = "intent"
title = "Deferred: the row of an agent's own Run, resumed as the agent, words only the agent's budget latch (parked_..."
created = "2026-12-12"
supersedes = ["int-f8z7jp"]
tags = ["bmad", "deferred", "status-done", "state-by-hand"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A resumed agent's own Run that an Operato... 0830c195#63e69dd3"
+++

A resumed agent's own Run that an Operator hold still parks answers resumed with no still_parked. source_spec: docs-port findings item 31 (point 1 review, intent int-sm5vxj) summary: the row of an agent's own Run, resumed as the agent, words only the agent's budget latch (parked_after_resume). A hold on that Run through its Run Key, or on a Run above it, still parks its keyed calls, and the row says nothing of it. The single-Run route and the set route answer the same. evidence: act_one and parked_after_set in crates/hekma-host/src/control/routes.rs (the agent branches); Engine::parked_after_resume. Found from code only.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at dbe434c8ac74
