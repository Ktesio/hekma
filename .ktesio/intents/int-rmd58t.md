+++
id = "int-rmd58t"
kind = "intent"
title = "Deferred: Nothing on the wire reads a Run Key in this story (today's per-instance listener attributes by so..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (D...#12a09be1"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: the shared proxy's halves of R1.6/R1.8/R1.12) summary: Nothing on the wire reads a Run Key in this story (today's per-instance listener attributes by socket). The shared Metering Proxy must look a presented key up by hash in the snapshot's key index (RunSnapshot.keys, already published), refuse the next call after a revocation while calls already forwarded complete, answer an unknown or revoked key with a typed body that echoes nothing, and refuse a token in a URL (the listener already does — the proxy must keep it). KeyEntry.process_owner/la...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
