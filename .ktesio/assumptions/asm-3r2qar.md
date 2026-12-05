+++
id = "asm-3r2qar"
kind = "assumption"
title = "A call parked by an agent's pause is recorded as a held call (disposition hold, the hold_end values), with no new value"
created = "2026-12-05"
links = ["touches:int-q30kcv"]
paths = ["crates/hekma-engine/src/metering/proxy/forward.rs", "docs/metering-proxy.md"]
tags = ["enforcement"]
confidence = 0.8
leash = 3
+++

Chose to reuse the existing `hold` disposition and `hold_end` values (`released`, `rerouted`, `rejected`, `disconnect`, `shutdown`, `crash`) for a call parked by an agent's pause, rather than a distinct value such as `agent-pause`. Why: the proxy parks it on exactly the hold's path (the same queue, bound, re-validation and records), the calls-store schema and `--disposition hold` already mean "never reached the provider", and a new value would be a wire and schema change every reader must learn. The cost: a record alone does not say whether an Operator hold or an agent's pause parked the call; the Run's status and the agent's lifecycle log say which. Also chosen without asking: the pause adds no reason to the Run's `dispositions` list (it is the agent's state, not a reason on the Run), and stopping a paused agent answers its parked calls with the existing ended-Run refusal (`401 hekma_credential_revoked`, `hold_end` `rejected`), as a stop does to any held call of a Run that ends.
