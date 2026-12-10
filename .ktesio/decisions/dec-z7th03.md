+++
id = "dec-z7th03"
kind = "decision"
title = "Stop and drain of a Run with no process: one engine job plans, rejects and ends (Engine::end_run_for_verb)"
created = "2026-12-10"
links = ["depends_on:int-tmzkm9"]
supersedes = ["dec-afcs7w"]
paths = ["crates/hekma-engine/src/domain/runs/dispositions.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control/routes.rs"]
tags = ["docs-port-findings", "runs"]
source = "int-tmzkm9 review fixes, 2026-12-10"
+++

Replaces dec-afcs7w after the two-pass review. Islam's ruling of 2026-12-10 (item 29, point 7) is unchanged: `stop` and `drain` of a Run with no process record the end cause `stopped` / `drained`, not `closed`.

- `Engine::end_run_for_verb(run_id, verb, set_by)` (additive, with its blocking twin) does the plan, the reject and the end in ONE writer job (`domain/runs/dispositions.rs`, `end_for_verb`). The public method can no longer record `stopped` on a Run whose calls were never refused, or on a Run the verb does not act on: an ended Run and a refused depth answer as `plan_run_verb` does, a process-owning Run `OwnsProcess`, `pause` and `resume` `Invalid`. Every refusal comes before the first write.
- Both or neither: an end that cannot be stored rolls the reject back. A Run a client close or the sweep ends first is refused `run-ended`, never answered `stopped` while its record reads otherwise.
- It answers `()`, so a committed stop is never reported as failed by a read afterwards.
- A call held at the proxy sees only the ended Run, as it almost always did before (the two writes were milliseconds apart and a held call re-reads every 250 ms); it is refused and never forwarded.
- Runs beneath keep `parent-ended` (dec-b2xk8t): `parent-stopped` means an agent's process stopped with the child inside it. In a set that holds a Run and one beneath it, the lower one reads whichever ended it; the answer is `stopped` / `drained` either way.
- An agent's own stop and drain keep their transition causes (`stop-graceful`, `drain-stopped`): `stopped` and `drained` are the causes of Runs with no process.
- Rejected: making the method `pub(crate)` (the Service Host is another crate and an embedding Host needs the same act).
