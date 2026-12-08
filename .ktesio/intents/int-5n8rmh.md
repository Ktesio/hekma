+++
id = "int-5n8rmh"
kind = "intent"
title = "Deferred: On Windows, a DETACHED agent ends up holding its spawning kt command's stdio pipe write-ends"
created = "2026-12-08"
supersedes = ["int-kjrj0t"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@On Windows, a DETACHED agent ends up hold... 357c4b1b#596484ed"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md (story 12-1, triaged 2026-09-15 from the windows-latest CI hang) summary: On Windows, a DETACHED agent ends up holding its spawning kt command's stdio pipe write-ends — any script that CAPTURES kt agent start --detach output (pipes) blocks until the agent exits; interactive terminals are unaffected (no pipes). evidence: the CLI detach test's forensic harness (agent_cli.rs run_kt_agent_bounded, 56ee766) proved kt EXITS (~1s, try_wait Ok(Some)) while its stdout/stderr pipes never EOF; std's spawn is documented to restrict inheritance to the child's own three stdio handles (attribute list), so the leak mechanism is unexpected — investigate (suspects: the Stdio::from(file) inheritable-dup path interacting with the job assignment, or a std behavior change) before fixing (candidates: explicit handle pinning at the Windows detached spawn, or DETACHED_PROCESS when the capture files already carry the output). routed: engine Windows detached-spawn handle handling — next Windows-touching story. resolved: story 15-4 (PR #283 / 800934c, 2026-10-17) — root cause found and fixed: std's default Windows spawn passes NO PROC_THREAD_ATTRIBUTE_HANDLE_LIST while bInheritHandles stays TRUE, and every stdio std provides (Stdio::from(File)/null()/piped()) is created or duplicated INHERITABLE — the detached child inherits the WHOLE inheritable-handle table, including the spawner's own pipe write-ends. The in-repo belief that std restricts inheritance to the child's three stdio handles was FALSE. Fix: the engine clears HANDLE_FLAG_INHERIT on its own three stdio handles around a detached spawn (panic-safe guard). DETACHED_PROCESS alone would NOT fix it (console flags do not touch handle inheritance).

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
