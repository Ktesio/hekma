+++
id = "int-fvq9g4"
kind = "intent"
title = "Story 17.1: Host-mode spec — the shim crate and the lock model (D1, D2; spec stage, AI-58)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: Settle the two decisions this proposal leaves to measurement:

Part of Epic 17: Service Host.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: **The host crate.** Its name, its HTTP stack under an NFR-8 review, and its AD-2 boundary entry. The CLI stays synchronous and the engine transport-agnostic. (line 1184)
ac2: **The lock model.** AD-18's reopen trigger (1) fires here. Measure the serve shape against NFR-4 by the 7-5 method, then either re-ratify the coarse two-mutex model with that evidence or activate the archived per-instance plan. (line 1186)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1182)
