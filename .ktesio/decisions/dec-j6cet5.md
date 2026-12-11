+++
id = "dec-j6cet5"
kind = "decision"
title = "A set's still_parked is written after the whole set has acted"
created = "2026-12-11"
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["runs"]
+++

Decision (Islam, 2026-12-11, option A): a set's `still_parked` is written after the whole set has acted. The acts stay concurrent (a set `resume`, `pause`, `stop`, `drain`) and the hold-family set stays in set order. Once every member has acted, each member that resumed or was released successfully is read again, and its `still_parked` is worded from what stands once the whole set has acted. Rows are read one after another, so another client acting in between can still change a later row. A refused member keeps its refusal. The single-Run routes are unchanged.

Why: each member's sentence was built right after its own act, from the state at that moment. A set `resume` over a held Run and its held child could tell the child "a Run above it is held" while the same set resumed the parent, and `hekma run show` then read the child `active`. A `release` listing a child before its parent said the same. Over an engine-observed agent's own Run and a Run inside it, the inner Run was told its agent was paused.

Options not taken: B, run the set parents first and one at a time (gives up the concurrent acts, and a set has no parent order for Runs that are not related); C, document that the sentence is a moment's state (leaves an answer that is wrong when it is read).
