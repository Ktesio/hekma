+++
id = "int-jfx53m"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads"
created = "2026-11-29"
links = ["depends_on:int-4svmjc", "depends_on:int-bvmryh", "depends_on:int-h9yqy0", "depends_on:int-0h429p", "depends_on:int-n3yzx1", "depends_on:int-5dtcz7", "depends_on:int-bwzw9y", "depends_on:int-0fthtp", "depends_on:int-s3b3sb", "depends_on:int-2htbn8", "depends_on:int-ftqgvc", "depends_on:int-q89e1c", "depends_on:int-spw900", "depends_on:int-10na2v", "depends_on:int-2f3w15", "depends_on:int-m1771a", "depends_on:int-26xgmh", "depends_on:int-4d4nnz", "depends_on:int-961b4c", "depends_on:int-9ve2rc", "depends_on:int-g7dt9p", "depends_on:int-q1r1n8", "depends_on:int-g0vg72", "depends_on:int-yr7280", "depends_on:int-9zq9a4", "depends_on:int-b9atm4", "depends_on:int-pq2v5k", "depends_on:int-pz2c5z", "depends_on:int-rqnphd", "depends_on:int-17nak7", "depends_on:int-5220jw", "depends_on:int-2ash8x", "depends_on:int-b466c6", "depends_on:int-wg8mw9", "depends_on:int-wvv3mg", "depends_on:int-rjt403", "depends_on:int-v5ckzk", "depends_on:int-zc3m1d", "depends_on:int-4e55ss", "depends_on:int-hfe1ew", "depends_on:int-2tjt54", "depends_on:int-v5a1kh", "depends_on:int-vzjvqy", "depends_on:int-8bh4nc", "depends_on:int-svwhg0", "depends_on:int-xk8j9p", "depends_on:int-j30nck", "depends_on:int-5fsfe2", "depends_on:int-pacr48", "depends_on:int-vegdzf", "depends_on:int-818mak", "depends_on:int-1gf0sj", "depends_on:int-d1ertx", "depends_on:int-sgkvx3", "depends_on:int-54fnkj", "depends_on:int-k4wes9", "depends_on:int-ad80nd", "depends_on:int-08wzwk", "depends_on:int-t8ytbp", "depends_on:int-y570fw", "depends_on:int-z4mz54", "depends_on:int-g0sf4r"]
supersedes = ["int-p0xqs6"]
tags = ["bmad", "status-in-progress"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: The product PRD for Hekma, the control plane for agent workloads. Re-confirmed 2026-10-30 with the control-plane proposition (closes §13 Q5).

Its 196 acceptance checks are held verbatim, with the PRD's line numbers, in 62 child intents this one depends on: one per FR, plus the cross-cutting NFRs and the success measures.

Reading rule: a check marked "Amendment:" is a dated note inside an FR block; it binds over that FR's earlier checks where they differ.

Children:
- int-4svmjc: the Control Plane for Agent Workloads — FR-1: Register an Agent Instance
- int-bvmryh: the Control Plane for Agent Workloads — FR-2: Isolated Agent Home
- int-h9yqy0: the Control Plane for Agent Workloads — FR-3: Unregister / remove
- int-0h429p: the Control Plane for Agent Workloads — FR-4: Fleet visibility
- int-n3yzx1: the Control Plane for Agent Workloads — FR-5: Start
- int-5dtcz7: the Control Plane for Agent Workloads — FR-6: Stop
- int-bwzw9y: the Control Plane for Agent Workloads — FR-7: Pause / resume with honest semantics
- int-0fthtp: the Control Plane for Agent Workloads — FR-8: Defined state machine
- int-s3b3sb: the Control Plane for Agent Workloads — FR-9: Crash detection & Restart Policy
- int-2htbn8: the Control Plane for Agent Workloads — FR-10: State persistence across Engine restarts
- int-ftqgvc: the Control Plane for Agent Workloads — FR-11: Unified config model with precedence
- int-q89e1c: the Control Plane for Agent Workloads — FR-12: Adapter config mapping
- int-spw900: the Control Plane for Agent Workloads — FR-13: Effective-config inspection
- int-10na2v: the Control Plane for Agent Workloads — FR-14: Secrets handling
- int-2f3w15: the Control Plane for Agent Workloads — FR-15: Attach / detach Memory Backing
- int-m1771a: the Control Plane for Agent Workloads — FR-16: v1 Memory Backing set
- int-26xgmh: the Control Plane for Agent Workloads — FR-17: Memory portability boundary
- int-4d4nnz: the Control Plane for Agent Workloads — FR-18: Token Budgets
- int-961b4c: the Control Plane for Agent Workloads — FR-19: Metering ingestion
- int-9ve2rc: the Control Plane for Agent Workloads — FR-20: Rate & cost derivation
- int-g7dt9p: the Control Plane for Agent Workloads — FR-21: Cost Cap enforcement
- int-q1r1n8: the Control Plane for Agent Workloads — FR-22: Usage & cost visibility
- int-g0vg72: the Control Plane for Agent Workloads — FR-23: Estimate honesty
- int-yr7280: the Control Plane for Agent Workloads — FR-24: Send input
- int-9zq9a4: the Control Plane for Agent Workloads — FR-25: Stream output & logs
- int-b9atm4: the Control Plane for Agent Workloads — FR-26: Scriptable surface
- int-pq2v5k: the Control Plane for Agent Workloads — FR-27: Published Adapter Contract with Capability Declaration
- int-pz2c5z: the Control Plane for Agent Workloads — FR-28: Hermes reference Adapter
- int-rqnphd: the Control Plane for Agent Workloads — FR-29: Second-agent contract validation
- int-17nak7: the Control Plane for Agent Workloads — FR-30: Contract versioning
- int-5220jw: the Control Plane for Agent Workloads — FR-31: Engine library exposes full capability
- int-2ash8x: the Control Plane for Agent Workloads — FR-32: `kt` is built on the public Embedding Interface
- int-b466c6: the Control Plane for Agent Workloads — FR-33: Event & telemetry subscription
- int-wg8mw9: the Control Plane for Agent Workloads — FR-34: Embeds clean
- int-wvv3mg: the Control Plane for Agent Workloads — FR-35: Provision Skills to an Agent Instance
- int-rjt403: the Control Plane for Agent Workloads — FR-36: Skill Set lifecycle
- int-v5ckzk: the Control Plane for Agent Workloads — FR-37: Legacy command removal
- int-zc3m1d: the Control Plane for Agent Workloads — FR-38: Removal announcement at the release boundary
- int-4e55ss: the Control Plane for Agent Workloads — FR-39: Continuity of identity & channels
- int-hfe1ew: the Control Plane for Agent Workloads — FR-40: ACP backend support
- int-2tjt54: the Control Plane for Agent Workloads — FR-41: Service Host mode
- int-v5a1kh: the Control Plane for Agent Workloads — FR-42: Service-grade lifecycle
- int-vzjvqy: the Control Plane for Agent Workloads — FR-43: Governance at the wire and per unit of work
- int-8bh4nc: the Control Plane for Agent Workloads — FR-44: Portable governance semantics
- int-svwhg0: the Control Plane for Agent Workloads — FR-45: Reconciliation with confirmed actuals
- int-xk8j9p: the Control Plane for Agent Workloads — FR-46: OTLP telemetry export
- int-j30nck: the Control Plane for Agent Workloads — FR-47: Agents-in-CI recipe
- int-5fsfe2: the Control Plane for Agent Workloads — FR-48: Adapter gallery
- int-pacr48: the Control Plane for Agent Workloads — FR-49: Runs as first-class entities
- int-vegdzf: the Control Plane for Agent Workloads — FR-50: Listing and verbs at scale
- int-818mak: the Control Plane for Agent Workloads — FR-51: Discovered Runs
- int-1gf0sj: the Control Plane for Agent Workloads — FR-52: Self-announce and leases
- int-d1ertx: the Control Plane for Agent Workloads — FR-53: Run identity and key custody
- int-sgkvx3: the Control Plane for Agent Workloads — FR-54: Bypass detection
- int-54fnkj: the Control Plane for Agent Workloads — FR-55: Process continuity across Service Host restarts
- int-k4wes9: the Control Plane for Agent Workloads — FR-56: Wire hold, release and reroute
- int-ad80nd: the Control Plane for Agent Workloads — FR-57: `hekma top`
- int-08wzwk: the Control Plane for Agent Workloads — FR-58: Nodes and hub
- int-t8ytbp: the Control Plane for Agent Workloads — FR-59: Telemetry at Run scale
- int-y570fw: the Control Plane for Agent Workloads — FR-60: Policies
- int-z4mz54: the Control Plane for Agent Workloads — Cross-cutting non-functional requirements
- int-g0sf4r: the Control Plane for Agent Workloads — Success measures and counter-measures

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
