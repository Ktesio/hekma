+++
id = "int-6jxdtw"
kind = "intent"
title = "1.6: Survive agent crashes — detection, restart policy, and orphan adoption"
created = "2026-12-02"
supersedes = ["int-93e74j"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md#fd3cbe66"
+++

As an Operator, I want crashes detected and handled by policy, and no orphan processes ever left behind, so that unattended agents are safe to run. (FR-9, NFR-1)

Acceptance checks:
ac1: AC-A (crash detection + restart policy). Given a running Agent Instance whose process exits without a requested stop when the engine detects the exit then the instance is marked failed with the exit cause, and the Restart Policy applies: never stays failed; on-failure restarts with exponential backoff (1s base, ×2, 60s cap) and a visible restart count; crash-looping stops after 5 consecutive failures with the reason stated (AD-15 defaults, per-instance configurable).
ac2: AC-B (orphan adoption / engine-crash recovery). Given spawn write-ahead records (AD-5: instance id + PID + process start-time fingerprint persisted before exec completes) when the engine itself crashes and restarts then records matching a live fingerprint are adopted back under supervision, non-matching records are marked failed with last-known cause, and no agent process is left unsupervised (verified by an engine-kill integration test).

Status: done
Full text: _bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md
