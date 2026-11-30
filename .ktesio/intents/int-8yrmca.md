+++
id = "int-8yrmca"
kind = "intent"
title = "12.3: HTTPS upstream via vendored rustls+ring (AI-47a)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 12.3: HTTPS upstream via vendored rustls+ring (AI-47a)#7d18ba33"
+++

metering.upstream_base_url accepts https:// (rustls+ring, vendored — no system TLS dependency; the bundled-SQLite C-build precedent settled the philosophy question). The start-time https:// refusal error is replaced by a working forward; supply-chain teeth (audit/boundary review) updated for the new dependency tree.

Part of: Epic 12: Durable Detach & the Production-Usable Observed Channel

Acceptance checks:
ac1: metering.upstream_base_url accepts https:// (rustls+ring, vendored — no system TLS dependency; the bundled-SQLite C-build precedent settled the philosophy question). The start-time https:// refusal error is replaced by a working forwar... (line 1037)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1036)
