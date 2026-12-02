+++
id = "dec-b1af86"
kind = "decision"
title = "A wire child held by its paused parent refuses resume, naming the parent"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/domain/runs/verbs.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port review finding, from the coordinator: a child Run WITH a wire path that is held because its parent is paused was handled as a wire Run (`disposition_for` mapped `resume` to `release`), so the lifecycle routes skipped `run_verb_target`, where the parent-paused refusal lives. `apply` then deleted no `hold` row and answered unchanged, the Run stayed `held`, and the CLI printed "Resumed Run X ... releases its model calls". A surfaced-not-silent defect.

Decision: refuse it, as a child with no wire path is refused: `409 verb-unavailable` (CLI exit 4) naming the parent Run, with the same message (`held_by_parent`, shared by both paths). The alternative, "nothing to release; held by parent P" as a success, would still leave a `resume` that did not resume and exit 0 for a command that changed nothing; the refusal shape already exists, is documented, and is what the set forms and `--dry-run` already show per Run.

Where: `dispositions::apply` refuses a `release` that deletes no `hold` row on a held Run that owns no process (so `POST /v0/runs/{id}/release` and the set form are covered too), and `Engine::plan_run_verb` plans the same refusal, so `--dry-run` says "would refuse". A release with nothing to release on an `active` Run stays the quiet no-op (`changed: false`). An Operator's own `hold` on the child still releases. The "parent Run Run" wording slip in the fallback (no parent known) is fixed in passing.

Revised in the review round: the refusal fires only while an ancestor really is held (by its own hold reason or a paused process), found with `held_ancestor` over the Run's chain, and names that ancestor ("parent Run" when it is the direct parent, "ancestor Run" otherwise, "paused" for a process-owning one, "held" otherwise). A wire child still `held` when nothing above holds it any more (the Operator held a wire Run P, a child was opened under P and started `held`, then P was released) is released for real: `held` to `active`, one `status-changed` event, no `disposition-changed` (no reason changed). The refusal also names the verb that was asked (`resume` on the lifecycle path, `release` on the disposition path) instead of always `resume`. A child with no wire path is still refused from its row alone (nothing can release it, and the planner has no chain to read there).
