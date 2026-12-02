+++
id = "int-dwrzz0"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads"
created = "2026-12-02"
links = ["depends_on:int-dyf5z2", "depends_on:int-dj6nqj", "depends_on:int-p9k4af", "depends_on:int-c96r63", "depends_on:int-68mq5h", "depends_on:int-p4v02p", "depends_on:int-4f76sr", "depends_on:int-a762pn", "depends_on:int-63mfzy", "depends_on:int-vt0qbk", "depends_on:int-6y867x", "depends_on:int-pk537v", "depends_on:int-neevvc", "depends_on:int-p8193c", "depends_on:int-yca116", "depends_on:int-r0wb12", "depends_on:int-ztwt4a", "depends_on:int-5kpqm8", "depends_on:int-2meqkj", "depends_on:int-jbp3zb", "depends_on:int-9mkwm6", "depends_on:int-15wgxt", "depends_on:int-1e5vyc", "depends_on:int-pngkee", "depends_on:int-571q3y", "depends_on:int-wmcaga", "depends_on:int-mqywwe", "depends_on:int-20xcw4", "depends_on:int-v93ktc", "depends_on:int-cp0x8m", "depends_on:int-h69h2q", "depends_on:int-tp8avk", "depends_on:int-pt8yds", "depends_on:int-z88d12", "depends_on:int-36vwjc", "depends_on:int-yqb784", "depends_on:int-cgf3yh", "depends_on:int-samfve", "depends_on:int-ft2g7q", "depends_on:int-mv1s2y", "depends_on:int-47v0t4", "depends_on:int-e236jz", "depends_on:int-0rfak6", "depends_on:int-fhtcr8", "depends_on:int-2r6bas", "depends_on:int-52jmp8", "depends_on:int-ez509s", "depends_on:int-cmezj8", "depends_on:int-zmf6n6", "depends_on:int-s4npkq", "depends_on:int-b0x71g", "depends_on:int-sydd0a", "depends_on:int-zdx4at", "depends_on:int-fhqp0e", "depends_on:int-qatzh4", "depends_on:int-h0byfh", "depends_on:int-j38hjf", "depends_on:int-234sj6", "depends_on:int-x7vf6h", "depends_on:int-gz8jxy", "depends_on:int-anwy04", "depends_on:int-syh6tm"]
supersedes = ["int-aj4wzt"]
tags = ["bmad", "status-in-progress"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: The product PRD for Hekma, the control plane for agent workloads. Re-confirmed 2026-10-30 with the control-plane proposition (closes §13 Q5).

Its 256 acceptance checks are in 62 part intents this one depends on, imported by ktb 0.0.18 from the PRD's own sections: one per FR, plus the cross-cutting NFRs and the success metrics. Each part keeps its PRD section as its source, so ktb check flags it when that section changes. Since ktb 0.0.18 every check is held whole.

Reading rule: where an FR block carries a dated amendment, it binds over that FR's earlier checks where they differ.

Replaces the hand-written split (2026-11-29), whose 62 child intents are retired by a history decision.

Parts:
- int-dyf5z2 FR-1: Register an Agent Instance
- int-dj6nqj FR-2: Isolated Agent Home
- int-p9k4af FR-3: Unregister / remove
- int-c96r63 FR-4: Fleet visibility
- int-68mq5h FR-5: Start
- int-p4v02p FR-6: Stop
- int-4f76sr FR-7: Pause / resume with honest semantics
- int-a762pn FR-8: Defined state machine
- int-63mfzy FR-9: Crash detection & Restart Policy
- int-vt0qbk FR-10: State persistence across Engine restarts
- int-6y867x FR-11: Unified config model with precedence
- int-pk537v FR-12: Adapter config mapping
- int-neevvc FR-13: Effective-config inspection
- int-p8193c FR-14: Secrets handling
- int-yca116 FR-15: Attach / detach Memory Backing
- int-r0wb12 FR-16: v1 Memory Backing set
- int-ztwt4a FR-17: Memory portability boundary
- int-5kpqm8 FR-18: Token Budgets
- int-2meqkj FR-19: Metering ingestion
- int-jbp3zb FR-20: Rate & cost derivation
- int-9mkwm6 FR-21: Cost Cap enforcement
- int-15wgxt FR-22: Usage & cost visibility
- int-1e5vyc FR-23: Estimate honesty
- int-pngkee FR-24: Send input
- int-571q3y FR-25: Stream output & logs
- int-wmcaga FR-26: Scriptable surface
- int-mqywwe FR-27: Published Adapter Contract with Capability Declaration
- int-20xcw4 FR-28: Hermes reference Adapter
- int-v93ktc FR-29: Second-agent contract validation
- int-cp0x8m FR-30: Contract versioning
- int-h69h2q FR-31: Engine library exposes full capability
- int-tp8avk FR-32: kt is built on the public Embedding Interface
- int-pt8yds FR-33: Event & telemetry subscription
- int-z88d12 FR-34: Embeds clean
- int-36vwjc FR-35: Provision Skills to an Agent Instance
- int-yqb784 FR-36: Skill Set lifecycle
- int-cgf3yh FR-37: Legacy command removal
- int-samfve FR-38: Removal announcement at the release boundary
- int-ft2g7q FR-39: Continuity of identity & channels
- int-mv1s2y FR-40: ACP backend support
- int-47v0t4 FR-41: Service Host mode
- int-e236jz FR-42: Service-grade lifecycle
- int-0rfak6 FR-43: Governance at the wire and per unit of work
- int-fhtcr8 FR-44: Portable governance semantics
- int-2r6bas FR-45: Reconciliation with confirmed actuals
- int-52jmp8 FR-46: OTLP telemetry export
- int-ez509s FR-47: Agents-in-CI recipe
- int-cmezj8 FR-48: Adapter gallery
- int-zmf6n6 FR-49: Runs as first-class entities
- int-s4npkq FR-50: Listing and verbs at scale
- int-b0x71g FR-51: Discovered Runs
- int-sydd0a FR-52: Self-announce and leases
- int-zdx4at FR-53: Run identity and key custody
- int-fhqp0e FR-54: Bypass detection
- int-qatzh4 FR-55: Process continuity across Service Host restarts
- int-h0byfh FR-56: Wire hold, release and reroute
- int-j38hjf FR-57: hekma top
- int-234sj6 FR-58: Nodes and hub
- int-x7vf6h FR-59: Telemetry at Run scale
- int-gz8jxy FR-60: Policies
- int-anwy04 11. Success Metrics
- int-syh6tm 5. Cross-Cutting NFRs

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
