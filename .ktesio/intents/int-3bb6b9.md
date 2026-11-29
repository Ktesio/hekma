+++
id = "int-3bb6b9"
kind = "intent"
title = "Deferred: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-3-policies.md (V...#fadfbaa1"
+++

source_spec: spec-21-3-policies.md (Verification — the bench) summary: The 21-1 writer bench's AFTER numbers on this branch: 10,000 pipeline events seeded at ~6,583/s (two runs: 6,583/s and 6,704/s on one build, ±2% noise), acked write p99 257 µs, usage-commit-to-decision 1.39 ms — inside 21-1's gates (batch ≤250 ms, acked p99 ≤50 ms, commit-to-action ≤1 s). The BEFORE side (the merge-base build) was not rebuilt in this session to keep the in-flight suite's target dir stable; the per-event path added one Arc clone and the pure resolve over a one-Policy set beside the existing co...

Deferred from: Deferred from: implementation of spec-21-3-policies (2026-11-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
