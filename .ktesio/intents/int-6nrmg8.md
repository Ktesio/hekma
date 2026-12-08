+++
id = "int-6nrmg8"
kind = "intent"
title = "Deferred: the --detach notice, start --help, docs/commands.md, the Control API start body and docs/hosting...."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A detached agent was said to survive any ... 71cb39c8#72107666"
+++

A detached agent was said to survive any host exit; a normal host stop ends it. source_spec: docs-port findings item 26 (bug 2; ruling dec-frg4th) summary: the --detach notice, start --help, docs/commands.md, the Control API start body and docs/hosting.md said a detached agent keeps running even if the host exits. A normal stop (SIGTERM/SIGINT) drains it like any other agent; only a crash or kill, or a Shim with Handoff Mode on, leaves it running. evidence: reproduced on main 51d06bc7 (no Shim: stopped; Shim without Handoff: stopped; Shim + Handoff on: released); Engine::shutdown drains every live row, detached ones included. resolved: notice, help and docs say what really happens (Islam's ruling 2026-12-03: docs, not code); test start_detach_survives_the_command_exit_and_the_next_command_stops_it pins the new notice 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
