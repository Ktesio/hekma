+++
id = "int-mpr0nt"
kind = "intent"
title = "Deferred: A new announced or wire child started held only when its direct parent was held, not when a Run a..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A child created under a Run held from fur... 39075ff5#9f99bea0"
+++

A child created under a Run held from further up started active (review of PR #513). source_spec: docs-port findings item 25, review of PR #513 summary: A new announced or wire child started held only when its direct parent was held, not when a Run above it held it (or its parent was a running agent's Run with a hold of its own). evidence: crates/hekma-engine/src/domain/runs/announce.rs, crates/hekma-engine/src/domain/runs/wire.rs. resolved: both start held under a held parent, a parent with a hold of its own, or any held_ancestor; test a_child_opened_under_a_running_agent_an_operator_holds_starts_held; SM-7's audit test pins the cascade's parent-paused/parent-resumed status events as consequences, not actions 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
