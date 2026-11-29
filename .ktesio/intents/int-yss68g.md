+++
id = "int-yss68g"
kind = "intent"
title = "Story 1.7: See the whole Fleet and trust it across reboots"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: As an Operator, I want a Fleet listing that reflects reality and state that survives engine restarts and machine reboots, So that I can always answer "what is running and in what state." (FR-4, FR-10)

Part of Epic 1: Run and Control Any Agent Through One Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **Given** several Agent Instances in different Lifecycle States **When** I list the Fleet **Then** each row shows name, Agent kind, Lifecycle State, budget/cap status, and Usage Ledger totals, reflects any transition within 2 seconds, and is available as human-readable and `--json` (line 401)
ac2: **Given** a machine reboot while instances were running **When** the engine starts and I list the Fleet **Then** every registration, budget, and ledger total is intact and previously-running instances show `stopped`/`failed` per orphan reconciliation — never lost **And** a crash of the engine itself loses at most 1 second of usage data (AD-6 per-event transactions) (line 404)

Status: done
Story file: _bmad-output/implementation-artifacts/1-7-see-the-whole-fleet-and-trust-it-across-reboots.md
Full text: _bmad-output/planning-artifacts/epics.md (line 393)
