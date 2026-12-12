+++
id = "dec-83qb66"
kind = "decision"
title = "Gemini CLI stays characterized for turns: its Login with Google was refused"
created = "2026-12-12"
links = ["implements:int-sw2kgm"]
supersedes = ["dec-8xap5g"]
paths = ["docs/adapters/gemini-cli.md", "docs/agents.md"]
tags = ["adapters", "acp"]
+++

Decision (2026-12-12, restating dec-8xap5g): Islam's instruction, relayed by the coordinator the same day, was "Use gemini-cli https://geminicli.com to verify gemini", with Gemini CLI's own sign-in; Islam signed the CLI in with Login with Google. The verification was run under `--kind acp` and does not reach a turn, so the entry stays `characterized` for the turn and metering rows (launch and handshake `run-verified` at 0.73.0) and no Gemini turn smoke is added.

What was found: in ACP mode Gemini CLI 0.73.0 picks its auth method at `session/new` only from `security.auth.selectedType` in its settings, otherwise an API key (or `gateway` with `GOOGLE_GEMINI_BASE_URL`); `GOOGLE_GENAI_USE_GCA` (delivered as `agent.GOOGLE_GENAI_USE_GCA`) is not read there, so `session/new` still answered -32000 under Hekma. System settings must live in root-owned directories, and `GEMINI_CLI_AUTH_OVERRIDE` did not take. With `oauth-personal` selected in the Agent Home's trusted workspace settings, the agent's working directory, `initialize` did not answer within Hekma's 10 s handshake bound. Outside Hekma (a raw ACP probe with another working directory, and `gemini -p`) the same setting met Google's refusal: "This client is no longer supported for Gemini Code Assist for individuals" (no Cloud project set). The user's `~/.gemini/settings.json` was not written or tried; Hekma sends no ACP `authenticate`.

The gallery page documents the API-key path (`agent.GEMINI_API_KEY`) and what happened with Login with Google. What would finish it: a Gemini API key delivered to the agent (`agent.GEMINI_API_KEY`). A Google Cloud project with Login with Google is untried and would still need the selected method that stopped the handshake here.
