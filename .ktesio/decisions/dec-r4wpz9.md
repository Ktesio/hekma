+++
id = "dec-r4wpz9"
kind = "decision"
title = "Architecture: Modules"
created = "2026-11-29"
tags = ["bmad"]
source = "docs/architecture.md@Modules#71e9aed3"
+++

```text
crates/hekma/src/
├── main.rs             # clap command parsing and dispatch: `Commands::Agent` / `Commands::SelfUpdate`
├── cli/
│   ├── mod.rs
│   ├── agent.rs        # `hekma agent` subcommand tree — register/start/stop/pause/resume/send/logs/usage/list/show/remove/config/memory
│   └── self_update.rs  # `hekma self-update`: binary self-maintenance
├── error.rs            # miette/thiserror diagnostics: the `Agent*` family + `SelfUpdateFailed`
├── exit_code.rs        # the frozen process exit-code table (0–6) and the error → code mapping
├── install_channel.rs  # detects how `hekma` was installed (cargo, Homebrew, manual) for self-update
├── ui.rs               # shared terminal colors, icons, statuses, and progress bars
└── update_check.rs     # cached hourly check for a newer GitHub Release
```

`hekma` is a thin, synchronous frontend over the engine's `blocking()` facade (AD-13): `main.rs` parses arguments into exactly two top-level commands — `agent` (an `AgentCommands` subtree: `register`, `start`, `stop`, `pause`, `resume`, `send`, `logs`, `usage`, `list`, `show`, `remove`, `config get`/`config set`, `memory attach`/`memory detach`) and `self-update` — and dispatches. Every `agent` subcommand handler in `cli/agent.rs` calls straight into `hekma-engine`'s public API through that facade; `hekma` never touches the engine's SQLite store or computes a path itself (the engine is the sole path authority — see "Engine modules" above). Results print to stdout; diagnostics, deprecation/update notices, and best-effort qualifiers print to stderr, so `--json` output is always the only thing on stdout (mirrored end-to-end in `crates/hekma/tests/agent_cli.rs`).

`error.rs` holds small de...

Full text: docs/architecture.md
