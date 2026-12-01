+++
id = "int-68mq5h"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-5: Start"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-5: Start/#6555f09d"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac15: FR-5: Start — The Operator can start a registered/stopped Agent Instance; the Engine launches it through its Adapter with the Agent Home's effective config, Skill Set, Memory Backing, and budgets applied.
ac16: FR-5: A successful start transitions starting → running and is visible in Fleet listing and events. (line 154)
ac17: FR-5: A failed start lands in failed with the Adapter's diagnostic preserved and surfaced; no zombie process remains. (line 155)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 151)
