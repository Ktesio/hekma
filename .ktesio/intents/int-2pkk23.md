+++
id = "int-2pkk23"
kind = "intent"
title = "Deferred: Skip-arm-on-read-error in enforce_budget"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-1-governance-con...#90cd9158"
+++

source_spec: spec-19-1-governance-conformance-vectors.md (review round 1, 2026-10-23) summary: Skip-arm-on-read-error in enforce_budget — a failed totals/cost read degrades to 0 and the decision runs on the fabricated total (a zero ceiling fires a breach on a fabricated 0 total). Pre-existing 3-2/3-3 degrade-to-zero semantics; story 19-1 review round 1 added the surfaced-not-silent diagnostic (the supervisor's enforcement breadcrumb names the instance + the degraded scope, decisions unchanged). Changing the DECISION (skipping the arm / failing closed on a degraded read) is a money-path be...

Deferred from: Deferred from: review round 1 of spec-19-1 (2026-10-23)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
