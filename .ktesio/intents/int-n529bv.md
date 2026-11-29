+++
id = "int-n529bv"
kind = "intent"
title = "Story 18.3: Exit-code classes and the stable-window reset"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 18: Service-Grade Lifecycle.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Declared restart-requested codes (e.g. 75) relaunch without charging the crash loop. (line 1249)
ac2: Declared clean codes are not crashes. (line 1250)
ac3: The consecutive-failure counter resets after a stable running window. (line 1251)
ac4: FR-9's `always` is recorded as subsumed. (line 1252)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1248)
