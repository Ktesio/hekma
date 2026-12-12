+++
id = "int-bbmrrd"
kind = "intent"
title = "Deferred: run_verb_target words its agent way out from the Run's instance"
created = "2026-12-12"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@With no hosting agent, a lifecycle verb's... cedbddab#989bd6a8"
+++

With no hosting agent, a lifecycle verb's refusal says "pause/stop the agent that hosts it" with no command. source_spec: docs-port findings item 32 (point 5 review, intent int-q6gcv0) summary: run_verb_target words its agent way out from the Run's instance; a Run with no hosting agent (a keyless root, an observed Run) has none, so the refusal ends "or pause the agent that hosts it, or end the Run with hekma run close <run>" and names an agent no command can reach. This predates the fix and was left as it was. evidence: host in run_verb_target (crates/hekma-engine/src/domain/runs/verbs.rs), the None arm. Found in review.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
