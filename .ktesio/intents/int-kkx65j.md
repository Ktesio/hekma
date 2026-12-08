+++
id = "int-kkx65j"
kind = "intent"
title = "Deferred: The Caller breadth cap bounds one PARENT, not one key: nesting is 8 deep, so a single Run Key can..."
created = "2026-12-08"
supersedes = ["int-eh83q1"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Caller breadth cap bounds one PARENT,... 2eee2cd2#7665353d"
+++

source_spec: spec-22-1-run-keys.md (security review pass 1, L8) summary: The Caller breadth cap bounds one PARENT, not one key: nesting is 8 deep, so a single Run Key can create about 1000^7 Runs, each its own writer job, and every publish_changes clones the whole snapshot (Runs and key maps), so the cost per write grows with N. Accepted for this story (the spec's breadth rule); the fix is a per-root-key (or per-subtree) cap counted inside the open job. evidence: domain/runs/keys.rs (open_child_as, MAX_CALLER_OPEN_CHILDREN), domain/runs/snapshot.rs (RunSnapshot::with clones). Trigger: story 23.2 (announce creates Runs and revisits the breadth rule) or story 24.4 (snapshot scale), whichever lands first. resolved: story 23-2 (MAX_ROOT_OPEN_DESCENDANTS = 1,000 open Runs per root subtree, counted inside open_child_as and the announce job; the snapshot-clone cost stays with 24.4) 2026-11-13

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
