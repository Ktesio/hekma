+++
id = "int-7hmwmz"
kind = "intent"
title = "Deferred: GET /v0/runs and GET /v0/events ignore unknown query parameters (a typo such as ?selectr= answers..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-5-hekma-ps.md (a...~3#07dd0006"
+++

source_spec: spec-21-5-hekma-ps.md (adversarial review 1, L6) summary: GET /v0/runs and GET /v0/events ignore unknown query parameters (a typo such as ?selectr= answers the unfiltered view with 200), and a duplicated parameter gets axum's plain-text rejection instead of the versioned envelope. This is the house convention for every query struct (ExportQuery, the Run reads); changing one route alone would make the API inconsistent, and changing all is a Control API contract change. evidence: hekma-host/src/control/routes.rs (RunsListQuery, ExportQuery), control/sse.rs (EventsStreamQuery) —...

Deferred from: Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
