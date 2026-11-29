+++
id = "int-06a0z5"
kind = "intent"
title = "Deferred: pause × detach cross-lifetime edge"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-epic-12-durable-det...~3#a64f98b9"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: pause × detach cross-lifetime edge — a detached handle paused (SIGSTOP) in-process and then dropped at command exit strands the child frozen and unsupervised until a later command resumes/stops it. evidence: epic-12 step-04 edge-case-hunter (round 1, 2026-09-15) — needs a product call (resume-before-release vs kill vs document-only; documented-only in commands.md today); the backend handle does not track pause state, so it is not a trivial patch. resolved: story 15-2 (PR #281 / 9a2ceaa, 2026-10-17) — ratified and i...

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
