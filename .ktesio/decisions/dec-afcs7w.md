+++
id = "dec-afcs7w"
kind = "decision"
title = "Stop and drain of a Run with no process end it stopped or drained, through Engine::end_run_for_verb"
created = "2026-12-10"
links = ["depends_on:int-tmzkm9"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control/routes.rs"]
tags = ["docs-port-findings", "runs"]
source = "int-tmzkm9, Islam's ruling 2026-12-10 (item 29, point 7)"
+++

Islam ruled on 2026-12-10 (item 29, point 7): `hekma agent stop|drain <run id>`, and the Selector and Control API forms, on a Run with no process record the end cause `stopped` / `drained`, not `closed`.

- One engine method, `Engine::end_run_for_verb(run_id, verb)` (additive, with its blocking twin): the close writer job with the verb's cause. `RunLifecycleVerb::end_cause` is the one spelling. `pause` and `resume` are refused (`RunError::Invalid`), never a silent no-op. The routes' `act_one` is the only caller, so every CLI and Control API route goes through it; `close_run` and the client's close keep `closed`.
- Runs beneath keep `parent-ended` (dec-b2xk8t: a Run that ends by any path ends the Runs beneath it as `parent-ended`). `parent-stopped` is not right here: it means an agent's process stopped with the child inside it, and this stop stops no process.
- In a set that holds a Run and one beneath it, the lower one reads whichever ended it: `parent-ended` if the upper one's turn came first, `stopped` / `drained` if its own did. The answer is `stopped` / `drained` either way. Not reordered: the set acts concurrently and the cause records what happened.
- A Run that ended between the reject and the end (a client's own close, the sweep) keeps the cause it already has; ending an ended Run is a no-op.
- Nothing reads `closed` to act: identity release, key revocation, retention and the set's `ended_with` check (`parent-ended` / `parent-stopped` only) are cause-blind for it.
