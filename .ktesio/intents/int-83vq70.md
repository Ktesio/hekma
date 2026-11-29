+++
id = "int-83vq70"
kind = "intent"
title = "Deferred: A fake_agent fixture flag for a TRUE 7→75→7 interleave"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-3-exit-code-clas...#15058446"
+++

source_spec: spec-18-3-exit-code-classes.md (review round 1, 2026-10-24 — patch-round finding) summary: A fake_agent fixture flag for a TRUE 7→75→7 interleave — per-launch exit selection. Today launch args are snapshotted at registration (a manifest rewrite cannot change a chain's relaunch args) and --crash-times bounds crashes to the FIRST N launches, so an armed self-crash always lands BEFORE any declared --exit-with on the same launch and the declared exit fires on EVERY launch. The result: charged crashes can only precede requested recycles in a chain, and the review's ideal dri...

Deferred from: Deferred from: review round 1 of spec-18-3 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
