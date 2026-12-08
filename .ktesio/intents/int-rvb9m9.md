+++
id = "int-rvb9m9"
kind = "intent"
title = "Deferred: pause × detach cross-lifetime edge"
created = "2026-12-08"
supersedes = ["int-g018gq"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@pause × detach cross-lifetime edge 12711f01#b762ce46"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: pause × detach cross-lifetime edge — a detached handle paused (SIGSTOP) in-process and then dropped at command exit strands the child frozen and unsupervised until a later command resumes/stops it. evidence: epic-12 step-04 edge-case-hunter (round 1, 2026-09-15) — needs a product call (resume-before-release vs kill vs document-only; documented-only in commands.md today); the backend handle does not track pause state, so it is not a trivial patch. resolved: story 15-2 (PR #281 / 9a2ceaa, 2026-10-17) — ratified and implemented: release_detached_paused (supervisor/lifecycle.rs, "Story 15-2 (Fibery 178)") SIGCONT-resumes a detached paused child at the releasing engine's exit with a surfaced note — EXCEPT a budget-breach pause, which stays stopped (resuming it would run unsupervised in the enforcement-free window); a child that exited first and the breach-shaped stay-stopped arm each carry their own surfaced note.

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
