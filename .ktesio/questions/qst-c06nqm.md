+++
id = "qst-c06nqm"
kind = "question"
title = "Should the acp kind deliver provider.api_key to the agent as OPENAI_API_KEY?"
created = "2026-12-16"
tags = ["acp", "key-custody"]
+++

Found on 2026-12-16 while testing opencode's metering recipe on main at 4b8623b1. The acp kind maps `metering.base_url` to `OPENAI_BASE_URL` but maps `provider.api_key` to nothing. So a metered acp agent must set `provider.api_key` to start, and still gets no key: with `provider.custody` off its variable is empty, though docs/run-keys.md says off "delivers the real key to the agent", and with custody on it gets no Run Key there either (checked with a script that reads its own environment).

Today's way round is `provider.custody=off` plus `agent.OPENAI_API_KEY=secret:NAME`, which docs/adapters/opencode.md now gives.

Options: map `provider.api_key` to `OPENAI_API_KEY` on the acp kind (shorter recipe, custody works for these agents; an agent that inherits its own `OPENAI_API_KEY` would then get Hekma's instead), or keep it as documented. It changes which credential reaches an agent, so it is Islam's call.
