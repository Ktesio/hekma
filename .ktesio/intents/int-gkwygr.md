+++
id = "int-gkwygr"
kind = "intent"
title = "Deferred: The Caller breadth cap counts ALL open children of the parent (open_children), not only those a C..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...~7#eac0cd25"
+++

source_spec: spec-22-1-run-keys.md (Design Notes: Breadth) summary: The Caller breadth cap counts ALL open children of the parent (open_children), not only those a Caller opened, so an Operator-opened child counts against a Caller's 1000; and an announce-created Run has no cap yet. Simpler and stricter; revisit with announce. evidence: domain/runs/keys.rs (open_child_as). Trigger: story 23.2 (announce creates Runs).

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
