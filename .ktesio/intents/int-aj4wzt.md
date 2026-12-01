+++
id = "int-aj4wzt"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads"
created = "2026-12-01"
links = ["depends_on:int-dyf5z2", "depends_on:int-dj6nqj", "depends_on:int-p9k4af", "depends_on:int-c96r63", "depends_on:int-68mq5h", "depends_on:int-p4v02p", "depends_on:int-radbh5", "depends_on:int-a762pn", "depends_on:int-c09wje", "depends_on:int-vt0qbk", "depends_on:int-6y867x", "depends_on:int-pk537v", "depends_on:int-neevvc", "depends_on:int-cycd61", "depends_on:int-yca116", "depends_on:int-g3qjcb", "depends_on:int-ztwt4a", "depends_on:int-5kpqm8", "depends_on:int-xcr6f9", "depends_on:int-jbp3zb", "depends_on:int-yee0v1", "depends_on:int-15wgxt", "depends_on:int-1e5vyc", "depends_on:int-pngkee", "depends_on:int-571q3y", "depends_on:int-wmcaga", "depends_on:int-a7grqh", "depends_on:int-m2np8n", "depends_on:int-ze15k7", "depends_on:int-cp0x8m", "depends_on:int-h69h2q", "depends_on:int-tp8avk", "depends_on:int-pt8yds", "depends_on:int-z88d12", "depends_on:int-36vwjc", "depends_on:int-yqb784", "depends_on:int-hhc0nm", "depends_on:int-vwpef2", "depends_on:int-arak6s", "depends_on:int-z8w9p2", "depends_on:int-ara8g8", "depends_on:int-x25sem", "depends_on:int-eat06a", "depends_on:int-fhtcr8", "depends_on:int-2r6bas", "depends_on:int-ndv97d", "depends_on:int-ddenwb", "depends_on:int-m8byjh", "depends_on:int-a7d8p2", "depends_on:int-65ym26", "depends_on:int-0s6bz4", "depends_on:int-z9nz8p", "depends_on:int-0jr6rx", "depends_on:int-fhqp0e", "depends_on:int-rtpgr3", "depends_on:int-nts5ww", "depends_on:int-j38hjf", "depends_on:int-n4kqk9", "depends_on:int-7q1tw7", "depends_on:int-b4ymj6", "depends_on:int-ee2ty7", "depends_on:int-2e77k8"]
supersedes = ["int-jfx53m"]
tags = ["bmad", "status-in-progress"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: The product PRD for Hekma, the control plane for agent workloads. Re-confirmed 2026-10-30 with the control-plane proposition (closes §13 Q5).

Its 256 acceptance checks are in 62 part intents this one depends on, imported by ktb 0.0.16 from the PRD's own sections: one per FR, plus the cross-cutting NFRs and the success metrics. Each part keeps its PRD section as its source, so ktb check flags it when that section changes. Checks longer than one line are cut short with the PRD line number; the PRD holds the full text.

Reading rule: where an FR block carries a dated amendment, it binds over that FR's earlier checks where they differ.

Replaces the hand-written split (2026-11-29), whose 62 child intents are retired by a history decision.

Parts:
- int-dyf5z2 FR-1: Register an Agent Instance
- int-dj6nqj FR-2: Isolated Agent Home
- int-p9k4af FR-3: Unregister / remove
- int-c96r63 FR-4: Fleet visibility
- int-68mq5h FR-5: Start
- int-p4v02p FR-6: Stop
- int-radbh5 FR-7: Pause / resume with honest semantics
- int-a762pn FR-8: Defined state machine
- int-c09wje FR-9: Crash detection & Restart Policy
- int-vt0qbk FR-10: State persistence across Engine restarts
- int-6y867x FR-11: Unified config model with precedence
- int-pk537v FR-12: Adapter config mapping
- int-neevvc FR-13: Effective-config inspection
- int-cycd61 FR-14: Secrets handling
- int-yca116 FR-15: Attach / detach Memory Backing
- int-g3qjcb FR-16: v1 Memory Backing set
- int-ztwt4a FR-17: Memory portability boundary
- int-5kpqm8 FR-18: Token Budgets
- int-xcr6f9 FR-19: Metering ingestion
- int-jbp3zb FR-20: Rate & cost derivation
- int-yee0v1 FR-21: Cost Cap enforcement
- int-15wgxt FR-22: Usage & cost visibility
- int-1e5vyc FR-23: Estimate honesty
- int-pngkee FR-24: Send input
- int-571q3y FR-25: Stream output & logs
- int-wmcaga FR-26: Scriptable surface
- int-a7grqh FR-27: Published Adapter Contract with Capability Declaration
- int-m2np8n FR-28: Hermes reference Adapter
- int-ze15k7 FR-29: Second-agent contract validation
- int-cp0x8m FR-30: Contract versioning
- int-h69h2q FR-31: Engine library exposes full capability
- int-tp8avk FR-32: kt is built on the public Embedding Interface
- int-pt8yds FR-33: Event & telemetry subscription
- int-z88d12 FR-34: Embeds clean
- int-36vwjc FR-35: Provision Skills to an Agent Instance
- int-yqb784 FR-36: Skill Set lifecycle
- int-hhc0nm FR-37: Legacy command removal
- int-vwpef2 FR-38: Removal announcement at the release boundary
- int-arak6s FR-39: Continuity of identity & channels
- int-z8w9p2 FR-40: ACP backend support
- int-ara8g8 FR-41: Service Host mode
- int-x25sem FR-42: Service-grade lifecycle
- int-eat06a FR-43: Governance at the wire and per unit of work
- int-fhtcr8 FR-44: Portable governance semantics
- int-2r6bas FR-45: Reconciliation with confirmed actuals
- int-ndv97d FR-46: OTLP telemetry export
- int-ddenwb FR-47: Agents-in-CI recipe
- int-m8byjh FR-48: Adapter gallery
- int-a7d8p2 FR-49: Runs as first-class entities
- int-65ym26 FR-50: Listing and verbs at scale
- int-0s6bz4 FR-51: Discovered Runs
- int-z9nz8p FR-52: Self-announce and leases
- int-0jr6rx FR-53: Run identity and key custody
- int-fhqp0e FR-54: Bypass detection
- int-rtpgr3 FR-55: Process continuity across Service Host restarts
- int-nts5ww FR-56: Wire hold, release and reroute
- int-j38hjf FR-57: hekma top
- int-n4kqk9 FR-58: Nodes and hub
- int-7q1tw7 FR-59: Telemetry at Run scale
- int-b4ymj6 FR-60: Policies
- int-ee2ty7 11. Success Metrics
- int-2e77k8 5. Cross-Cutting NFRs

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
