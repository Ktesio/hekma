+++
id = "dec-ahejp5"
kind = "decision"
title = "A lifecycle verb on a keyed Run with no wire path stays refused, with the true reason"
created = "2026-12-11"
paths = ["crates/hekma-engine/src/domain/runs/verbs.rs", "docs/commands.md"]
tags = ["runs"]
+++

Decision (Islam, 2026-12-11, docs-port item 32 point 5, asked by the Hekma item-32 session; option "True refusal"): `hekma agent pause`, `resume`, `stop` and `drain` given the id of a Run with no wire path whose calls do reach the metering proxy through its Run Key (such as a Run opened with `hekma run open --print-key` inside a self-reported agent) stay refused, exit 4, but the refusal says the true reason: the verb acts on a Run's calls only for a Run with a wire path; this Run's calls made with its Run Key can be held, released or rejected with `hekma hold`, `release` or `reject` on it. The "nothing to hold or refuse" wording stays only for a Run whose calls reach the proxy by no way at all (an observed Run, a revoked key). docs/commands.md's "given such a Run's id" line is narrowed to Runs with a wire path.

Why: the refusal said none of its calls pass through the proxy, while `hekma hold` on the same Run holds them; commands.md read as if the lifecycle verbs acted on it.

Option not taken: map the lifecycle verbs onto a keyed Run's calls as on a wire Run (a wider verb × depth change).
