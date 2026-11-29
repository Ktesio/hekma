+++
id = "int-1bds6h"
kind = "intent"
title = "Deferred: Wire Runs' enforcement through the shared proxy"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-3-policies.md (D...~3#5a58330c"
+++

source_spec: spec-21-3-policies.md (Design Notes: What 21-3 does NOT do) summary: Wire Runs' enforcement through the shared proxy — the snapshot entry carries the resolution but nothing reads it on a call path until 23.1; until then depths below supervised execute no action (the depth fallback covers them honestly). hekma ps (21.5) carries the "kept on pause by upgrade" note to the Run-first surface; today the note lives on fleet/show/run show. evidence: runs/policy.rs (the snapshot entry), cli/agent.rs::breach_default_note; FR-49's verb×depth table. Trigger: stories 23.1, 21.5. resolved...

Deferred from: Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
