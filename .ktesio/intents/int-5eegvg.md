+++
id = "int-5eegvg"
kind = "intent"
title = "Deferred: hk_ann_ announce credentials have their format, class, store CHECK value, key-index slot and auth..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...~4#69c973b2"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: announce credentials) summary: hk_ann_ announce credentials have their format, class, store CHECK value, key-index slot and authority-matrix row (Heartbeat, OtlpIntake — no route yet), but nothing issues one: there is no endpoint binding to scope one to, and no announce endpoint or heartbeat route. evidence: domain/credential.rs (TokenClass::Announce), crates/hekma-host/src/control/auth.rs (the matrix). Trigger: story 23.1 (hekma binding, announce-credential issuance) and story 23.2 (the announce endpoint, heartbeats and Leases).

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
