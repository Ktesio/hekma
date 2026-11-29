+++
id = "int-ad80nd"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-57: `hekma top`"
created = "2026-11-29"
supersedes = ["int-1jdmrm"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: The view shows each Run's Run Status, Control Depth, tokens per second, burn rate and budget left, refreshing within 2 seconds. `[ASSUMPTION: refresh bound placeholder.]` (line 645)
ac2: Hotkeys pause, stop, hold, raise a limit and attach (open a supervised Run's live output), each confirming exactly as the matching CLI verb does. (line 646)
ac3: At scale the view is exception-first and filterable by Selector (FR-50); it reads through the Control API, so it can point at a remote Service Host or Hub. (line 647)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
