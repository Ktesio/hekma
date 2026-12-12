---
title: GitHub Copilot CLI
description: 'GitHub Copilot CLI under Hekma — ACP via its --acp server mode; run-verified at 1.0.126-2 (2026-12-12), with context-grain-only metering.'
---

# GitHub Copilot CLI

GitHub's Copilot CLI ships an ACP server mode (`copilot --acp`), so it runs
under Hekma's built-in `--kind acp` adapter with no per-agent adapter work.
It uses the Copilot CLI's own sign-in (`copilot login`); a run needs no
other credential. Registered, started, driven through a full prompt turn,
paused, resumed and stopped here on 2026-12-12, at `1.0.84-4` and again at
`1.0.126-2`.

**It updates itself.** The Copilot CLI installs newer releases on its own,
in the background: on this machine it moved from `1.0.84-4` to `1.0.126-2`
between two runs on the same day, with no command from the operator. The
version that answers is the one in its `initialize` reply
(`agentInfo.version`, kept in the instance's `agent.log`), not necessarily
the one you installed. A pin here is only as good as the moment it was
taken.

## Register

```bash
hekma agent register my-copilot --kind acp
hekma agent config set my-copilot acp.command "copilot"
hekma agent config set my-copilot acp.args "--acp"
hekma agent start my-copilot
```

`--acp` is the spelling `copilot --help` lists ("Start as Agent Client
Protocol server"). `1.0.126-2` also takes `--acp --stdio`, the spelling
this page documented before; stdio is the default transport either way.

## Honesty table

The `pause` and `interaction` levels below are the `acp` builtin's own
code-declared Capability Declaration — identical for every ACP agent and
proven by the conformance kit against a scripted contract twin; they are not
per-agent promises. The metering rows are what the pinned real-agent run
actually showed.

| Surface | Value | Evidence class |
|---------|-------|----------------|
| `pause` | `guaranteed` (linux), `guaranteed` (macos), `best-effort` (windows) | `contract-validated` |
| `interaction` | `guaranteed` (all OSes) | `contract-validated` |
| Metering source | `self-reported` | `contract-validated` |
| Billing-grade tokens | `—` — no billing-grade usage in the ledger — tiers attempted: observed: not-configured; sentinel: no-lines-seen; context usage reported (ACP usage_update is context-grain, never billed). The agent wrote no `KTESIO_USAGE` sentinel lines (and the upstream documentation, as read on 2026-10-23, names no base-URL override). It reports per-turn token counts inside its `session/prompt` RESULT (`inputTokens`, `outputTokens`, `cachedReadTokens` and others) — outside the v1 billing tiers, so they bill nothing | `run-verified` |
| Context usage | the agent sends a `usage_update` (`used` and `size`, no cost) during each turn, and it surfaces under `acp_context_usage` — context-grain, never billed. The turn smoke asserts it in the engine that holds the connection; `hekma agent show` and `list` cannot show it yet (see below) | `run-verified` |

**What `hekma agent show` says today.** The CLI's `show` and `list` read
the state directory with their own engine, while the agent's live ACP
connection is held by the local Service Host. So, run from the CLI, the
`ACP context usage` row reads `— (no usage_update reported this session)`
and the notice says `no context usage reported`, even after the agent has
reported one. The Service Host holds the figure: its own read
(`GET /v0/instances/<name>` on the [Control API](../control-api.md))
carried `acp_context_usage` and `context usage reported` in the Claude Code
run of the same day. This is a known Hekma defect, recorded for a fix.

## Validation status

- **Upstream stability:** preview (the ACP server mode is in public preview
  upstream since 2026-01-28, per the upstream documentation as read on
  2026-10-23).
- **Evidence class:** `run-verified` — on macOS, with a `hekma` built from
  main: `register` → `config set` → `start` (the `initialize` and
  `session/new` handshake, a few seconds) → `send` "Reply with the single word
  ok." → the reply `ok` retained in the log and the turn ended with
  `stopReason: end_turn` (about 5 s) → `show --json` → `list` → `pause`
  (`paused`) → `resume` (`running`) → `stop` (`stopped`). The repo's
  real-agent smoke and opt-in turn-completion smoke pass against it.
- **What the agent sends that the engine does not use:** `authMethods` in
  `initialize`, session modes and config options in `session/new`, and the
  `config_option_update` and `session_info_update` session updates. The
  engine counts each of those updates, says so on stderr
  (`unhandled session update '…' was counted and skipped`), and the turn
  goes on.
- **Validated against:** `1.0.126-2` (2026-12-12; the same journey also
  ran at `1.0.84-4` earlier that day). The evidence and the
  smoke tests are recorded in [Supported Agents](../agents.md).

## PATH requirement

The launch's `exec` is the bare word `copilot`, resolved through the
operator's `PATH` at start. Hekma does not bundle, install, or pin the
Copilot CLI binary — you install it (per GitHub's own docs), keep it on the
`PATH` of the environment `hekma` runs in, and `hekma agent start` resolves
it like any other program. A start whose `copilot` cannot resolve fails with
the engine's launch-failure diagnostic naming the executable.

## Re-validation duty

The ACP server mode is a preview surface and can change or disappear in any
upstream release; the pin above is a stale-the-moment-it-is-written snapshot
by design. Re-validate against your installed version before relying on
agent-specific behavior, and move the pin forward with fresh evidence —
[the re-validation duty](../agents.md#the-re-validation-duty) states the
full obligation, including the contract's honor-system duties that no
automated section can prove.
