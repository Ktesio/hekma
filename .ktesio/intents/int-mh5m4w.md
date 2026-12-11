+++
id = "int-mh5m4w"
kind = "intent"
title = "Deferred: the set rows of a verb that acted on a Run's model calls carry no instance, and the CLI filled th..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A Selector verb over Runs with no process... 14ee5894#0fe7b9c6"
+++

A Selector verb over Runs with no process printed (agent ?: ?). source_spec: docs-port findings item 29 (point 1) summary: the set rows of a verb that acted on a Run's model calls carry no instance, and the CLI filled the gap with ?: pause, resume, stop and drain, the rows ended by another member, a child of an agent, and an agent whose read-back failed. evidence: crates/hekma/src/cli/lifecycle.rs (render), crates/hekma-host/src/control/routes.rs (act_one, settle); the new tests failed before the fix with Run run_A stopped (agent ?: ?). resolved: the host marks the rows acts_on: "calls" (and agent), and the CLI says what was acted on. 2026-12-10

Deferred from: From the docs-port findings, item 29 (point 1, intent int-0fwpsp, ruling dec-vny56y) — 2026-12-10
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
