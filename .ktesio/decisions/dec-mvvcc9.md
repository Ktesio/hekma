+++
id = "dec-mvvcc9"
kind = "decision"
title = "Change proposal: ACP Backend Support (any ACP-capable agent as a Hekma backend)"
created = "2026-11-29"
tags = ["bmad", "change-proposal"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-09-19-acp.md#095622fa"
+++

## Section 1 — Issue Summary
**Problem statement.** Hekma's promise is "runs third-party AI agents like services," but today every new agent requires bespoke integration work: a manifest (or a bespoke native builtin), per-agent config mapping, and metering wiring. Meanwhile the industry has converged on an open integration standard — the **Agent Client Protocol (ACP)**, Zed's JSON-RPC-over-stdio "LSP for AI agents" — with Gemini CLI speaking it natively (`--acp`) and Claude Code via the `claude-code-acp` adapter, and client adoption spreading through 2026. Islam's directive: make any ACP-capable agent a Hekma backend with minimal work.

**Issue type:** new strategic requirement / market alignment (not a defect; nothing failed).

**Evidence.**
- ACP is an open standard at v1 ([agentclientprotocol.com](https://agentclientprotocol.com)): JSON-RPC 2.0 over stdio, agents run as the client's subprocesses — exactly Hekma's supervision shape. Handshake = `initialize` (version + capability negotiation) + optional `authenticate`; sessions via `session/new` / `session/prompt` (a turn ends with a stop reason) / `session/cancel` / optional `session/load` (resume, capability-gated); streaming via `session/update` notifications (message chunks, thoughts, tool calls, plans); optional client capabilities: `fs.readTextFile`/`fs.writeTextFile`, a terminal suite, `elicitation`.
- **The protocol exposes NO token-usage or cost data** — verified against the spec overview. This forces the metering decision below (D2).
- PRD alignment is direct: **SM-1** (ratified north star) demands identical core controls across structurally different agents, "fully measured at v1.x when the opencode Adapter ships"; **SM-5** budgets ≤1 person-day to author an adapter for a new agent. A builtin ...

Full text: _bmad-output/planning-artifacts/sprint-change-proposal-2026-09-19-acp.md
