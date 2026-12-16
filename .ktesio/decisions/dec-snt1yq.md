+++
id = "dec-snt1yq"
kind = "decision"
title = "hekma agent start --open uses a short-lived child Run under custody and leaves the agent running on exit"
created = "2026-12-16"
links = ["touches:int-qa5cg7"]
paths = ["crates/hekma/src/cli/open.rs", "crates/hekma-host/src/control/routes.rs"]
tags = ["cli", "acp", "key-custody"]
+++

Design decisions for `hekma agent start <name> --open` (int-qa5cg7):

- Under key custody (`provider.custody` on), `--open` opens a short-lived child Run (`POST /v0/runs`, `parent_instance = name`, `issue_credentials = true`, label `source=hekma-open`), delivers that child Run Key in `OPENAI_API_KEY` and `HEKMA_RUN_KEY`, clears the inherited env to a safe OS/terminal floor (never copying provider variables), and closes the child Run via a Drop guard as soon as the app exits (revoking its key at once). This preserves the Run Key shown-once invariant while drawing the parent's custody, rolling usage into the agent's Usage Ledger and budgets, and respecting `block`/`pause`/`stop`.
- Launches `opencode` with `--standalone --session <acp_session_id> <agent_home>` in `agent_home` so `opencode` runs its own private server inheriting Hekma's metering env instead of talking to its global background service.
- Pre-flight checks (supported app, then terminal/CI) run BEFORE `POST /v0/instances/{name}/start` so refusals never start an agent.
- Exiting the opened app leaves the supervised agent running under the local Service Host (matching `start` and `start --follow`), with a stderr reminder naming `hekma agent stop <name>`.
- `POST /v0/instances/{name}/start` adds additive `run_id` and `acp_session_id` fields to `ShowDocument` (omitted on `GET /v0/instances/{name}` and unchanged in CLI `--json`), with a local read-only fallback for older hosts.
