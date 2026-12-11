+++
id = "int-sfsg9x"
kind = "intent"
title = "Deferred: runs.md said every acting verb fails fast on an observed Run"
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Docs and a doc comment kept the old behav... 3c1144a0#4171e329"
+++

Docs and a doc comment kept the old behaviour for observed Runs, refusals and a failed stop. source_spec: docs-port findings item 30 (point 4) summary: runs.md said every acting verb fails fast on an observed Run; control-api.md and set_disposition's comment said a refusal names the depth; control-api.md and commands.md said a normal host stop stops a detached agent, with no word of a failed stop. evidence: crates/hekma-engine/src/domain/runs/dispositions.rs (needs_reach, gate). resolved: all say what the code does. 2026-12-11

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46e11f9be084
