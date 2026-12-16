---
title: Getting Started
description: Register an AI agent, give it a budget, inspect it, and run it under supervision — end to end.
---

# Quickstart

This guide runs an agent through Hekma end to end: register it, budget it, inspect the Fleet, and drive its lifecycle. The agent can be any third-party agent program you can launch as a process: a personal agent such as Hermes Agent or OpenClaw, or a coding agent such as OpenCode or GitHub Copilot CLI.

## Install Hekma

Install the `hekma` binary (see the [installation guide](installation.md) for every channel):

```bash
curl -fsSL https://cli.ktesio.dev/hekma/install.sh | sh
```

Or build from source:

```bash
git clone https://github.com/Ktesio/hekma.git
cd hekma
cargo install --path crates/hekma
```

Verify:

```bash
hekma --version
hekma agent --help
```

## Describe your agent with a manifest adapter

Hekma registers an agent through an **adapter** — either a native builtin (`--kind`) or a **manifest adapter** you supply as an `adapter.toml` (`--manifest`). A manifest declares how to launch the agent, its per-OS capabilities, and its metering source.

Create a directory `my-agent/` containing `adapter.toml`:

```toml
contract_version = "1.0.0"

[adapter]
kind = "my-agent"
name = "My Agent"

# How the engine launches the agent. exec must resolve on PATH (or be absolute);
# args and env are optional. Replace this with your agent's real command.
[lifecycle.start]
exec = "my-agent"
args = ["--serve"]

# A non-empty, per-OS Capability Declaration (linux / macos / windows), each
# "guaranteed", "best-effort", or "unsupported".
[capabilities.pause]
linux = "guaranteed"
macos = "guaranteed"
windows = "best-effort"

[capabilities.interaction]
linux = "guaranteed"
macos = "guaranteed"
windows = "guaranteed"

# A viable Metering Source: "self-reported" or "engine-observed".
[metering]
source = "self-reported"
```

See the [adapter manifest reference](manifest.md) for every section and field.

## Register the Agent

```bash
hekma agent register my-agent --manifest ./my-agent
```

Registration validates the manifest, creates an isolated **Agent Home**, and prints its path plus the effective (current-OS) Capability Declaration. Nothing is written if validation fails.

To try the flow without writing a manifest, register the native builtin:

```bash
hekma agent register demo --kind mock
```

An agent that speaks the Agent Client Protocol — most coding agents — needs no manifest either. Name its executable; `hekma agent kinds` lists the ones Hekma has recipes for, how far each is tested and which of them this machine has:

```bash
hekma agent kinds
hekma agent register coder --command opencode --args acp
```

`mock` is a registration/config fixture — it declares capabilities and a metering source but has **no launch command**, so it cannot be started. Use a manifest adapter to run a real process.

## Set a budget and a cost cap

Budgets and rates are ordinary unified-config values, validated at write time and changeable at any time:

```bash
# Token budget: cap cumulative usage, and pause the agent when it is reached.
hekma agent config set my-agent budget.tokens.cumulative 500000
hekma agent config set my-agent budget.breach_action pause

# Optional dollar cost control: price tokens in $/1M, then cap the derived cost.
hekma agent config set my-agent cost.rate.input 3.00
hekma agent config set my-agent cost.rate.output 15.00
hekma agent config set my-agent budget.dollars.cumulative 10.00
```

The Breach Action (`pause`, `stop`, `warn`, or `block`) fires the instant a ceiling is reached, on real usage from the Usage Ledger — `warn` records the breach event only and performs no lifecycle transition, and `block` (engine-observed instances only) leaves the agent running but refuses its further model calls at the metering proxy ([the wire fence](hosting.md#the-wire-fence-block-refuses-further-model-calls)). A dollar cap set without a Rate is inert until a Rate exists.

These `budget.*` keys are the agent's limits: every Run it starts carries them. To change the limits of the Run that is running now — give it more room, or rein it in — use `hekma budget`:

```bash
hekma budget show my-agent
hekma budget set my-agent --tokens-per-run 200000
```

A limit set with `hekma budget set` belongs to that Run: it ends with the Run, and the next `start` opens a new Run without it. For limits every future Run should carry, keep using the `budget.*` keys (or a [Policy](policies.md)).

## Inspect the fleet

```bash
hekma agent list                  # name, kind, state, restarts, budget, usage
hekma agent show my-agent         # capabilities, runtime status, usage, budget, cost, metering source
hekma agent usage my-agent        # Usage Ledger totals for one instance (or Fleet-wide without a name)
hekma agent config get my-agent   # the effective config with the source layer of each value
```

Add `--json` to `list` or `show` for a versioned, machine-readable document. Token totals equal the Usage Ledger exactly; dollar figures appear only when a Rate is configured and are always labeled estimates.

## Drive the lifecycle

```bash
hekma agent start my-agent
hekma agent pause my-agent
hekma agent resume my-agent
hekma agent stop my-agent --timeout 10
```

`pause` is honest per-OS: a guaranteed pause suspends the process, a best-effort pause proceeds cooperatively and prints a visible note, and an unsupported pause fails fast quoting the Capability Declaration. `stop` requests a graceful shutdown and escalates to a forced kill after the window (`--timeout`, default 30s).

> **Supervision boundary:** `hekma agent start` runs the agent under the local Service Host, which a `hekma` command starts in the background when none is running. The agent keeps running, supervised (crash detection, budget enforcement, usage and event delivery), after the command and its terminal exit, until `hekma agent stop` or the host's own stop. If the host crashes with a surviving process, the next host re-adopts it (unless the dead host ran `--no-handoff`, which stops it), detects crashes, and applies the Restart Policy. `hekma agent start --detach` also keeps the agent through a crash or kill of its host; until the next host adopts it, nothing supervises it.

## Manage secrets

Reference secrets indirectly with a `secret:NAME` value — the reference is stored, and the real value is resolved from the environment (then the engine secrets file) at start and delivered to the agent, while staying masked in `hekma agent config get`, snapshots, logs, and events:

```bash
hekma agent config set my-agent agent.api_key secret:OPENAI_KEY
hekma agent config get my-agent               # shows secret:**** for that key
hekma agent config get my-agent --reveal      # the sole explicit un-mask
```

## Remove an agent

```bash
hekma agent remove my-agent            # keeps the Agent Home by default
hekma agent remove my-agent --delete   # also deletes the Agent Home
```

## Next steps

- Read the [command reference](commands.md).
- Learn the [adapter manifest format](manifest.md).
- Check [troubleshooting](troubleshooting.md) for common setup and PATH issues.
