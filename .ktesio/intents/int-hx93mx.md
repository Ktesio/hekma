+++
id = "int-hx93mx"
kind = "intent"
title = "Deferred: an agent whose stop failed (StopResult::Failed) survives a normal stop: the host prints NOT stopp..."
created = "2026-12-10"
tags = ["bmad", "deferred", "status-done"]
source = '_bmad-output/implementation-artifacts/deferred-work.md@hosting.md said a normal stop "left no ag... 9559f461#a0deda6b'
+++

hosting.md said a normal stop "left no agent running". source_spec: docs-port findings item 28 (point 4, intent int-jt96q3) summary: an agent whose stop failed (StopResult::Failed) survives a normal stop: the host prints NOT stopped … it may still be running and exits 0, and a detached agent can outlive the host for the next host to adopt. evidence: crates/hekma-engine/src/shutdown.rs (stop_one, the roll-up after two passes), crates/hekma-host/src/drain.rs. resolved: hosting.md, commands.md and troubleshooting.md say so. 2026-12-09

Deferred from: From the docs-port findings, item 28 (Websites & Content, ktesio.dev TODO, checked at 86b9cdd and cc2c7748) — 2026-12-09
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46b1cb314225
