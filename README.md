<p align="center">
  <img src="https://raw.githubusercontent.com/Ktesio/hekma/main/docs/assets/hekma-banner.png" alt="Hekma banner: the control plane for agent workloads" width="100%">
</p>

# Hekma

[![CI](https://github.com/Ktesio/hekma/actions/workflows/ci.yml/badge.svg)](https://github.com/Ktesio/hekma/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/hekma.svg)](https://crates.io/crates/hekma)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](https://github.com/Ktesio/hekma/blob/main/LICENSE)

**Hekma is the control plane for agent workloads.** One way to run, see and steer any agent — a coding agent such as OpenCode, a personal agent such as Hermes Agent, a CrewAI or LangGraph flow, or a raw model call — from a laptop to a fleet, built so that it is never the reason prod stops. It is a single Rust binary for macOS, Linux and Windows, and an engine you can embed in your own Rust program.

Hekma is built in the open, in stages. **Today, in 0.13.0,** it supervises, meters and budgets the agents you run, as Runs with Policies, Run Keys and wire control at its metering proxy, from an always-on Service Host, and `hekma top` shows and steers them live in the terminal. Some parts are a *preview* and others are *planned*; they are marked below and in the docs, and their names and defaults may change before they are supported.

**Docs: [hekma.ktesio.dev/docs](https://hekma.ktesio.dev/docs/)**, starting with the [five-minute quickstart](https://hekma.ktesio.dev/docs/get-started/). The [roadmap](https://hekma.ktesio.dev/docs/status/#roadmap) shows what lands next.

An *agent* here is a program that calls a language model on your behalf. Hekma works on it from the outside — as a process it runs, or as traffic and telemetry it sees — and does not help you write agents.

## How Hekma is built to behave

These are the rules the control plane is built to; what does not make them true yet is a *preview* or *planned* (see below).

- **Signal, don't stop.** A crossed limit is made loud — in listings, events and metrics — so your framework or your on-call can act. Pausing, stopping or fencing a run is something you choose, never a surprise: since 0.12.0 the default breach action is `warn`, and an upgrade keeps `pause` for agents that relied on the old default.
- **One interface, whatever the agent.** The same verbs, API and telemetry for every agent technology, so changing frameworks does not change your tooling.
- **Operators set the limits.** An agent or framework can tighten what you configured, through its Run Key, never loosen it.
- **OpenTelemetry first.** Hekma feeds the observability stack you already run (opt-in OTLP export); its own surfaces are the CLI, for emergencies, and the Control API, for daily work.
- **Built for scale.** The goal is one agent on a laptop to millions of Runs, with exception-first views that show you only what needs you.

## What ships today

| | |
|---|---|
| **Lifecycle** | `start`, `stop`, `pause` and `resume` any agent through one state machine. Crashes are recorded and restarted with backoff, and the fleet's state survives a reboot. |
| **Metering** | Counts input, output and cached tokens, either reported by the agent or read off the wire by one shared metering proxy on `127.0.0.1`, for supervised agents and, through endpoint bindings, for clients Hekma did not start, with a per-call record of each that `hekma calls` and `GET /v0/calls` read back. |
| **Telemetry export** | Opt-in OTLP/HTTP+JSON metrics export to any OpenTelemetry-compatible collector (`--otlp-endpoint` on `hekma serve`) — token usage, budget breaches, derived cost, lifecycle state. Off by default: no endpoint, no exporter. [Telemetry docs](https://hekma.ktesio.dev/docs/telemetry/). |
| **Budgets** | Token and dollar ceilings, per run or over the agent's life, with the action you choose — `warn`, `pause` or `stop` — applied at the usage event that crossed the line, or `block`, which makes the metering proxy refuse further model calls. Dollar figures are estimates from rates you set. |
| **Any agent** | A built-in `acp` kind for Agent Client Protocol agents (OpenCode, Hermes Agent, GitHub Copilot CLI and Claude Code, through a third-party adapter, are tested against it), and an `adapter.toml` manifest for anything else you can start as a process. The [adapter gallery](https://hekma.ktesio.dev/docs/adapters/) is the validated index of which agents run today, with per-capability honesty tables. |
| **Scripting** | Versioned JSON output and stable exit codes on every command. |
| **Live view** | New in 0.13.0: `hekma top`, a terminal view of every open Run, attention first, with budget meters, the 60-second burn rate, live events, Fleet, Policies, calls and the host, and one Run's budget, events and log; its action keys (pause, stop, hold, a limit, labels) ask first with the host's plan, and `--host` watches a remote host. [hekma top](https://hekma.ktesio.dev/docs/top/) |
| **Embedding** | The engine is the `hekma-engine` crate, with an event stream, so your program can run the fleet without the CLI. |

## Runs, Policies and wire control

New in 0.12.0. Each item links to its docs page, which marks any part that is still a preview or planned.

| | |
|---|---|
| **Runs** | Every supervised agent, and the work a Host opens inside one, is a Run with an id, labels, a status and a Control Depth. Runs Hekma did not start join too: wire Runs through the metering proxy, and clients that announce themselves and hold a Lease. `hekma ps` lists them exception-first, and Selectors let every verb act on `flow=claims,env=prod` instead of one agent at a time. [Runs](https://hekma.ktesio.dev/docs/runs/) |
| **Policies** | Standing limits matched by label, with `warn` as the default breach action; the opt-in `block` fence applies to them too. [Policies](https://hekma.ktesio.dev/docs/policies/) |
| **Always-on host** | `hekma serve` supervises all the time, and the CLI starts a local one on demand, so agents outlive your terminal. [Run Hekma as a service](https://hekma.ktesio.dev/docs/hosting/) |
| **Run Keys** | Each Run's own credential: a key per supervised launch in `HEKMA_RUN_KEY`, shown once, stored as a hash, revoked on exit, end or `hekma run revoke-keys`. Key custody (a preview, not yet supported): the Run Key in the agent's API-key slot, so the real provider key never leaves Hekma. [Run Keys](https://hekma.ktesio.dev/docs/run-keys/) |
| **Attach and wire control** | Framework flows join through one shared proxy, a header or inbound OpenTelemetry; hold a Run's next model call with its state intact, then release, reroute or reject it; sit in front of a gateway such as LiteLLM or Portkey, which can attribute each call by its Run id and labels; and serve clients on other machines over TLS, each call carrying a credential. [Attach](https://hekma.ktesio.dev/docs/attach/) |
| **Never the reason prod stops** | A preview (Unix): agents in their own Shim survive host crashes and in-place upgrades, and, with Handoff Mode, host restarts; a Shim flags calls that go around the proxy. Since 0.13.0, `hekma top` shows it all live ([hekma top](https://hekma.ktesio.dev/docs/top/)). [Roadmap](https://hekma.ktesio.dev/docs/status/#roadmap) |

## Install

macOS and Linux:

```bash
curl -fsSL https://cli.ktesio.dev/hekma/install.sh | sh
```

Windows (PowerShell):

```powershell
irm https://cli.ktesio.dev/hekma/install.ps1 | iex
```

The installer uses Homebrew or Cargo when you have them, and otherwise downloads a checksum-verified release binary. You get the `hekma` command and its short alias, `hkm`. Other ways to install:

```bash
brew install ktesio/tap/hekma     # Homebrew
cargo install hekma               # crates.io (Rust 1.96.1 or later)
```

To build from source:

```bash
git clone https://github.com/Ktesio/hekma.git
cd hekma
cargo install --path crates/hekma
```

Release archives for each platform are on [GitHub Releases](https://github.com/Ktesio/hekma/releases). The [install guide](https://hekma.ktesio.dev/docs/installation/) covers updates, uninstalling and where Hekma keeps its state. Upgrading from the old `kt` command? See [Upgrade from kt](https://hekma.ktesio.dev/docs/migration/); your data stays where it is.

## A first look

```bash
# Describe the agent once, in a folder holding its adapter.toml.
hekma agent register my-agent --manifest ~/agents/my-agent

# Optional: a ceiling that records a warning when crossed (warn is the default breach action).
hekma agent config set my-agent budget.tokens.cumulative 500000

# Run it in the background, and watch it. Metering and budgets run live.
hekma agent start my-agent --detach
hekma agent logs my-agent --follow

# See the fleet: state, supervision and token usage for every agent.
hekma agent list
```

The [quickstart](https://hekma.ktesio.dev/docs/get-started/) walks through this with a small stand-in agent you can run as is, and [Bring your own agent](https://hekma.ktesio.dev/docs/your-own-agent/) shows how to write the `adapter.toml` for a real one.

**Know this before you rely on it.** Every `hekma agent` write goes through a local Service Host (`hekma serve`) that the CLI starts in the background when none runs, so an agent you start keeps running, metered and within its budget, after your terminal closes. That background host exits on its own once no agent is live and no command has reached it for 30 seconds. A program that embeds the engine supervises for as long as it runs. [Supervision and detached runs](https://hekma.ktesio.dev/docs/detached-runs/) explains the patterns.

Letting an agent loose in CI? The [Agents in GitHub Actions](https://hekma.ktesio.dev/docs/agents-in-ci/) recipe caps its spend with a token budget, bounds the job on the wall clock, and lands its token and dollar usage in the step summary.

## Commands

| Command | What it does |
|---|---|
| `hekma agent register` | Add an agent from its executable (`--command opencode --args acp`), a built-in kind (`--kind`) or an `adapter.toml` (`--manifest`), with its config (`--set KEY=VALUE`) in the same step |
| `hekma agent kinds` | List the built-in kinds and the agents Hekma has recipes for, with the command each needs and how far it is tested |
| `hekma agent start`, `stop`, `pause`, `resume` | Drive the lifecycle (`start --detach` keeps the agent running after the command exits) |
| `hekma agent list`, `show`, `usage` | See state, budgets and token usage (`--json` for scripts) |
| `hekma agent logs` | Read an agent's output, or follow it live (`--follow`) |
| `hekma agent config set`, `get` | Set and read configuration, including budgets, rates and `secret:NAME` references |
| `hekma agent send` | Send a line of input to a running agent |
| `hekma agent memory attach`, `detach` | Give an agent durable memory |
| `hekma agent remove` | Remove an agent |
| `hekma self-update` | Update Hekma through the channel you installed it with |

For Runs and Policies: `hekma run`, `hekma label`, `hekma ps`, `hekma policy` and `hekma budget` (limits on one Run), with `--selector` on `stop`, `pause`, `resume`, `drain` and `run close`; for wire control, `hekma hold`, `release`, `reroute`, `reject`, `hekma binding` and `hekma calls`; `hekma serve` for the Service Host; and for a look at the whole setup, `hekma status`, `hekma events` (a live tail), `hekma why <agent|run>` and `hekma doctor`; and `hekma top` to watch and steer it all live.

The [CLI reference](https://hekma.ktesio.dev/docs/commands/) has every flag, the [exit codes](https://hekma.ktesio.dev/docs/exit-codes/) and the [JSON documents](https://hekma.ktesio.dev/docs/json-output/).

## Embed the engine

```toml
[dependencies]
hekma-engine = "0.13"
```

The engine runs in your process with a blocking or async API, an event stream, and no global state. Your program then holds the engine for as long as it runs, so supervision, budgets, `send` and ACP prompt turns work continuously. See [Embed the engine](https://hekma.ktesio.dev/docs/embedding/).

## Write an adapter

An adapter tells Hekma how to launch an agent, what it supports on each OS, and where its token counts come from. Most agents need only an `adapter.toml` ([reference](https://hekma.ktesio.dev/docs/manifest/)). Before writing one, check the [adapter gallery](https://hekma.ktesio.dev/docs/adapters/) — ten seed agents (Copilot CLI, Hermes Agent, opencode, Claude Code, Codex, Gemini CLI, goose, Crush, Aider, Cursor CLI) already carry an honesty table and, for Aider, a CI-validated manifest you can copy. The conformance kit, `hekma-conformance`, checks an adapter against the versioned [adapter contract](https://hekma.ktesio.dev/docs/adapter-contract/) from an ordinary `cargo test`. It is not on crates.io yet, so depend on it by git, pinned to a release commit:

```toml
[dev-dependencies]
hekma-conformance = { git = "https://github.com/Ktesio/hekma", rev = "14fbf772710e9151f7a90be8d504a4f67bd95531" }
```

```rust
#[test]
fn my_adapter_conforms() {
    let report = hekma_conformance::run_mock_conformance(std::path::Path::new("adapter-dir"));
    assert!(report.is_conformant(), "failures = {:?}", report.failures());
}
```

## Status

Hekma is at 0.13.0 and moving quickly toward the control plane described above. The CLI's commands and flags, the JSON output, the exit codes, the error codes and the adapter contract are compatibility surfaces: a breaking change is announced at least one minor release ahead and lands only in a major release. Human-readable text (tables, cards, errors, help) may change in a minor release, with a line in the release notes: 0.13.0 reshapes it, and the bare state word a lifecycle verb still prints goes in the next minor. 0.12.0 changed the default breach action to `warn`, announced ahead in the release notes; an upgrade keeps `pause` for agents that relied on the old default. [Status and roadmap](https://hekma.ktesio.dev/docs/status/) lists what ships today, what is a preview and what is planned, and the [release notes](https://hekma.ktesio.dev/docs/release-notes/) cover each release.

## Contributing

Bug reports, ideas and pull requests are welcome. Read [CONTRIBUTING.md](https://github.com/Ktesio/hekma/blob/main/CONTRIBUTING.md) first. Contributions are made under the [Contributor License Agreement](https://github.com/Ktesio/hekma/blob/main/CLA.md), which keeps the project under one owner. Maintainers' guides to [testing](https://github.com/Ktesio/hekma/blob/main/docs/testing.md) and [releasing](https://github.com/Ktesio/hekma/blob/main/docs/release-process.md) live in this repository.

## License

Hekma is open source under the [Apache License 2.0](https://github.com/Ktesio/hekma/blob/main/LICENSE): free to use, change and distribute, including commercially, with an explicit patent grant. The license does not cover the Hekma or Ktesio names; see [TRADEMARK.md](https://github.com/Ktesio/hekma/blob/main/TRADEMARK.md). Releases up to 0.8.1 shipped under an earlier source-available license and keep it.

Hekma is a [Ktesio](https://ktesio.com) project, developed in the open at [ktesio.dev](https://ktesio.dev).
