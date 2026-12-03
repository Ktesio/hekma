+++
id = "int-kpyhns"
kind = "intent"
title = "Deferred: Nothing on the wire reads a Run Key in this story (today's per-instance listener attributes by so..."
created = "2026-12-03"
supersedes = ["int-n3r776"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Nothing on the wire reads a Run Key in th... b170765b#056f5e7a"
+++

source_spec: spec-22-1-run-keys.md (Deferrals: the shared proxy's halves of R1.6/R1.8/R1.12) summary: Nothing on the wire reads a Run Key in this story (today's per-instance listener attributes by socket). The shared Metering Proxy must look a presented key up by hash in the snapshot's key index (RunSnapshot.keys, already published), refuse the next call after a revocation while calls already forwarded complete, answer an unknown or revoked key with a typed body that echoes nothing, and refuse a token in a URL (the listener already does — the proxy must keep it). KeyEntry.process_owner/launch_generation carry what P5's loopback rule needs there. evidence: domain/runs/snapshot.rs (KeyEntry, RunSnapshot::key), metering/listener.rs (credential_in_url_response, the x-hekma-run-key strip). Trigger: story 23.1 (the shared proxy and X-Hekma-Run-Key identification). resolved: story 23-1 (metering/proxy/identify.rs looks a presented key up by hash in snapshot.keys, answers a revoked key KeyVerdict::Revoked from the recently-revoked set and unknown otherwise, and refuses a credential in the URL with Refusal::CredentialInUrl) 2026-12-01

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
