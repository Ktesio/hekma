+++
id = "dec-jmrya6"
kind = "decision"
title = "agent register writes its config with the registration; an unmetered limit warns instead of failing"
created = "2026-12-16"
tags = ["unattended", "cli"]
+++

Made by the agent building the one-step register, not ruled by Islam.

- `--command`, `--args` and `--set` travel in the registration request and are validated before any write, rather than the CLI calling `config set` after `register`: a half-configured agent would otherwise be left behind by a refused value.
- `--args` is one text split at spaces, because that is what `acp.args` already is. A repeatable or trailing form would need a second spelling for the same key.
- `--set KEY=VALUE` takes every config key instead of one flag per setting (`--budget`, `--upstream`): one rule to learn, and no second list of keys to keep.
- The known-agents list is compiled into the CLI and pinned by tests to the Adapter Gallery. `on_path` looks for a file and runs nothing.
- A limit on an unmetered acp agent is written with a warning, not refused: the metering may be set next, and the agent may report its own usage.
- The answer to a registration with `config` carries `config_warnings`; its absence is how the CLI tells a host that ignored the field.
