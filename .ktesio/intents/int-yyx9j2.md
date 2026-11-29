+++
id = "int-yyx9j2"
kind = "intent"
title = "Deferred: The CLI resolves a Selector locally (one indexed read of state.db, read-only), confirms, then lab..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-9-bound-labels.m...~2#9314bb01"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: Selectors; Routing) summary: The CLI resolves a Selector locally (one indexed read of state.db, read-only), confirms, then labels exactly the listed ids with one PATCH /v0/runs/{id}/labels per Run through the local Service Host; the Control API has no Selector resolution or set token. evidence: crates/hekma/src/cli/label.rs (run, the routed write in apply), Engine::select_runs. Trigger: story 21.6 (Selector set tokens on the Control API and on every verb). resolved: story 21-6 (POST /v0/runs/select mints a set token; hekma label --select...

Deferred from: Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
