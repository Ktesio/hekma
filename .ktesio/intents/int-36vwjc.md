+++
id = "int-36vwjc"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-35: Provision Skills to an Agent Instance"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-35: Provision Skills to an Agent Instance/#7a225428"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac101: FR-35: Provision Skills to an Agent Instance — The Operator can add a Skill (git source or local path) to an Agent Instance's Skill Set; the Engine installs it into the Agent Home, locked to an exact commit.
ac102: FR-35: The Skill Set lockfile in the Agent Home records source and commit for every Skill; re-provisioning from lock is byte-reproducible. (line 363)
ac103: FR-35: The Adapter is informed of the Skill Set location so the Agent can consume it; where the Agent has a native skills convention, the Adapter maps to it. [ASSUMPTION: mapping is the Adapter's job.] (line 364)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 360)
