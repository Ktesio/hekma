+++
id = "int-hg3trt"
kind = "intent"
title = "Deferred: A header announce whose pair cannot be minted (the OS random source failed) still claims the iden..."
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-2-self-announce-...~5#d7efda09"
+++

source_spec: spec-23-2-self-announce-run-identities-and-leases.md (Design Notes: the header channel) summary: A header announce whose pair cannot be minted (the OS random source failed) still claims the identity and creates the Run, with no credentials; the call is served, and the client has no key to present. evidence: metering/proxy/forward.rs (claim_announce). Trigger: a report of an RNG failure on a host.

Deferred from: From spec-23-2 (announce and Leases) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
