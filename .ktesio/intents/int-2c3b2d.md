+++
id = "int-2c3b2d"
kind = "intent"
title = "Story 22.2: The Run Key in the API-key slot — key custody by default (FR-53, AD-22)"
created = "2026-11-30"
supersedes = ["int-dqkp7b"]
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 22: Run Identity and Key Custody.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Supervised Runs whose provider key Hekma holds get the Run Key in their API-key variable and the proxy base URL; the proxy swaps in the real key, bound to its upstream origin over `https`. (line 1542)
ac2: Custody forces the child env allowlist, strips provider variables, refuses `File` / `Flag` targets. (line 1544)
ac3: Self-reported adapters without a Hekma-held key show `supervised (no wire)`; engine-observed adapters without one are refused at start with a remediation. (line 1545)
ac4: Host / Origin guard on the proxy; the threat model and stated limits in the docs. (line 1547)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1541)
