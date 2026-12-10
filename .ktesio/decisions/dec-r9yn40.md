+++
id = "dec-r9yn40"
kind = "decision"
title = "A refused resume names what lifts the latch that parks the calls, by latch state"
created = "2026-12-09"
supersedes = ["dec-tfgtat"]
paths = ["crates/hekma-engine/src/engine.rs"]
tags = ["docs-port-findings"]
+++

Supersedes dec-tfgtat on the review of commit 267b4c0b: the refusal's remedy depends on the latch. `Engine::parked_when_resume_refused` says "which `hekma agent resume` cannot lift" only where every parking latch is one the budget `pause` could not pause the agent for. A latch still pending (NULL outcome) is lifted by an Operator's resume from `paused` (domain/runs/commit.rs), so for a pending-only latch the refusal names both remedies: the ceiling (`hekma budget set <name>`), or pausing the agent and then resuming it. For a mix it names only the ceiling, which lifts all of it. The hint is read only while the agent is still `running`, under the same registry read as its proxy reach; a refusal that went stale (the agent was paused since) says nothing of parking. Everything else of dec-tfgtat stands: one predicate shared with `parked_after_resume`, `error.still_parked` plus the message suffix on the API's 409, the sentence beside the CLI's exit-4 diagnostic, conditional wording where only the Run Key reaches the proxy, other refusals unchanged.
