+++
id = "int-s56gdw"
kind = "intent"
title = "Deferred: The model text is masked on read (a credential-shaped value reads as [redacted]), not on write"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-4-per-call-recor...~5#aa396d76"
+++

source_spec: spec-19-4-per-call-records-for-hosts.md (Design Notes: Deferred-work decisions) summary: The model text is masked on read (a credential-shaped value reads as [redacted]), not on write; the stored value can still hold it. evidence: domain/calls.rs expose_model; the writer's record_model checks only length and visible ASCII. Trigger: the next change to what the proxy writes (mask in record_model too).

Deferred from: From spec-19-4 (per-call records for Hosts) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
