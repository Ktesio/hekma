+++
id = "int-k39e2a"
kind = "intent"
title = "1.7: See the whole Fleet — and trust it across reboots"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/implementation-artifacts/1-7-see-the-whole-fleet-and-trust-it-across-reboots.md#464317c7"
+++

As an Operator, I want a Fleet listing that reflects reality and state that survives engine restarts and machine reboots, so that I can always answer "what is running and in what state." (FR-4, FR-10)

Acceptance checks:
ac1: AC-A (Fleet listing). Given several Agent Instances in different Lifecycle States when I list the Fleet then each row shows name, Agent kind, Lifecycle State, budget/cap status, and Usage Ledger totals, reflects any transition within 2 s... (line 24)
ac2: AC-B (reboot durability + reconciliation). Given a machine reboot while instances were running when the engine starts and I list the Fleet then every registration, budget, and ledger total is intact and previously-running instances show ... (line 26)
ac3: AC-C (≤1s usage-loss bound). And a crash of the engine itself loses at most 1 second of usage data (AD-6 per-event transactions).
ac4: The listing columns are complete AND honest (AC-A + scoping). kt agent list renders, per instance: Name, Kind (the Agent kind), Lifecycle State, Restarts (already present from 1-6), Budget/cap and Usage columns, and the Agent Home. Becau... (line 32)
ac5: --json is added to list (and show), serializing the AD-14/AD-12 shape (AC-A). A --json flag is added to AgentCommands::List and AgentCommands::Show (it exists TODAY only on the unrelated skills list/show — the Agent subcommands take no... (line 34)
ac6: The 2-second freshness bound is met by reading live state on every listing (AC-A). "reflects any transition within 2 seconds" is satisfied structurally: each kt agent list / --json invocation opens the engine and reads the CURRENT persis... (line 36)
ac7: Reboot durability is real and reconciled through the EXISTING orphan-adoption path (AC-B). A machine reboot = every prior agent process is gone (PIDs do not survive a reboot) AND the engine process is gone. On the next Engine::open, the ... (line 38)
ac8: Durability test: reopen over the same state dir loses nothing (AC-B / AC-C). An integration test proves the guarantee end-to-end by SIMULATING a reboot (a true reboot is infeasible in CI): register several instances in different states, ... (line 40)
ac9: CLI surface + output discipline (AD-12). kt agent list [--json] and kt agent show <name> [--json] honor the output discipline: the human table / JSON document → stdout; the Epic-3 metering-seed note and any read-back diagnostic → std... (line 42)

Status: done
Full text: _bmad-output/implementation-artifacts/1-7-see-the-whole-fleet-and-trust-it-across-reboots.md
