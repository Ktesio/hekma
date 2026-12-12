---
title: Gemini CLI
description: 'Gemini CLI under Hekma — ACP via its --acp flag; launch and handshake run here at 0.73.0 (2026-12-12) on a logged-out machine, no prompt turn yet, so the turn and metering rows stay characterized.'
---

# Gemini CLI

Google's Gemini CLI speaks ACP when started with its ACP-mode flag, so it
runs under Hekma's built-in `--kind acp` adapter. It needs a logged-in CLI
(or an API key) before it will open a session — a logged-out `session/new`
answers JSON-RPC `-32000`, and the engine surfaces the code, never the
agent's message.

## Register

```bash
hekma agent register my-gemini --kind acp
hekma agent config set my-gemini acp.command "gemini"
hekma agent config set my-gemini acp.args "--acp"
hekma agent start my-gemini
```

`--acp` is the spelling `gemini --help` documents at `0.73.0`. The older
`--experimental-acp` is still accepted there but marked deprecated; builds
from before `--acp` existed know only `--experimental-acp`.

The CLI reads its credentials the way it does outside Hekma: a Google
sign-in made with `gemini` itself, or an API key in its environment
(`GEMINI_API_KEY` for the Gemini Developer API, or the Vertex AI
variables), or an AI API gateway. Its `initialize` answer lists four
`authMethods`: `oauth-personal`, `gemini-api-key`, `vertex-ai` and
`gateway`.

## Honesty table

The `pause` and `interaction` levels below are the `acp` builtin's own
code-declared Capability Declaration — identical for every ACP agent and
proven by the conformance kit against a scripted contract twin; they are not
per-agent promises. No prompt turn has run here, so the metering rows are
characterized, not run-verified.

| Surface | Value | Evidence class |
|---------|-------|----------------|
| `pause` | `guaranteed` (linux), `guaranteed` (macos), `best-effort` (windows) | `contract-validated` |
| `interaction` | `guaranteed` (all OSes) | `contract-validated` |
| Metering source | `self-reported` | `contract-validated` |
| Launch and handshake | `gemini --acp` launches, answers `initialize` (protocol version 1, with its `authMethods`), and, logged out, refuses `session/new` with `-32000`: the start fails and the instance lands `failed` with `ACP handshake failed: the agent's 'session/new' response was unusable: … error response (code -32000)` | `run-verified` |
| Billing-grade tokens | `—` — no billing-grade usage in the ledger — tiers attempted: observed: not-configured; sentinel: no-lines-seen; no context usage reported (ACP usage_update is context-grain, never billed). No sentinel emission and no base-URL override is documented upstream | `characterized` |
| Context usage | an agent-reported `usage_update` would surface under `acp_context_usage` — context-grain, never billed; whether this agent reports one is unverified here | `characterized` |

## Validation status

- **Upstream stability:** experimental, as characterized on 2026-10-23 from
  the flag spelling `--experimental-acp`. `0.73.0` documents a plain `--acp`
  and deprecates the old spelling, so re-check upstream before leaning on
  the label.
- **Evidence class:** `characterized` for the turn and metering rows, with
  the launch and handshake `run-verified`. On macOS, with a `hekma` built
  from main and the CLI run through mise on a machine with no Gemini
  sign-in and no API key: `register` → `config set` → `start` (the CLI
  launched and answered `initialize`; `session/new` answered `-32000`,
  "Gemini API key is missing or not configured" in the agent's own log) →
  the instance `failed`, and `send` refused because it was not running. No
  prompt turn, pause or resume could run. The repo's real-agent smoke fails
  the same way on such a machine, as documented in
  [Testing](../testing.md).
- **What would finish it:** the same run with a signed-in CLI or a
  `GEMINI_API_KEY` in the environment `hekma` runs in.
- **Validated against:** `0.73.0` for the launch and handshake
  (2026-12-12); no turn pinned. See [Supported Agents](../agents.md).

## PATH requirement

The launch's `exec` is the bare word `gemini`, resolved through the
operator's `PATH` at start. Hekma does not bundle, install, or pin the
Gemini CLI binary — you install it (per its own docs), keep it on the `PATH`
of the environment `hekma` runs in, and `hekma agent start` resolves it like
any other program. A start whose `gemini` cannot resolve fails with the
engine's launch-failure diagnostic naming the executable.

## Re-validation duty

Gemini CLI moves quickly (npm carries nightly builds besides its
releases); the pin above is a stale-the-moment-it-is-written snapshot by
design. Re-validate against your installed version before relying on
agent-specific behavior, and move the pin forward with fresh evidence —
[the re-validation duty](../agents.md#the-re-validation-duty) states the
full obligation, including the contract's honor-system duties that no
automated section can prove.
