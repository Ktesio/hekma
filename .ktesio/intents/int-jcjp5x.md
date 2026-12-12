+++
id = "int-jcjp5x"
kind = "intent"
title = "hekma agent show and list say no context usage while the host holds one"
created = "2026-12-12"
links = ["depends_on:int-sw2kgm"]
paths = ["crates/hekma/src/cli/agent.rs", "crates/hekma-engine/src/engine.rs"]
tags = ["acp", "bug", "deferred", "status-open"]
+++

Problem: found by the real-agent runs of intent int-sw2kgm (2026-12-12). `hekma agent show` and `list` (text and `--json`) open their own read-only engine, while a started agent's live ACP connection lives in the local Service Host. The context-usage figure (`acp_context_usage`) and the sentinel lines-seen fact are that connection's in-memory state, so the CLI never sees them: for an agent that has sent `usage_update`, the CLI prints `ACP context usage — (no usage_update reported this session)` and the gap notice says `no context usage reported`. Both are false. The Service Host's own read (`GET /v0/instances/{name}`) carries `acp_context_usage` and `context usage reported`. Seen with GitHub Copilot CLI 1.0.84-4 and 1.0.126-2 and with Claude Code through claude-agent-acp 0.117.1; the captures are in the PR of int-sw2kgm. Not fixed there: the fix makes read-only commands consult the host, a read-path design change. docs/commands.md and docs/agents.md name it as a known defect until then.

Acceptance checks:
ac1: Given an acp agent the Service Host supervises that has sent a `usage_update`, when `hekma agent show <name>` (text and `--json`) or `hekma agent list` (text and `--json`) runs, then it shows the figure and the gap notice says `context usage reported`, as the host's `GET /v0/instances/{name}` does.
ac2: Given no answering host, then the CLI does not claim that no usage_update was reported; it says the figure cannot be read from this process.
ac3: docs/commands.md and docs/agents.md drop the known-defect note.
