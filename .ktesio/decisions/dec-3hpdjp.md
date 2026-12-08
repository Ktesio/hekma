+++
id = "dec-3hpdjp"
kind = "decision"
title = "A resume or release of a Run held from above is refused, naming the ancestor that really holds it"
created = "2026-12-08"
supersedes = ["dec-b1af86"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/verbs.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Supersedes dec-b1af86: its core refusal stands, but three of its clauses no longer match the code. Checked at 8b0fbbc4.

A child Run held because something above it holds it refuses `resume` and `release` with `409 verb-unavailable` (CLI exit 4), and `--dry-run` says it would refuse. `dispositions::apply` refuses a `release` that deletes no `hold` row on a held Run that owns no process; `Engine::plan_run_verb` plans the same refusal. The message names the nearest ancestor that really holds the Run (`held_ancestor`: its own `hold` reason, or a paused process) and the verb that was asked. An Operator's own `hold` on the child still releases, a release with nothing to release on an `active` Run stays a quiet no-op, and a `held` Run that nothing holds any more is released for real.

Changed since dec-b1af86:
- A child with no wire path is no longer refused from its row alone: the planner and the act read the chain first and name the ancestor that holds it (e28445d9).
- The wording follows the reason, not the kind of Run: a running agent's Run holding an Operator hold is called "held" with the remedy `hekma release <id>` (9e9d13dd).
- Releasing a held parent now frees the children it held, so its example of a child left `held` under a released parent no longer arises (a385aa24).

Rejected, as before: "nothing to release; held by parent P" as a success.
