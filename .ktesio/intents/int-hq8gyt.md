+++
id = "int-hq8gyt"
kind = "intent"
title = "Deferred: On Windows, a DETACHED agent ends up holding its spawning kt command's stdio pipe write-ends"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-epic-12-durable-det...~6#43772316"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md (story 12-1, triaged 2026-09-15 from the windows-latest CI hang) summary: On Windows, a DETACHED agent ends up holding its spawning kt command's stdio pipe write-ends — any script that CAPTURES kt agent start --detach output (pipes) blocks until the agent exits; interactive terminals are unaffected (no pipes). evidence: the CLI detach test's forensic harness (agent_cli.rs run_kt_agent_bounded, 56ee766) proved kt EXITS (~1s, try_wait Ok(Some)) while its stdout/stderr pipes never EOF; std's spawn is documented to restrict inherita...

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
