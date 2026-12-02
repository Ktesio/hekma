+++
id = "int-kyejba"
kind = "intent"
title = "Product Brief: Ktesio — Unified Personal-Agent Runtime Engine"
created = "2026-12-02"
supersedes = ["int-q0eret"]
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/briefs/brief-ktesio-2026-07-02/brief.md#debb9fb2"
+++

Running a personal AI agent today means living inside whatever runner its authors shipped. Each agent has its own way to start and stop, its own config file, its own idea of memory, and — critically — its own (or no) answer to "how much is this costing me and how do I stop it before it runs away." Run a *second* agent on a different stack and none of that knowledge transfers: you relearn lifecycle, config, and cost controls per agent, with no consistent way to cap spend or operate them as a fleet.

Acceptance checks:
ac1: Cost-cap efficacy: in test, an agent driven past its dollar cap is reliably paused/stopped (target: 100% of runaway scenarios bounded). [ASSUMPTION]
ac2: Adapter effort: a competent developer can make a new, structurally different agent fully runnable by writing only an adapter, within a defined time budget (e.g. ≤ 1 day). [ASSUMPTION]
ac3: Second-agent proof: the contract is validated against an agent that is *not* the reference agent before v1 is done (binary; from the design directive). [FIXED as a gate; framed as success criterion.]
ac4: Engine embeddability: the CLI itself consumes the engine's public interface — proof a host can too (binary: kt is built on the same engine surface a host would embed). [ASSUMPTION — proposed signal for the dual-delivery mandate.]
ac5: Engineering gates (carried, non-negotiable): every feature reachable via kt; test coverage ≥ 95%; Linux/macOS/Windows parity; docs updated with the code; graceful degradation on partial failure. [FIXED — from the retired constitution / AGENTS.md.]
ac6: Adoption (if public): installs / active operators / agents-run-through-Ktesio. [ASSUMPTION — depends on whether this is a public product or a personal/portfolio tool; see licensing open question.]

Status: updated
Full text: _bmad-output/planning-artifacts/briefs/brief-ktesio-2026-07-02/brief.md
