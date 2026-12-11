+++
id = "dec-k64v8q"
kind = "decision"
title = "A resumed agent's row says an Operator hold on its Run still parks its keyed calls"
created = "2026-12-11"
paths = ["crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/control/routes.rs"]
tags = ["runs"]
+++

Decision (Islam, 2026-12-11, docs-port item 32 point 2, asked by the Hekma item-32 session; option "Say the hold"): when an agent is resumed (by name, by its own Run's id, or in a Selector set) while an Operator `hold` stands on its own Run, the answer's `still_parked` says so: the hold still parks the calls made through the metering proxy with the Run's Run Key, and `hekma release <run-id>` lifts it. It sits beside the budget `pause` wording, never instead of it, on every route that resumes an agent. An agent's own Run has no parent Run, so a hold above it cannot stand and is not worded. Docs (commands.md, control-api.md) and the CHANGELOG follow.

Why: only a `release` deletes a hold, so the calls stay parked after the resume; a `resumed` row with no `still_parked` told the Operator the agent's calls flow (AI-18, surfaced not silent).

Option not taken: leave the code and document that a resumed agent's row words only the budget `pause`.
