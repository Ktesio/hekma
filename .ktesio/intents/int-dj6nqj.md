+++
id = "int-dj6nqj"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-2: Isolated Agent Home"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-2: Isolated Agent Home/#386229d5"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac6: FR-2: Isolated Agent Home — Each Agent Instance owns an Agent Home; nothing about one Agent Instance's config, state, logs, or Skill Set leaks into another's.
ac7: FR-2: Removing one Agent Instance leaves every other Agent Home byte-identical. (line 132)
ac8: FR-2: Two Agent Instances of the same Agent kind hold disjoint Agent Homes and can run concurrently with different config. [ASSUMPTION: concurrent same-kind instances supported.] (line 133)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 129)
