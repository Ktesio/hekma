+++
id = "dec-8xap5g"
kind = "decision"
title = "Gemini CLI keeps characterized turn rows until a signed-in run"
created = "2026-12-12"
links = ["implements:int-sw2kgm"]
paths = ["docs/adapters/gemini-cli.md"]
tags = ["adapters", "acp", "unattended"]
+++

Decision (taken on 2026-12-12 as the brief for Islam's goal of 12 December 2026 asked): Gemini CLI 0.73.0 launched under `--kind acp` and answered `initialize`, but this machine has no Gemini sign-in and no API key, so `session/new` answered JSON-RPC -32000 ("Gemini API key is missing or not configured"). Its gallery entry stays `characterized` for the turn and metering rows, with a new "Launch and handshake" row marked `run-verified`; the index says `characterized` with that qualifier. No Gemini turn smoke is added. No interactive or browser login was started.

What would finish it: the same run with `GEMINI_API_KEY` in the environment `hekma` runs in (or a signed-in CLI), then a turn smoke and the page moved to `run-verified`.
