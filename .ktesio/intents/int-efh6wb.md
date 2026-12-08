+++
id = "int-efh6wb"
kind = "intent"
title = "Deferred: the proxy parks a call only for an Operator hold or a breach latched under pause (Disposition::ef..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@An agent's pause does not park its Runs' ... e5e7e988#1b3eeabd"
+++

An agent's pause does not park its Runs' calls at the metering proxy. source_spec: docs-port findings item 27 (found on the way; ruled 2026-12-05, decision dec-xq2yp6: the pause SHOULD park them) summary: the proxy parks a call only for an Operator hold or a breach latched under pause (Disposition::effective, read over the open chain by RunSnapshot::disposition_over). An agent's pause acts on its process (SIGSTOP of the process group on Unix) and sets its Runs held, but puts nothing in the snapshot, so a call made with one of its Runs' keys by a process the pause did not stop, or under a best-effort pause (Windows, where the process is not suspended), is forwarded while the agent is paused. docs/metering-proxy.md (#agent-pause) says so until it is built. evidence: crates/hekma-engine/src/domain/runs/snapshot.rs (disposition_over, Disposition::effective), crates/hekma-engine/src/metering/proxy/forward.rs (the hold). Trigger: the separate PR that follows the agent-pause fix (PR #522). resolved: RunSnapshot::disposition_over sets Disposition::agent_paused when the call's Run carries an agent whose open process-owning Run is held (one owner lookup per call, read live, so it covers Runs […] hema-32 step backfills resumed for agents that were not paused; a relaunch re-applies no lifted latch and a later successful pause clears the failed mark; "parked" is claimed when any Run of the agent reaches the proxy; a failed lift never rejects a resume; adoption names a running agent a budget pause parks 2026-12-08. Then: an agent whose only way to the proxy is its launch Run Key is told, conditionally, what would be parked, and a pending latch is said to lift by pause then resume 2026-12-08
(1422 bytes left out here; the whole entry is in _bmad-output/implementation-artifacts/deferred-work.md)

Deferred from: From the docs-port findings, item 27 (Websites & Content, ktesio.dev#110, checked at 6b29bddd) — 2026-12-05
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
