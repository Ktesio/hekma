+++
id = "int-xn0v60"
kind = "intent"
title = "Deferred: cancel-in-progress on main's CI cancels a run when the next merge lands: 20 of the last 40 main p..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: epic-24-retro-2026-12-01...~4#30f00597"
+++

source_spec: epic-24-retro-2026-12-01.md (F2) summary: cancel-in-progress on main's CI cancels a run when the next merge lands: 20 of the last 40 main push runs were cancelled, so main has no per-commit CI signal during a merge burst. That is how #451 plus #484 broke main with no run showing which merge did it. evidence: .github/workflows/ci.yml (concurrency:); gh run list --branch main. Trigger: AI-89, or the next red main during a merge burst.

Deferred from: From the Epic 19, 22, 23 and 24 retrospectives (closeout, 2026-12-01)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
