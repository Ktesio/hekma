+++
id = "int-wadk4e"
kind = "intent"
title = "Deferred: A fenced instance reads only running in the Fleet listing and agent status"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-2-the-wire-fence...~3#4a097b92"
+++

source_spec: spec-19-2-the-wire-fence-block-breach-action.md (AI-55 adversarial review, finding 8) summary: A fenced instance reads only running in the Fleet listing and agent status; the fence shows on the engine diagnostic line, in the breach event (action: "block") and to the agent itself (every model call gets the 402), but not on the operator's state surface. A "fenced (<code>)" marker on the Fleet budget cell or status would close it. evidence: FleetEntry/BudgetView (crates/hekma-engine/src/domain/fleet.rs) carry the configured action, not the live fence; the fence lives on the listen...

Deferred from: Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
