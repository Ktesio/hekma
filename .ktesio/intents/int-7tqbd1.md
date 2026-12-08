+++
id = "int-7tqbd1"
kind = "intent"
title = "The CLI confirms a limit change that breaches at once"
created = "2026-12-08"
links = ["implements:dec-svksnr"]
supersedes = ["int-9er2nz"]
paths = ["crates/hekma/src/cli", "crates/hekma-engine/src/domain"]
tags = ["docs-port-findings", "cli", "status-done"]
+++

Problem: an operator lowering a running agent's cap below what it had already spent did not know the next call would be refused. `hekma budget set` and `hekma policy create|change` apply a ceiling lowered to or below a Run's usage at once (the Breach Action fires in the same write), and the CLI said so only after the fact. Islam's ruling (dec-svksnr, docs-port findings item 27): the CLI shows what will fire and asks first on a terminal; scripts get the same warning on stderr and proceed.

Acceptance checks:
ac1: Given `hekma budget set` lowering a Run's ceiling to or below its usage with no terminal, then stderr names each Run (and its agent), the dimension and scope, the usage against the new ceiling, the Breach Action and what it does to the next call, says there is no terminal to confirm on, and the change is written (exit 0).
ac2: Given `--yes` on a change that breaches at once, then the warning still goes to stderr, no question is asked, and the change is written.
ac3: Given a raise, a clear, or a lowering that stays above the usage, then no warning and no question.
ac4: Given `--dry-run`, then no question and no breach warning on stderr; the dry run's own lines say what would breach.
ac5: Given `hekma policy create` or `change` that would breach a matched Run at once, then the same warning, question, `--yes` and no-terminal behaviour; the plan comes from a read-only engine plan of the Policy write (`Engine::plan_policy_breaches`), the same re-arm rule the `budget set` dry run uses.
ac6: Given a terminal, then the CLI asks `Continue? [y/N]` after the warning; only `y` or `yes` changes anything, any other answer prints "Nothing was changed." and exits 0.
ac7: The warning text names each Breach Action's effect on the next call: `block` refused with HTTP 402, `pause` parked, `warn` served with a warning, `stop` the Run stops; dollar figures render through the currency module as estimates.
ac8: The Control API is unchanged; docs/commands.md (`hekma budget`, `hekma policy`), docs/policies.md, CHANGELOG.md and docs/RELEASE_NOTES.md say when the CLI asks, what it shows, `--yes`, and that scripts are warned and proceed; fmt, clippy, workspace tests and check_docs pass.

Status: done
