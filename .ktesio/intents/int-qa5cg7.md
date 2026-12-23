+++
id = "int-qa5cg7"
kind = "intent"
title = "Open the agent's own app with hekma agent start <name> --open (starting with opencode)"
created = "2026-12-16"
paths = ["crates/hekma/src/cli/open.rs", "crates/hekma/src/cli/agent.rs", "crates/hekma-host/src/control/routes.rs", "crates/hekma-engine/src/engine.rs", "docs/commands.md", "docs/adapters/opencode.md"]
tags = ["cli", "acp", "onboarding"]
+++

Approved by Islam on 2026-12-16: add `hekma agent start <name> --open` to launch the agent's own interactive app on the same session with model calls still routed through Hekma, starting with `opencode`.

Acceptance checks:
ac1: Given `hekma agent start <name> --open` on an `opencode` agent in a terminal, then Hekma starts the agent under the local Service Host and launches `<acp.command> --standalone --session <session_id> <agent_home>` in `agent_home`; when the app exits, the supervised agent remains running under the host with a stderr reminder.
ac2: Given an engine-observed `opencode` agent, then the opened app receives `OPENAI_BASE_URL` pointing to the agent's Run route; with `provider.custody=off` it receives the resolved provider key in `OPENAI_API_KEY`; with `provider.custody=on` (default) Hekma opens a child Run (`POST /v0/runs`), passes its Run Key in `OPENAI_API_KEY` and `HEKMA_RUN_KEY` (never the real key), strips ambient provider variables, honors `provider.isolate_home`, and closes the child Run immediately on exit.
ac3: Given `--open` on an unsupported kind or non-opencode ACP agent, or without a terminal / under `CI`, or combined with `--follow`/`--json`, then Hekma refuses BEFORE starting anything with the documented exit code (`5` `hekma::agent::open_unsupported`, `2` `hekma::agent::open_needs_terminal`, or `2` usage conflict).
ac4: Given `POST /v0/instances/{name}/start`, then its read-back carries additive `run_id` and `acp_session_id` while `GET /v0/instances/{name}` and CLI `--json` documents remain unchanged; older hosts without those fields fall back to a read-only local state read.

Status: in-progress
