+++
id = "int-zj2m1p"
kind = "intent"
title = "Deferred: The Caller breadth cap bounds one PARENT, not one key: nesting is 8 deep, so a single Run Key can..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (s...#e91ab68d"
+++

source_spec: spec-22-1-run-keys.md (security review pass 1, L8) summary: The Caller breadth cap bounds one PARENT, not one key: nesting is 8 deep, so a single Run Key can create about 1000^7 Runs, each its own writer job, and every publish_changes clones the whole snapshot (Runs and key maps), so the cost per write grows with N. Accepted for this story (the spec's breadth rule); the fix is a per-root-key (or per-subtree) cap counted inside the open job. evidence: domain/runs/keys.rs (open_child_as, MAX_CALLER_OPEN_CHILDREN), domain/runs/snapshot.rs (RunSnapshot::with clones). Trigger: story...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
