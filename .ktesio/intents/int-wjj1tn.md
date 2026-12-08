+++
id = "int-wjj1tn"
kind = "intent"
title = "Deferred: The CLI resolves a Selector locally (one indexed read of state.db, read-only), confirms, then lab..."
created = "2026-12-08"
supersedes = ["int-p3pyq2"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The CLI resolves a Selector locally (one ... ae36dc7e#e676badb"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: Selectors; Routing) summary: The CLI resolves a Selector locally (one indexed read of state.db, read-only), confirms, then labels exactly the listed ids with one PATCH /v0/runs/{id}/labels per Run through the local Service Host; the Control API has no Selector resolution or set token. evidence: crates/hekma/src/cli/label.rs (run, the routed write in apply), Engine::select_runs. Trigger: story 21.6 (Selector set tokens on the Control API and on every verb). resolved: story 21-6 (POST /v0/runs/select mints a set token; hekma label --selector selects through the host and applies ONE PATCH /v0/runs/labels; the lifecycle verbs and hekma budget ride the same cli/fanout.rs) 2026-11-12

Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
