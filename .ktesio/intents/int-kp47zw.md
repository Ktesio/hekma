+++
id = "int-kp47zw"
kind = "intent"
title = "1.7: See the whole Fleet — and trust it across reboots"
created = "2026-12-02"
supersedes = ["int-vekjt8"]
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-7-see-the-whole-fleet-and-trust-it-across-reboots.md#77030f2b"
+++

As an Operator, I want a Fleet listing that reflects reality and state that survives engine restarts and machine reboots, so that I can always answer "what is running and in what state." (FR-4, FR-10)

Acceptance checks:
ac1: AC-A (Fleet listing). Given several Agent Instances in different Lifecycle States when I list the Fleet then each row shows name, Agent kind, Lifecycle State, budget/cap status, and Usage Ledger totals, reflects any transition within 2 seconds, and is available as human-readable AND --json.
ac2: AC-B (reboot durability + reconciliation). Given a machine reboot while instances were running when the engine starts and I list the Fleet then every registration, budget, and ledger total is intact and previously-running instances show stopped/failed per orphan reconciliation — never lost.
ac3: AC-C (≤1s usage-loss bound). And a crash of the engine itself loses at most 1 second of usage data (AD-6 per-event transactions).

Status: done
Full text: _bmad-output/implementation-artifacts/1-7-see-the-whole-fleet-and-trust-it-across-reboots.md
