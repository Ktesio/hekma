+++
id = "dec-f0szxp"
kind = "decision"
title = "A drain's calls are served: only a real pause parks"
created = "2026-12-07"
links = ["depends_on:dec-fna04v"]
paths = ["crates/hekma-engine/src/domain/runs/snapshot.rs", "crates/hekma-engine/src/domain/supervisor/drain.rs"]
tags = ["ruling", "enforcement"]
+++

Islam's ruling 2026-12-07, asked directly by AskUserQuestion in the coordinating session ("let a drain's calls through"). `hekma agent drain` runs the adapter's cooperative pause command and records running→paused, so under the agent-pause parking (dec-fna04v) the work in hand could not make its model calls: the drain burned its bound (completed: false) and the parked calls were refused 401 at the stop. A drain stops NEW work but lets work in hand finish, model calls included; only a real pause parks. A drain takes only a running agent, so a drain asked of an already paused one is refused and its calls stay parked. Rejected: parking during a drain.
