+++
id = "int-d9basy"
kind = "intent"
title = "Story 14.2: Sessions across lifetimes (D4)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 14: ACP Backend Support.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Persist the last ACP session id alongside the spawn record (additive schema extension); on re-adoption, resume via `session/load` when the agent advertises `loadSession`, else `session/new` with an honest stderr note. Detach (epic-12) composes: the process survives the CLI exit; the session resumes on the next command's reattach. (line 1121)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1120)
