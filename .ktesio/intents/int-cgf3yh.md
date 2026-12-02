+++
id = "int-cgf3yh"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-37: Legacy command removal"
created = "2026-12-02"
supersedes = ["int-hhc0nm"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-37: Legacy command removal/#7e0ca856"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac106: FR-37: Legacy command removal — The general-purpose skills commands (project-level skills.json workflow) are removed outright at v0.6.0 — no transitional notice-emitting surface and no shim layer. The replacement is kt agent …; the removal and a migration pointer are published at the release boundary (FR-38). [FIXED — amended in epics.md and ratified by Islam 2026-07-14 (Epic 9, story 9-3 Part B); AD-16 Correction in ARCHITECTURE-SPINE.md; shipped in 39f0a57 / PR #114. Supersedes the notice-window policy this FR previously specified.]
ac107: FR-37: From v0.6.0 no retired legacy skills command name resolves at the top level of kt: the names are absent, not deprecated — asserted in the CLI surface test rather than by counting notices. (line 374)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 371)
