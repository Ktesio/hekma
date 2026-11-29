+++
id = "int-4bdnvt"
kind = "intent"
title = "Story 1.6: Survive agent crashes: detection, restart policy, and orphan adoption"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want crashes detected and handled by policy, and no orphan processes ever left behind, So that unattended agents are safe to run. (FR-9, NFR-1)

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** a running Agent Instance whose process exits without a requested stop **When** the engine detects the exit **Then** the instance is marked `failed` with the exit cause, and the Restart Policy applies: `never` stays failed; `on-failure` restarts with exponential backoff (1s base, ×2, 60s cap) and a visible restart count; crash-looping stops after 5 consecutive failures with the reason stated (AD-15 defaults, per-instance configurable) (line 386)
ac2: **Given** spawn write-ahead records (AD-5: instance id + PID + process start-time fingerprint persisted before exec completes) **When** the engine itself crashes and restarts **Then** records matching a live fingerprint are adopted back under supervision, non-matching records are marked `failed` with last-known cause, and no agent process is left unsupervised (verified by an engine-kill integration test) (line 389)

Status: done
Story file: _bmad-output/implementation-artifacts/1-6-survive-agent-crashes-detection-restart-policy-and-orphan-adoption.md
Full text: _bmad-output/planning-artifacts/epics.md (line 378)
