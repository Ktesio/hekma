+++
id = "int-ane33m"
kind = "intent"
title = "Deferred: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains"
created = "2026-12-03"
supersedes = ["int-q490d9"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The metering listener's exposed-credentia... f994c970#813c061f"
+++

source_spec: spec-22-1-run-keys.md (security review pass 2, L5 remainder) summary: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains; past that a credential seen in a URL is refused but not revoked. Fix round 3 made the drop visible (counted, and the next drain writes a diagnostic naming hekma run revoke-keys), but it does not revoke synchronously: the listener task holds no engine or store handle, so a revocation from it needs a new seam (a channel to the supervisor, or a resolver over the published key index that prefers values that resolve). Impact is small: the listener refuses before dialling upstream and keeps no log, so the dropped value never reached a third-party log. evidence: metering/listener.rs (ExposedTokens, note_exposed, EXPOSED_QUEUE_MAX), domain/supervisor/usage.rs (drain_exposed_for). Trigger: story 23.1 (the shared proxy reworks the forwarding path and owns its revocation). resolved: story 23-1 (obsolete: the per-instance listener and its ExposedTokens queue were retired in ad62a930; the shared proxy refuses a credential in the URL in metering/proxy/identify.rs before dialling and by design does not revoke it, docs/metering-proxy.md; no queue is left to overflow) 2026-12-01

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
