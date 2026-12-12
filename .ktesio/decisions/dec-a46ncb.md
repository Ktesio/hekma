+++
id = "dec-a46ncb"
kind = "decision"
title = "Claude Code is verified through @agentclientprotocol/claude-agent-acp 0.117.1"
created = "2026-12-12"
links = ["implements:int-sw2kgm"]
paths = ["docs/adapters/claude-code.md"]
tags = ["adapters", "acp", "unattended"]
+++

Decision (taken without asking on 2026-12-12, while working on Islam's goal of 12 December 2026 to verify Copilot, Claude and Gemini): Claude Code is run-verified under `--kind acp` through the npm package `@agentclientprotocol/claude-agent-acp` at exactly `0.117.1` (executable `claude-agent-acp`, no arguments), run through mise with its files outside the repo. The gallery names the package and version and says again that the adapter is a third-party supply-chain choice, not Anthropic's or Hekma's.

Why: it is the maintained adapter. The package the gallery named (`@zed-industries/claude-code-acp`, executable `claude-code-acp`) and its intermediate name (`@zed-industries/claude-agent-acp`) are both deprecated on npm with "renamed to @agentclientprotocol/claude-agent-acp". 0.117.1 was the newest non-preview release on 2026-12-12. It bundles Claude Code 2.1.341 through @anthropic-ai/claude-agent-sdk 0.3.341 and runs that one, not the `claude` on PATH, unless CLAUDE_CODE_EXECUTABLE names another (2.1.328 or newer, per the adapter's own message; this machine's 2.1.327 is older).

Options not taken: the unrelated `claude-code-acp` package on npm (executable `cc-acp`, last published 2025-09); the deprecated Zed-scoped names; a preview build (0.117.2-preview.1).
