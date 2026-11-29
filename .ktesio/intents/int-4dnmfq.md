+++
id = "int-4dnmfq"
kind = "intent"
title = "Deferred: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (s...~3#4dbb4048"
+++

source_spec: spec-22-1-run-keys.md (security review pass 2, L5 remainder) summary: The metering listener's exposed-credential queue holds 64 distinct values between two reaper drains; past that a credential seen in a URL is refused but not revoked. Fix round 3 made the drop visible (counted, and the next drain writes a diagnostic naming hekma run revoke-keys), but it does not revoke synchronously: the listener task holds no engine or store handle, so a revocation from it needs a new seam (a channel to the supervisor, or a resolver over the published key index that prefers values that resolv...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
