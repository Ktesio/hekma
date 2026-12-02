+++
id = "int-x7vf6h"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-59: Telemetry at Run scale"
created = "2026-12-02"
supersedes = ["int-7q1tw7"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-59: Telemetry at Run scale/#ea2bebb5"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac224: FR-59: Telemetry at Run scale — Hekma's exported telemetry stays usable at millions of Runs.
ac225: FR-59: Exported metrics carry Control Depth, the name of the Policy that supplied the limit a metric reports on (the default Policy's name when none did; metrics not tied to one limit carry no Policy attribute), and only the label keys on an Operator allow-list (empty by default) as attributes, never a run id. An allow-listed key whose distinct values exceed a configured cap folds further values into one overflow value and raises a diagnostic. Per-Run detail rides exemplars and traces. [ASSUMPTION: cap placeholder.] (line 661)
ac226: FR-59: The change ships as the next version of FR-46's metrics exposition, under the §7 deprecation path. (line 662)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 658)
