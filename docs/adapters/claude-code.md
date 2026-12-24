---
title: Claude Code
description: 'Claude Code under Hekma — through the third-party claude-agent-acp adapter (run-verified at 0.117.1 on 2026-12-12); Hekma ships no such adapter, and the supply-chain decision is the operator''s.'
---

# Claude Code

Claude Code can run under Hekma in two ways:

1. **Native first-party `--kind claude` adapter (zero third-party wrapper):**
   drives the `claude` CLI directly in streaming NDJSON mode
   (`claude -p --input-format stream-json --output-format stream-json --verbose`),
   automatically sets `ANTHROPIC_BASE_URL` (and `ANTHROPIC_API_KEY` under key
   custody), persists the Claude `session_id` across restarts (`--resume`),
   captures self-reported usage when not proxy-metered, and supports
   `hekma agent start <name> --open`:

   ```bash
   hekma agent register my-claude --kind claude \
     --set provider.upstream=https://api.anthropic.com \
     --set provider.api_key=secret:ANTHROPIC_API_KEY
   hekma agent start my-claude
   ```

   Override the executable path with `claude.command` if `claude` is not on
   `PATH`, or run with `provider.custody=off` and no `provider.api_key` to
   meter a Claude subscription sign-in through the proxy without key custody.

2. **Third-party ACP adapter (`--kind acp` via `claude-agent-acp`):**
   integrates through a third-party ACP adapter that wraps the Claude Agent SDK
   and speaks ACP v1 on its behalf. Hekma ships no such adapter — treat any
   third-party one as its own supply-chain decision (see
   [Supported Agents](../agents.md#acp-agents---kind-acp)).

The adapter run here is the npm package
`@agentclientprotocol/claude-agent-acp` at `0.117.1`, whose executable is
`claude-agent-acp`. It is the renamed successor of
`@zed-industries/claude-code-acp` (executable `claude-code-acp`), which
npm now marks deprecated. Neither is Anthropic's or Hekma's: vet the
package, pin an exact version, and re-vet it when you move the pin.

## Install and register

Install the adapter at an exact version and keep it on `PATH`, for example
with npm (`npm install -g @agentclientprotocol/claude-agent-acp@0.117.1`)
or with a version manager such as mise. The adapter needs Node.js 22 or
newer (its `engines` field). It runs
the Claude Code that ships inside it (the Claude Agent SDK's native binary:
Claude Code `2.1.341` in `0.117.1`), not the `claude` on your `PATH`, unless
`CLAUDE_CODE_EXECUTABLE` names another one; the adapter's own error message
asks for `2.1.328` or newer there. It uses the Claude Code sign-in already
on the machine: an API key or a claude.ai login (the run here used a
claude.ai subscription login).

**Which account pays.** Every prompt is billed to that sign-in. Whether a
claude.ai consumer plan (Free, Pro, Max or Team) may be used through a
third-party integration is a question of Anthropic's terms, which the
operator should check before relying on it. The adapter itself carries a
guard for integrations that must not bill such a plan: started with
`--hide-claude-auth` (set it with `acp.args`), it hides the claude.ai login
method and refuses every session and turn a consumer plan would pay for,
leaving API keys and Claude Enterprise. That flag was not exercised here.

```bash
hekma agent register my-claude-code --command claude-agent-acp
hekma agent start my-claude-code
```

The adapter needs no arguments. Pass any your chosen adapter documents via
`acp.args`.

## Honesty table

The `pause` and `interaction` levels below are the `acp` builtin's own
code-declared Capability Declaration — identical for every ACP agent and
proven by the conformance kit against a scripted contract twin; they are not
per-agent promises. The metering rows are what the pinned real-agent run
actually showed, except the engine-observed tier, which was not run.

| Surface | Value | Evidence class |
|---------|-------|----------------|
| `pause` | `guaranteed` (linux), `guaranteed` (macos), `best-effort` (windows) | `contract-validated` |
| `interaction` | `guaranteed` (all OSes) | `contract-validated` |
| Metering source | `self-reported` | `contract-validated` |
| Billing-grade tokens | `—` — no billing-grade usage in the ledger — tiers attempted: observed: not-configured; sentinel: no-lines-seen; context usage reported (ACP usage_update is context-grain, never billed). The adapter wrote no `KTESIO_USAGE` sentinel lines. It reports per-turn token counts inside its `session/prompt` RESULT (`inputTokens`, `outputTokens`, `cachedReadTokens`, `cachedWriteTokens`) — outside the v1 billing tiers, so they bill nothing | `run-verified` |
| Engine-observed tier | not run. The `acp` kind hands its metering base URL to the agent as `OPENAI_BASE_URL`, while Claude Code reads `ANTHROPIC_BASE_URL`; and an `engine-observed` start of a supervised agent is refused unless Hekma holds its provider key (`provider.api_key` as a `secret:NAME`). A Claude subscription sign-in has no API key to hold, so with one this tier cannot run; with an Anthropic API key and a wrapper that copies `OPENAI_BASE_URL` into `ANTHROPIC_BASE_URL` it is plausible — a hypothesis, unproven here | `characterized` |
| Context usage | the adapter sends `usage_update` (`used`, `size` and, at the turn's end, an agent-reported `cost` in USD) during each turn, and it surfaces under `acp_context_usage` — context-grain, never billed. When the local Service Host is running, `hekma agent show` and `list` passively overlay the live figure from the host | `run-verified` |

**What `hekma agent show` says.** When the local Service Host supervises the
agent, `hekma agent show` and `list` passively read the live
`acp_context_usage` (for example `used` 52896 of `size` 1000000, with its
cost) and updated `usage_gap` notice from the host without auto-starting
one. When no host is running, the CLI falls back to its read-only state
directory view.

**The retained log holds the account.** The adapter sends its own
notifications outside the protocol's session updates (`_auth/status_update`,
`auth/status_update`, `quota/status_update`). The engine counts each one as
an unhandled update, says so on stderr, and the turn goes on; but the raw
lines stay in the instance's `agent.log`, and the auth-status ones carry the
signed-in account's email address and plan. Treat that log as personal
data.

## Validation status

- **Upstream stability:** third-party adapter (the ACP surface is an
  independently maintained wrapper around the Claude Agent SDK, outside
  Anthropic's own release cycle and outside this repository's; it ships
  several releases a week).
- **Evidence class:** `run-verified` — on macOS, with a `hekma` built from
  main and the adapter run through mise: `register` → `config set` →
  `start` (the handshake, about 7 s, most of it the SDK starting) → `send`
  "Reply with the single word ok." → the reply `ok` retained in the log and
  the turn ended with `stopReason: end_turn` → `show --json` → `list` →
  `pause` (`paused`) → `resume` (`running`) → `stop` (`stopped`). The
  repo's real-agent smoke and opt-in turn-completion smoke pass against it.
- **What the agent sends that the engine does not use:** the
  `session_info_update` session update and the three notifications above,
  each counted and named on stderr.
- **Validated against:** `@agentclientprotocol/claude-agent-acp` `0.117.1`,
  bundling Claude Code `2.1.341` (2026-12-12). The evidence and the smoke
  tests are recorded in [Supported Agents](../agents.md).

## PATH requirement

The launch's `exec` is the bare word `claude-agent-acp`, resolved through
the operator's `PATH` at start. Hekma does not bundle, install, or pin the
adapter (or Claude Code) — you install whichever adapter you choose, vet it
yourself, keep it (and the Node.js it runs on) on the `PATH` of the
environment `hekma` runs in, and `hekma agent start` resolves it like any
other program. A start whose `claude-agent-acp` cannot resolve fails with
the engine's launch-failure diagnostic naming the executable.

## Re-validation duty

A third-party adapter can drift independently of both Claude Code and this
repository; the pin above is a stale-the-moment-it-is-written snapshot by
design. Re-validate your adapter + Claude Code combination before relying
on agent-specific behavior, and move the pin forward with fresh evidence —
[the re-validation duty](../agents.md#the-re-validation-duty) states the
full obligation, including the contract's honor-system duties that no
automated section can prove.
