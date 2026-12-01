+++
id = "int-f9cq39"
kind = "intent"
title = "Deferred: 23-4 departs from the FR text in two places"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: epic-23-retro-2026-12-01...~3#0bec50e0"
+++

source_spec: epic-23-retro-2026-12-01.md (F8) summary: 23-4 departs from the FR text in two places. reject answers a new 402 hekma_run_reject, where FR-56 says "the block response"; and a wire stop ends the Run (spec O9), where the PRD verb table says the process keeps running. Either the code or the FR/PRD text has to move, as a ruled change. evidence: crates/hekma-engine/src/metering/proxy/forward.rs and wire.rs (hekma_run_reject), spec-23-4 O9, PRD FR-56 and the verb × depth table; #409 body. Trigger: the rulings in AI-81, or the 23-4 follow-up story (AI-85).

Deferred from: From the Epic 19, 22, 23 and 24 retrospectives (closeout, 2026-12-01)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
