+++
id = "int-fgbt6e"
kind = "intent"
title = "21.7: hekma top (FR-57)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 21.7: hekma top (FR-57)#f5eadc59"
+++

Live terminal view over the Control API: Run Status, Control Depth, tokens/s, burn rate, budget left; refresh ≤ 2 s; exception-first and Selector-filterable at scale. Hotkeys pause, stop, hold, raise a limit and attach, each confirming as the CLI verb does. Points at a local or remote Service Host (and later a Hub). *(Readiness 2026-10-30.)* Attach needs raw output over the Control API, which FR-41 allows only when explicitly enabled: record that switch and its authority in AD-20 before this story starts.

Part of: Epic 21: One Control Plane

Acceptance checks:
ac1: Live terminal view over the Control API: Run Status, Control Depth, tokens/s, burn rate, budget left; refresh ≤ 2 s; exception-first and Selector-filterable at scale. (line 1504)
ac2: Hotkeys pause, stop, hold, raise a limit and attach, each confirming as the CLI verb does. (line 1506)
ac3: Points at a local or remote Service Host (and later a Hub). (line 1507)
ac4: *(Readiness 2026-10-30.)* Attach needs raw output over the Control API, which FR-41 allows only when explicitly enabled: record that switch and its authority in AD-20 before this story starts. (line 1508)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1503)
