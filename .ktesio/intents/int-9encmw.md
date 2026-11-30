+++
id = "int-9encmw"
kind = "intent"
title = "22.4: Bypass detection in the Shim (FR-54, AD-23)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 22.4: Bypass detection in the Shim (FR-54, AD-23)#4664c8f3"
+++

Runs after 24.1: each Shim compares its process tree's TCP connections with the resolved provider-host list, per OS in backends/. A bypass is an Anomaly naming the Run and host, plus an OTLP counter by host; supervised (no wire) Runs get an informational note instead. An OS without an implementation reports "unavailable", never clean.

Part of: Epic 22: Run Identity and Key Custody

Acceptance checks:
ac1: Runs after 24.1: each Shim compares its process tree's TCP connections with the resolved provider-host list, per OS in backends/. (line 1558)
ac2: A bypass is an Anomaly naming the Run and host, plus an OTLP counter by host; supervised (no wire) Runs get an informational note instead. (line 1560)
ac3: An OS without an implementation reports "unavailable", never clean. (line 1562)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1557)
