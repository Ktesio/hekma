+++
id = "int-0psmms"
kind = "intent"
title = "Deferred: a resume of an agent words what parks its own Run only"
created = "2026-12-12"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A hold on a Run inside the agent (not its... f5caa82c#c1b7a0d5"
+++

A hold on a Run inside the agent (not its own Run) is not mentioned when the agent resumes. source_spec: docs-port findings item 32 (point 2 review, intent int-fm79jv) summary: a resume of an agent words what parks its own Run only. An Operator hold on a Run inside the agent (a child opened under it) still parks that Run's calls, and the answer says nothing of it. Left as is: the ruling covers the agent's own Run, and hekma run show on the inner Run says it is held. evidence: Engine::agent_parking in crates/hekma-engine/src/engine.rs reads the agent's own Run only. Found from code only.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
