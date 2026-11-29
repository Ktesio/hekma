+++
id = "int-cez92z"
kind = "intent"
title = "14.2: Sessions across lifetimes (D4)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 14.2: Sessions across lifetimes (D4)#5a0cdc82"
+++

Persist the last ACP session id alongside the spawn record (additive schema extension); on re-adoption, resume via session/load when the agent advertises loadSession, else session/new with an honest stderr note. Detach (epic-12) composes: the process survives the CLI exit; the session resumes on the next command's reattach.

Part of: Epic 14: ACP Backend Support

Acceptance checks:
ac1: Persist the last ACP session id alongside the spawn record (additive schema extension); on re-adoption, resume via session/load when the agent advertises loadSession, else session/new with an honest stderr note. Detach (epic-12) composes... (line 1121)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1120)
