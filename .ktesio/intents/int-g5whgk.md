+++
id = "int-g5whgk"
kind = "intent"
title = "Deferred: The Caller breadth cap counts ALL open children of the parent (open_children), not only those a C..."
created = "2026-12-08"
supersedes = ["int-znmd44"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Caller breadth cap counts ALL open ch... a4e30122#aa51e08e"
+++

source_spec: spec-22-1-run-keys.md (Design Notes: Breadth) summary: The Caller breadth cap counts ALL open children of the parent (open_children), not only those a Caller opened, so an Operator-opened child counts against a Caller's 1000; and an announce-created Run has no cap yet. Simpler and stricter; revisit with announce. evidence: domain/runs/keys.rs (open_child_as). Trigger: story 23.2 (announce creates Runs). resolved: story 23-2 (announce claims count in the per-binding cap, the per-parent cap and the new per-root cap; the all-children counting rule is kept) 2026-11-13

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
