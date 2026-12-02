+++
id = "int-djkh1m"
kind = "intent"
title = "1.4: Start and stop any registered agent identically on all three OSes"
created = "2026-12-02"
links = ["depends_on:int-rr8s33"]
supersedes = ["int-h95mfz"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-4-start-and-stop-any-registered-agent-identically-on-all-three-oses.md#bbe0f28a"
+++

This story is the flagged sizing outlier of Epic 1, and the tokio-adoption + async-refactor decision (Islam-approved, now confirmed INSIDE 1-4) makes it larger than the readiness review assumed. The story-creation analysis judges this too large for one dev session and RECOMMENDS a capability-based split (never an OS split — NFR-2). See Dev Notes → "Splittability assessment & proposed split" for the concrete two-story proposal (1-4a = async foundation + state machine + START on both real OSes; 1-4b = STOP with graceful→forced escalation + the 3-OS CI matrix).

Split into 1 parts with 12 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/1-4-start-and-stop-any-registered-agent-identically-on-all-three-oses.md
