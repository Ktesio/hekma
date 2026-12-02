+++
id = "int-kp0kmj"
kind = "intent"
title = "Deferred: Wire Runs' enforcement through the shared proxy"
created = "2026-12-02"
supersedes = ["int-1bds6h"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Wire Runs' enforcement through the shared... a55ee8a4#cb1041c2"
+++

source_spec: spec-21-3-policies.md (Design Notes: What 21-3 does NOT do) summary: Wire Runs' enforcement through the shared proxy — the snapshot entry carries the resolution but nothing reads it on a call path until 23.1; until then depths below supervised execute no action (the depth fallback covers them honestly). hekma ps (21.5) carries the "kept on pause by upgrade" note to the Run-first surface; today the note lives on fleet/show/run show. evidence: runs/policy.rs (the snapshot entry), cli/agent.rs::breach_default_note; FR-49's verb×depth table. Trigger: stories 23.1, 21.5. resolved-in-part by story 21-5 (2026-11-12): hekma ps --json items carry kept_on_pause (the marker reached the Run-first surface); the compact table omits it by width discipline. Trigger: story 23.1 for the enforcement half.

Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
