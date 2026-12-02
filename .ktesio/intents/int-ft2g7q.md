+++
id = "int-ft2g7q"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-39: Continuity of identity & channels"
created = "2026-12-02"
supersedes = ["int-arak6s"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-39: Continuity of identity & channels/#63346621"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac110: FR-39: Continuity of identity & channels — The kt binary name, crates.io package, Homebrew tap, and install scripts carry over through the pivot; a legacy user upgrading gets a working, repositioned tool whose retired commands are documented at the release boundary — not a silent breakage. [FIXED — ratified by Islam 2026-07-14 (Epic 9, story 9-3 Part B); AD-16 Correction in ARCHITECTURE-SPINE.md; shipped in 39f0a57 / PR #114. Continuity of identity and channels stands as written; only the notice-window half of this FR is struck.]
ac111: FR-39: Upgrading from v0.5.0 via each published channel yields a working kt whose surface is the agent runner plus binary self-maintenance; the retired legacy command names are absent, and their removal is stated in the v0.6.0 release notes the upgrade points at. (line 388)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 385)
