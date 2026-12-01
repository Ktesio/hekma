+++
id = "dec-p7y5en"
kind = "decision"
title = "Docs port: describe the binary as it behaves (docs group choices)"
created = "2026-12-01"
paths = ["docs/commands.md"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port findings, docs group (items 9 to 17 of the ktesio.dev TODO). Every statement was checked against the code on main at 86052c6 before it was written.

Rulings that were choices, not mechanical corrections:

- `hekma top` is described as planned everywhere (runs.md description and notice, README). No `top` command exists in the CLI, so the "in development" wording was the one that was wrong.
- The docs index (`docs/README.md`) tags Run Keys and Attach as in development, matching the root README, not planned: the features are on main.
- A custodied key replaces a client's own key under `x-hekma-run-key` too; this is documented as the behaviour (the swap removes every credential header the client sent), not changed.
- A self-reported agent under custody gets a Run Key but no proxy base URL. This is documented as a limit (custody is for engine-observed agents), not changed.
- The `calls` JSON variant names (item 11, first bullet) are already kebab-case on main and the CHANGELOG records it; no docs change.
- Left to other groups on purpose: RFC 3339 offsets (cli group), the sweep scope (runs group), telemetry.md (otlp group), the proxy beyond loopback (item 18), and the stale strings in `hekma binding create --help`, the engine's custody note and the pause refusal text, which are code.
