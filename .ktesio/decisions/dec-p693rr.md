+++
id = "dec-p693rr"
kind = "decision"
title = "Builtin acp maps provider.api_key to OPENAI_API_KEY"
created = "2026-12-16"
supersedes = ["qst-c06nqm"]
paths = ["crates/hekma-engine/src/adapter/builtin.rs", "docs/adapters/opencode.md"]
tags = ["acp", "key-custody"]
+++

Ruled by Islam on 2026-12-16 (answering qst-c06nqm): Hekma's built-in `acp` kind maps `provider.api_key` to the child's `OPENAI_API_KEY` environment variable (`ACP_API_KEY_ENV_VAR`), alongside `metering.base_url` -> `OPENAI_BASE_URL` and `memory.dir` -> `HERMES_HOME`.

- Under key custody (default `on`), `OPENAI_API_KEY` receives this launch's Run Key and the metering proxy swaps in the real provider key over HTTPS.
- With `provider.custody = "off"`, `OPENAI_API_KEY` receives the resolved provider key, removing the duplicate `agent.OPENAI_API_KEY` workaround.
- When `provider.api_key` is unset, `OPENAI_API_KEY` is untouched (no-op).
- Trade-off accepted by Islam: when `provider.api_key` is set on an `acp` agent, Hekma's value replaces any `OPENAI_API_KEY` inherited from the operator's environment.
