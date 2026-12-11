+++
id = "int-99nk6c"
kind = "intent"
title = "Deferred: pause, stop and drain on a Run inside an agent someone had already paused said the process keeps ..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A child of an already paused agent was to... a49dc01d#9a3ebf22"
+++

A child of an already paused agent was told the process keeps running. source_spec: docs-port findings item 29 (point 1, found on the way; review of int-0fwpsp) summary: pause, stop and drain on a Run inside an agent someone had already paused said the process keeps running, but a paused process is not running. The single-Run note said the same. evidence: a_run_inside_a_paused_agent_is_never_told_the_process_keeps_running (crates/hekma/tests/hold_cli.rs) failed before the fix with paused (agent capped; its model calls; the process keeps running). resolved: the rows and the note say it for a Run inside an agent only while that agent is running (dec-vny56y). 2026-12-10

Deferred from: From the docs-port findings, item 29 (point 1, intent int-0fwpsp, ruling dec-vny56y) — 2026-12-10
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
