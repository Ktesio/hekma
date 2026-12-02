+++
id = "int-q490d9"
kind = "intent"
title = "Deferred: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains"
created = "2026-12-02"
supersedes = ["int-4dnmfq"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The metering listener's exposed-credentia... f994c970#037b9479"
+++

source_spec: spec-22-1-run-keys.md (security review pass 2, L5 remainder) summary: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains; past that a credential seen in a URL is refused but not revoked. Fix round 3 made the drop visible (counted, and the next drain writes a diagnostic naming hekma run revoke-keys), but it does not revoke synchronously: the listener task holds no engine or store handle, so a revocation from it needs a new seam (a channel to the supervisor, or a resolver over the published key index that prefers values that resolve). Impact is small: the listener refuses before dialling upstream and keeps no log, so the dropped value never reached a third-party log. evidence: metering/listener.rs (ExposedTokens, note_exposed, EXPOSED_QUEUE_MAX), domain/supervisor/usage.rs (drain_exposed_for). Trigger: story 23.1 (the shared proxy reworks the forwarding path and owns its revocation).

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
