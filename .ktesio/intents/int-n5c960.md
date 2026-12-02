+++
id = "int-n5c960"
kind = "intent"
title = "Deferred: GET /v0/runs and GET /v0/events ignore unknown query parameters (a typo such as ?selectr= answers..."
created = "2026-12-02"
supersedes = ["int-7hmwmz"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@GET /v0/runs and GET /v0/events ignore un... 9ad01c7a#29ddfada"
+++

source_spec: spec-21-5-hekma-ps.md (adversarial review 1, L6) summary: GET /v0/runs and GET /v0/events ignore unknown query parameters (a typo such as ?selectr= answers the unfiltered view with 200), and a duplicated parameter gets axum's plain-text rejection instead of the versioned envelope. This is the house convention for every query struct (ExportQuery, the Run reads); changing one route alone would make the API inconsistent, and changing all is a Control API contract change. evidence: hekma-host/src/control/routes.rs (RunsListQuery, ExportQuery), control/sse.rs (EventsStreamQuery) — no query struct uses deny_unknown_fields. Trigger: a Control API v1 contract pass, or a user report of a silently ignored parameter.

Deferred from: implementation of spec-21-5-hekma-ps (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
