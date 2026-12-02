+++
id = "int-g1qghn"
kind = "intent"
title = "Deferred: A child Run's own pause, stop and block Breach Actions are refused at open even when the hosting ..."
created = "2026-12-02"
supersedes = ["int-jycyk6"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A child Run's own pause, stop and block B... 07129ad1#a7faa873"
+++

source_spec: spec-21-2-runs-as-first-class-entities.md (Design Notes: child Runs) summary: A child Run's own pause, stop and block Breach Actions are refused at open even when the hosting process has a wire path, because holding or rejecting one Run's calls does not exist yet; the verb × Control Depth cells for announced hold/reject and Breach Actions stay pending. evidence: domain/runs/ops.rs (action_refusal), domain/runs/verbs.rs (available: false cells), crates/hekma-conformance/fixtures/verb-depth.json. Trigger: story 23.4 (wire hold / reject) — accept them, execute them over the child's calls, and flip the fixture cells.

Deferred from: implementation of spec-21-2-runs-as-first-class-entities (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
