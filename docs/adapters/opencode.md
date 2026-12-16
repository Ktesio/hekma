---
title: opencode
description: 'opencode under Hekma — run-verified via its native ACP server (opencode acp), with honest context-grain-only metering.'
---

# opencode

opencode (anomalyco) ships a native ACP server since v2 (its `acp`
subcommand), so it runs under Hekma's built-in `--kind acp` adapter with no
per-agent adapter work. No login is needed for the default free models; a
paid model requires `opencode auth login` first — a logged-out agent refuses
at the handshake with a JSON-RPC error code the engine surfaces.

## Register

```bash
hekma agent register my-opencode --command opencode --args acp
hekma agent start my-opencode
```

To open opencode's own interactive terminal app on the same session (with
model calls still routed through Hekma's metering proxy when configured):

```bash
hekma agent start my-opencode --open
```

Hekma starts `opencode acp` under the local Service Host, then launches
`opencode --standalone --session <session_id> <agent_home>` in your terminal.
When you exit opencode, the supervised agent stays running under the Service
Host (`hekma agent stop my-opencode` stops it).

## Make budgets count

As registered above, opencode talks to its model provider directly, so Hekma
counts no tokens and a budget never triggers. To meter it, send its model
calls through Hekma's [metering proxy](../metering-proxy.md): Hekma gives the
agent the proxy's address in `OPENAI_BASE_URL` and its key in `OPENAI_API_KEY`
(its launch Run Key under [key custody](../run-keys.md#key-custody-preview--not-yet-supported),
or the real key when `provider.custody` is `off`), and opencode needs a
provider that reads both. This works with an OpenAI-compatible endpoint.

```bash
hekma agent register my-opencode --command opencode --args acp \
  --set metering.upstream_base_url=https://api.openai.com/v1 \
  --set provider.api_key=secret:MY_KEY \
  --set budget.tokens.cumulative=500000 \
  --set budget.breach_action=block \
  --set agent.OPENCODE_CONFIG_CONTENT='{"model":"metered/MODEL","provider":{"metered":{"npm":"@ai-sdk/openai-compatible","name":"Through Hekma","options":{"baseURL":"{env:OPENAI_BASE_URL}","apiKey":"{env:OPENAI_API_KEY}"},"models":{"MODEL":{"name":"MODEL"}}}}}'
```

- Replace the address and each `MODEL`, and store the key as `MY_KEY` in the
  state directory's `secrets.toml`.
- Under [key custody](../run-keys.md#key-custody-preview--not-yet-supported)
  (on by default), Hekma puts this launch's Run Key in `OPENAI_API_KEY` and the
  proxy swaps in `MY_KEY` over HTTPS to a built-in provider origin or one
  declared under `[custody.MY_KEY]` in `secrets.toml`. For a plain `http`
  gateway (such as a local or tailnet LiteLLM), add
  `--set provider.custody=off`, which delivers the real key in
  `OPENAI_API_KEY` instead.
- Setting `provider.api_key` on an `acp` agent makes Hekma set
  `OPENAI_API_KEY` for it, replacing any `OPENAI_API_KEY` inherited from your
  environment.
- Give the provider a name your own `opencode.json` does not use. opencode
  merges the two, and your own settings for that name win, so its calls would
  go round Hekma.
- The call that crosses the limit finishes; with `block` the next one is
  refused.

Tested on 2026-12-16 with opencode `2.5.1` against a stand-in model server on
this machine over plain `http` (`provider.custody=off`), not against a real
provider: the key arrived in `OPENAI_API_KEY` from `provider.api_key` alone,
usage was counted, `block` refused the next call, and raising the limit let it
continue. Key custody on (`acp` receiving a Run Key in `OPENAI_API_KEY`, swapped
at the proxy over TLS) is covered by the engine's custody integration tests.

## Honesty table

The `pause` and `interaction` levels below are the `acp` builtin's own
code-declared Capability Declaration — identical for every ACP agent and
proven by the conformance kit against a scripted contract twin; they are not
per-agent promises. The metering rows are what the pinned real-agent run
actually demonstrated.

| Surface | Value | Evidence class |
|---------|-------|----------------|
| `pause` | `guaranteed` (linux), `guaranteed` (macos), `best-effort` (windows) | `contract-validated` |
| `interaction` | `guaranteed` (all OSes) | `contract-validated` |
| Metering source | `self-reported` | `contract-validated` |
| Billing-grade tokens | `—` — no billing-grade usage in the ledger — tiers attempted: observed: not-configured; sentinel: no-lines-seen; context usage reported (ACP usage_update is context-grain, never billed). opencode reports per-turn token counts inside its `session/prompt` RESULT as well as a context-grain `usage_update` — both outside the v1 billing tiers, so they surface honestly and bill nothing | `run-verified` |
| Context usage | the agent's `usage_update` surfaces under `acp_context_usage` — context-grain, never billed | `run-verified` |

## Validation status

- **Upstream stability:** stable.
- **Evidence class:** `run-verified` — registered, started (handshake
  against its rich `initialize`/`session/new` shapes), one full prompt turn
  completed with the reply retained, context-grain metering surfaced,
  stopped clean. Its dialect extras (`authMethods`, `configOptions`,
  `available_commands_update`) are pinned against the contract twin, so
  tolerance does not depend on having the binary.
- **Validated against:** `v2.0.28` (2026-10-16). The evidence, the
  real-agent smoke tests, and the pre-v2 manifest characterization are
  recorded in [Supported Agents](../agents.md).

## Isolation

Under the `acp` kind, opencode's data/config roots are expected to follow
its XDG levers as before. Set `XDG_DATA_HOME`/`XDG_CONFIG_HOME` in the
instance's env config for per-instance isolation — per-instance isolated
roots inside each Agent Home are the recommended normative posture in the
[Adapter Contract](../adapter-contract.md#configuration-delivery).

## PATH requirement

The launch's `exec` is the bare word `opencode`, resolved through the
operator's `PATH` at start. Hekma does not bundle, install, or pin the
opencode binary — you install it (per opencode's own docs), keep it on the
`PATH` of the environment `hekma` runs in, and `hekma agent start` resolves
it like any other program. A start whose `opencode` cannot resolve fails
with the engine's launch-failure diagnostic naming the executable.

## Re-validation duty

opencode ships multiple releases per week; the pin above is a
stale-the-moment-it-is-written snapshot by design. Re-validate against your
installed version before relying on agent-specific behavior, and move the
pin forward with fresh evidence — [the re-validation
duty](../agents.md#the-re-validation-duty) states the full obligation,
including the contract's honor-system duties that no automated section can
prove.
