+++
id = "int-h6nfkw"
kind = "intent"
title = "Control API v0 — the host's local HTTP/JSON surface"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-17-3-control-api-v0.md#fee61c1b"
+++

Problem: The 17-2 host supervises continuously but answers only to OS signals — a Host that cannot link Rust (FR-41's premise) has no local surface to drive the engine it runs: lifecycle, config and budgets, fleet and status, usage, events (proposal :361-368).

Acceptance checks:
ac1: Given serve with --listen + --bearer-secret, every route answers a valid bearer and returns 401 without one; no route ever returns secret material or raw agent output.
ac2: Given an unresolvable bearer reference, the host refuses to start (typed, surfaced) rather than serving unauthenticated.
ac3: Given a running fake agent, /v0/fleet shows it and the lifecycle verbs drive it through the AD-15 states; stop honors window_secs.
ac4: Given a live run, SSE delivers events and a cursor pull resumes losslessly and idempotently; lag and torn tails are surfaced, never silent.
ac5: Given no --listen (the default), serve is byte-identical to 17-2; a bind conflict surfaces the address and exits nonzero.
ac6: Given handoff: the tree diff is recorded in the PR, the four house gates pass, coverage ≥ 95%.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-17-3-control-api-v0.md
