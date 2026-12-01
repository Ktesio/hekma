+++
id = "int-j38hjf"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-57: hekma top"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-57: hekma top/#1b2eae50"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac216: FR-57: hekma top — The Operator can watch Runs live in the terminal and act on them.
ac217: FR-57: The view shows each Run's Run Status, Control Depth, tokens per second, burn rate and budget left, refreshing within 2 seconds. [ASSUMPTION: refresh bound placeholder.] (line 645)
ac218: FR-57: Hotkeys pause, stop, hold, raise a limit and attach (open a supervised Run's live output), each confirming exactly as the matching CLI verb does. (line 646)
ac219: FR-57: At scale the view is exception-first and filterable by Selector (FR-50); it reads through the Control API, so it can point at a remote Service Host or Hub. (line 647)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 642)
