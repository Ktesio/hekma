+++
id = "dec-kx8dtx"
kind = "decision"
title = "Import-made copies of the hand-split epics.md stories and NFRs are duplicates"
created = "2026-11-29"
supersedes = ["int-y3ra50", "int-r7qc1c", "int-c6dbkc", "int-kp35mt", "int-yjey6f", "int-x1kcda", "int-b92aha", "int-rmq4rf", "int-y0s52d", "int-63f245", "int-8yrmca", "int-z8nvt7", "int-q8mvaz", "int-qarzzg", "int-kbhh36", "int-3jq57r", "int-cez92z", "int-tttwmb", "int-ajhagx", "int-pc2z3t", "int-5jvzm7", "int-a9ra3c", "int-e86y0d", "int-fgbt6e", "int-xjpnk6", "int-sjppch", "int-abtwqt", "int-9encmw", "int-dkqc7s", "int-0f6100", "int-vt51fa", "int-yge890", "int-nhyhbn", "int-a0xa2q", "int-mkd0s2", "int-wvynfs", "int-scqhbj"]
+++

Decision: ktb 0.0.7's import now creates an intent for each `epics.md` story and for the PRD's cross-cutting NFRs. Those already existed as records written out by hand during the migration (#477), which hold the same checks verbatim and carry each story's done state with evidence. Each import-made copy below is retired as a duplicate; the record it duplicates stays live. A later `ktb import` sees these sources as already imported, so it does not add them again.

Duplicates retired (import record → kept record):
- int-y3ra50 → int-z4mz54: Hekma — the Control Plane for Agent Workloads: 5. Cross-Cutting NFRs
- int-r7qc1c → int-1x8fc0: 6.1: Verify Hermes Agent surfaces from primary sources
- int-c6dbkc → int-2zff05: 8.1: Build the skills-provisioning foundation in ktesio-engine::skills
- int-kp35mt → int-fwgm63: 8.2: Provision Skills to a managed agent
- int-yjey6f → int-s9g3ts: 8.3: Manage each agent's Skill Set over time
- int-x1kcda → int-appx58: 8.4: Deprecate the legacy surface loudly and kindly — SUPERSEDED
- int-b92aha → int-n1dn9d: 8.5: Keep every install channel unbroken through the pivot
- int-rmq4rf → int-1ymd6f: 9.3: Reconcile the stale architecture and skill-manager docs (architect-owned)
- int-y0s52d → int-7vnyk0: 12.1: Detached start survives the CLI exit (AI-20, ratified option b)
- int-63f245 → int-j9kddp: 12.2: Streaming usage parse (AI-47b)
- int-8yrmca → int-jppj0j: 12.3: HTTPS upstream via vendored rustls+ring (AI-47a)
- int-z8nvt7 → int-fb92ze: 12.4: Observed-drain durability (retro F3 fold)
- int-q8mvaz → int-gsn7cv: 13.1: Close the memory.dir strip gap on the invocation-override path (epic-5 retro A1)
- int-qarzzg → int-2xe0mp: 13.2: Renegotiate the contract on the legacy start fallback (epic-6 retro B1)
- int-kbhh36 → int-b7tvn6: 13.3: Supervisor module boundary — the split study (epic-11 F-agg2, AD-18 carried debt)
- int-3jq57r → int-ww7sg7: 14.1: ACP transport core — the builtin acp kind (D1, D3, D6)
- int-cez92z → int-d9basy: 14.2: Sessions across lifetimes (D4)
- int-tttwmb → int-pq20x3: 14.3: ACP usage acquisition — tiered, honest (D2, AMENDED: metering is critical)
- int-ajhagx → int-09071y: 14.6: Cached tokens across the metering pipeline (D8, ACP-independent — FOUNDATION)
- int-pc2z3t → int-25a5g0: 14.5: Hermes-kind deprecation path (D7 — Islam's amendment, Hermes speaks ACP)
- int-5jvzm7 → int-vmkwck: 14.4: Verification & docs
- int-a9ra3c → int-4cxqhy: 19.4: Per-call records for Hosts
- int-e86y0d → int-8xpmkf: 19.5: Reconciliation ingestion — the reconciled label's first producer (FR-45, AD-8)
- int-fgbt6e → int-rbm9yv: 21.7: hekma top (FR-57)
- int-xjpnk6 → int-r2dzsc: 21.8: Gateway complement — identity headers and recipes (FR-51, PRD §8)
- int-sjppch → int-dqkp7b: 22.2: The Run Key in the API-key slot — key custody by default (FR-53, AD-22)
- int-abtwqt → int-25b4gs: 22.3: Scent-Check Modes (FR-53)
- int-9encmw → int-nnnh1a: 22.4: Bypass detection in the Shim (FR-54, AD-23)
- int-dkqc7s → int-yncbfd: 22.5: An authenticated proxy beyond loopback (FR-51, AD-20, AD-26)
- int-0f6100 → int-p1tb4z: 23.2: Self-announce, run identities and Leases (FR-52)
- int-vt51fa → int-ek82xf: 23.3: Inbound OTLP and observed Runs (AD-28)
- int-yge890 → int-egs19s: 23.4: Wire hold, release, reroute and reject (FR-56, FR-43, FR-7)
- int-nhyhbn → int-j4tews: 24.1: One Shim per supervised process (AD-23)
- int-a0xa2q → int-0y580c: 24.2: Handoff Mode and in-place upgrades (FR-55, FR-41, AD-20, AD-23, AD-26)
- int-mkd0s2 → int-p4d8hf: 24.3: Crash recovery and registry completeness (FR-55, NFR-1, NFR-9)
- int-wvynfs → int-58etsg: 24.4: Scale substrate and the Run-scale benchmark (NFR-4, AD-18, AD-25, AD-27)
- int-scqhbj → int-rg1tyf: 24.5: otlp-metrics v2 (FR-59, AD-21)
