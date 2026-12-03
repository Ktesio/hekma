+++
id = "int-hfvyzv"
kind = "intent"
title = "Deferred: The store writer's saturation ceiling is gated by nothing"
created = "2026-12-03"
supersedes = ["int-ykhvkf"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The store writer's saturation ceiling is ... 04fac30a#89c4e87f"
+++

source_spec: epic-23-retro-2026-12-01.md (F3) summary: The store writer's saturation ceiling is gated by nothing. perf-budgets --proxy is now paced at 3,000 calls/s (17acf650), below the writer's measured 6-8k recorded calls/s; past that, record permits run dry and calls wait. The original open-loop scenario (about 14k calls/s offered) measured that back-pressure rather than the proxy, which is why it was paced. The figure lives only in docs/testing.md and the commit message. evidence: crates/hekma-engine/examples/perf-budgets.rs (the proxy scenario's pacing), docs/testing.md (measured table). Trigger: a Host that sustains more than 3,000 proxied calls/s, or a writer change that moves its throughput.

Deferred from: From the Epic 19, 22, 23 and 24 retrospectives (closeout, 2026-12-01)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
