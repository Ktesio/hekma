+++
id = "dec-camzqw"
kind = "decision"
title = "A busy Run beneath keeps its parent from the sweep"
created = "2026-12-08"
links = ["depends_on:dec-ryffsq", "depends_on:dec-jshg8p", "implements:int-0m56ax"]
paths = ["crates/hekma-engine/src/domain/runs/lease.rs", "crates/hekma-engine/src/store/runs_sqlite.rs", "docs/announce.md", "docs/runs.md"]
tags = ["runs", "sweep", "leases"]
source = "Islam, 2026-12-08, AskUserQuestion"
+++

Islam's ruling 2026-12-08, asked directly by AskUserQuestion ("Child keeps it"). Calls on a child do not count as the parent's own activity, and a parent's end now ends its children, so the sweep spares a Run (neither marks it silent nor ends it) while any open Run beneath it has had a call or heartbeat within the idle window. Once everything below is quiet the parent goes silent and ends, with its children. A deliberate end (close, binding removal) ends the children whatever they are doing. Rejected: only the parent's own traffic counts (a CI job's busy "tests" child would be cut off about an hour in).

Follows the earlier ruling dec-jshg8p and was said to Islam in the same question: a Run with a held or paused Run beneath it is spared too, or the sweep would take a held Run through its parent.
