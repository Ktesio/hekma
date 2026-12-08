+++
id = "int-7ecq7p"
kind = "intent"
title = "Deferred: hk_ann_ announce credentials have their format, class, store CHECK value, key-index slot and auth..."
created = "2026-12-08"
supersedes = ["int-6ckhkf"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hk_ann_ announce credentials have their f... 61a1a944#b3d8f4d9"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: announce credentials) summary: hk_ann_ announce credentials have their format, class, store CHECK value, key-index slot and authority-matrix row (Heartbeat, OtlpIntake — no route yet), but nothing issues one: there is no endpoint binding to scope one to, and no announce endpoint or heartbeat route. evidence: domain/credential.rs (TokenClass::Announce), crates/hekma-host/src/control/auth.rs (the matrix). Trigger: story 23.1 (hekma binding, announce-credential issuance) and story 23.2 (the announce endpoint, heartbeats and Leases). resolved: story 23-2 (POST /v0/runs/announce, POST /v0/runs/{id}/heartbeat and close by the creating credential; the matrix opens Announce → Announce | Heartbeat | OtlpIntake | RunClose) 2026-11-13 resolved-too: story 23-3 (the OtlpIntake cell has its route, POST /v1/metrics) 2026-11-13

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
