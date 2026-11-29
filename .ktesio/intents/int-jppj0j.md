+++
id = "int-jppj0j"
kind = "intent"
title = "Story 12.3: HTTPS upstream via vendored rustls+ring (AI-47a)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 12: Durable Detach & the Production-Usable Observed Channel.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: `metering.upstream_base_url` accepts `https://` (rustls+ring, vendored — no system TLS dependency; the bundled-SQLite C-build precedent settled the philosophy question). The start-time `https://` refusal error is replaced by a working forward; supply-chain teeth (audit/boundary review) updated for the new dependency tree. (line 1037)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1036)
