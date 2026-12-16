+++
id = "int-p4w43p"
kind = "intent"
title = "Register an agent in one command, and list what register accepts"
created = "2026-12-16"
paths = ["crates/hekma/src/cli/agent.rs", "crates/hekma/src/cli/kinds.rs", "crates/hekma-engine/src/domain/registry.rs", "crates/hekma-host/src/control/routes.rs", "docs/commands.md", "docs/adapters"]
tags = ["cli", "onboarding"]
+++

Islam's feedback from trying opencode under Hekma 0.13.0 (2026-12-15), quoted: "It takes multiple steps to register and configure an agent, how to minimize? something like `hekma agent register <name> --kind x --command y --args z`?" and "I think its missing in the cli help what --kind are available and what `acp.command` are available." Before, an ACP agent took a `register` and two `config set`s, and the commands to use were only in the docs.

Acceptance checks:
ac1: Given `hekma agent register <name> --command <exe> [--args <args>] [--set KEY=VALUE]...`, then the instance is registered under the acp kind with those config entries, in one step; `--kind acp --command` is the same, `--command` with another kind or with `--manifest` is refused.
ac2: Given any entry that `config set` would refuse (or `block` on an agent with no metering proxy), then nothing is registered and an Agent Home kept by an earlier removal is untouched.
ac3: Given a Service Host that ignores `config` on `POST /v0/instances`, then the CLI writes the entries one by one and undoes the registration when one is refused, keeping a home that was there before.
ac4: Given success, then the keys are printed and no value is; `--json` documents and existing exit codes are unchanged; contradictory flags exit 2 as `hekma::agent::register_invalid`.
ac5: Given `hekma agent kinds [--json]`, then it lists every built-in kind and every acp agent of the Adapter Gallery with its command, its arguments, whether it is on PATH and how far it is tested, starting no host and running no agent; tests hold the list to the gallery and to `register --help`.
ac6: Given `--kind <a known agent>`, then the error gives the whole command that registers it.
ac7: Given a token or dollar limit on an acp agent whose calls do not pass the metering proxy, then it is written and stderr says nothing counts it.
ac8: Given the docs, then every gallery page registers in one line, and opencode's page has a metering recipe that was run as printed.

Not here: opening the agent's own app (attach stays on hold, int-bwz36w), and delivering `provider.api_key` to an acp agent.

Status: in-progress
