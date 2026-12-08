+++
id = "int-df9d4r"
kind = "intent"
title = 'Deferred: Newly reachable through the hold cascade: held_by_parent chose "resume the agent" for any process...'
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The refusal to release a child under a ru... 87a7f03a#e562daa2"
+++

The refusal to release a child under a running agent's held Run said to resume the agent (review of PR #513). source_spec: docs-port findings item 25, review of PR #513 summary: Newly reachable through the hold cascade: held_by_parent chose "resume the agent" for any process-owning ancestor, which does nothing when the agent runs and its Run is held. The remedy also named hekma run release, which is not a command. evidence: crates/hekma-engine/src/domain/runs/verbs.rs (held_by_parent). resolved: "resume the agent" only for a paused agent's Run, "release it (hekma release <run-id>)" otherwise; the_held_by_parent_refusal_names_the_verb_asked_and_the_ancestor extended 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
