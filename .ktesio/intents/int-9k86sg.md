+++
id = "int-9k86sg"
kind = "intent"
title = "Deferred: A fenced instance reads only running in the Fleet listing and agent status"
created = "2026-12-02"
supersedes = ["int-wadk4e"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A fenced instance reads only running in t... 45a0292f#46d99169"
+++

source_spec: spec-19-2-the-wire-fence-block-breach-action.md (AI-55 adversarial review, finding 8) summary: A fenced instance reads only running in the Fleet listing and agent status; the fence shows on the engine diagnostic line, in the breach event (action: "block") and to the agent itself (every model call gets the 402), but not on the operator's state surface. A "fenced (<code>)" marker on the Fleet budget cell or status would close it. evidence: FleetEntry/BudgetView (crates/hekma-engine/src/domain/fleet.rs) carry the configured action, not the live fence; the fence lives on the listener (WireFence) with no read path to the Fleet. Trigger: the AD-26 disposition surface (stories 23.1/23.4 store the per-Run disposition on runs for hekma ps) — show block there; earlier if an operator reports a fenced agent read as healthy. resolved-in-part by story 21-5 (2026-11-12): the listing slice landed — hekma ps rows carry the latched (dimension, scope, action) set and render breach[block], so a fenced agent reads as breached-with-block on ps from this story (--json carries latched). The full disposition surface (held-call count, oldest held age, per-call records) stays 23.4.

Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
