+++
id = "int-93e74j"
kind = "intent"
title = "1.6: Survive agent crashes — detection, restart policy, and orphan adoption"
created = "2026-12-01"
supersedes = ["int-m6v87y"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md#7fea2240"
+++

As an Operator, I want crashes detected and handled by policy, and no orphan processes ever left behind, so that unattended agents are safe to run. (FR-9, NFR-1)

Acceptance checks:
ac1: AC-A (crash detection + restart policy). Given a running Agent Instance whose process exits without a requested stop when the engine detects the exit then the instance is marked failed with the exit cause, and the Restart Policy applies:... (line 22)
ac2: AC-B (orphan adoption / engine-crash recovery). Given spawn write-ahead records (AD-5: instance id + PID + process start-time fingerprint persisted before exec completes) when the engine itself crashes and restarts then records matching ... (line 24)

Status: done
Full text: _bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md
