+++
id = "int-ej3mxv"
kind = "intent"
title = "Run-verify Copilot CLI, Claude Code and Gemini CLI under the acp kind"
created = "2026-12-12"
supersedes = ["int-sw2kgm"]
paths = ["crates/hekma-engine/tests/acp_lifecycle.rs", "docs/adapters.md", "docs/adapters", "docs/agents.md", "docs/testing.md"]
tags = ["adapters", "acp", "verification", "status-done"]
+++

Problem: in the adapter gallery (docs/adapters.md) GitHub Copilot CLI, Claude Code and Gemini CLI are still at the evidence class `characterized`: written from upstream docs and never run here. Only Hermes and opencode are `run-verified`. Islam's goal of 12 December 2026: verify and evidence Copilot, Claude and Gemini, then update the docs and cut a release.

Acceptance checks:
ac1: Given GitHub Copilot CLI on PATH, when it is registered under `--kind acp` with its ACP flag and driven by a hekma binary built from main (register, config set, start, one prompt turn, show --json, list, pause, resume, stop), then each step's output is captured, the turn completes with the reply retained, and its gallery page carries the evidence class the run proves, the version pin and the date.
ac2: Given Claude Code through a pinned third-party ACP adapter run through mise, when driven the same way, then the same holds, and the page names the adapter package and version and says again that it is a third-party supply-chain choice.
ac3: Given Gemini CLI run through mise, when driven the same way on a machine with no Gemini login, then the `-32000` refusal at `session/new` is captured and the page records it as registered, launched and handshaken but not turn-verified, with its turn rows kept `characterized`.
ac4: Given the real-agent smokes, then Copilot and Claude Code have skip-unless-present smokes, every agent that completed a turn here has an opt-in turn-completion smoke (`HEKMA_TEST_REAL_AGENT_TURNS=1`), the Gemini smoke tries the flag spelling the current CLI documents first, and CI stays deterministic and network-free.
ac5: Given the docs, then the gallery table and its count sentence, the three pages' honesty tables (flag spelling, metering, context usage), docs/agents.md pins, the docs/testing.md smoke list, the README, CHANGELOG.md and docs/RELEASE_NOTES.md match the runs, and check_docs and the gallery drift guards pass.
