+++
id = "int-scqhbj"
kind = "intent"
title = "24.5: otlp-metrics v2 (FR-59, AD-21)"
created = "2026-11-29"
tags = ["bmad", "story", "status-open"]
source = "_bmad-output/planning-artifacts/epics.md@Story 24.5: otlp-metrics v2 (FR-59, AD-21)#7c5fe7e6"
+++

hekma.run_id leaves metric attributes; hekma.control_depth, hekma.policy and allow-listed label keys (empty by default) with a cardinality cap and overflow fold; instance series bounded. Exemplars carry per-Run detail; https:// collectors supported. A versioned exposition change under AI-55's two-pass review; traces stay gated by the PRD §6 amendment.

Part of: Epic 24: Operability at Scale

Acceptance checks:
ac1: hekma.run_id leaves metric attributes; hekma.control_depth, hekma.policy and allow-listed label keys (empty by default) with a cardinality cap and overflow fold; instance series bounded. (line 1658)
ac2: Exemplars carry per-Run detail; https:// collectors supported. (line 1660)
ac3: A versioned exposition change under AI-55's two-pass review; traces stay gated by the PRD §6 amendment. (line 1661)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1657)
