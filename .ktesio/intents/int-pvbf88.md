+++
id = "int-pvbf88"
kind = "intent"
title = "Deferred: In-container enforcement that the agent cannot bypass (privilege separation between the Service H..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: sprint-change-proposal-2...#66589246"
+++

source_spec: sprint-change-proposal-2026-09-30-hosted-platform-readiness.md (privilege separation + attested egress) summary: In-container enforcement that the agent cannot bypass (privilege separation between the Service Host and the agent, plus an attested-egress header an external choke point can verify) is DEFERRED; the first Host keeps enforcement of record at its external choke point. evidence: the proposal §1 threat-model finding; docs/design/metering-agents-you-dont-control.md:94 (the loopback bind is not a sandbox)

Deferred from: Deferred from: sprint-change-proposal-2026-09-30-hosted-platform-readiness (correct-course, Batch; approved 2026-09-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
