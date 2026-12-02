+++
id = "int-a2aj1g"
kind = "intent"
title = "Wire hold, release, reroute and reject: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-23-4-wire-hold-release-reroute-reject.md@Tasks & Acceptance (2)/#f9f33f45"
+++

Part of: Wire hold, release, reroute and reject

Acceptance checks:
ac14: Given a held Run and a graceful host stop, then each parked call receives the retryable 503 hekma_hold_interrupted and a retried call is held again by the next host; given kill -9, then the calls fail as connection errors, every open_calls row closes crash with hold_end crash at the next open, and the hold reason is in the first snapshot the restarted proxy reads — before it accepts a connection.
ac15: Given an observed Run, then every hold-family verb fails fast naming the depth; given a supervised (no wire) Run, then it fails fast naming the Metering Source; given a Selector matching several Runs, then the verb lists the set, confirms (or --yes), applies per Run through the set token, and reports success or refusal per Run with the existing exit classes.
ac16: Given any held, rerouted or rejected call, then exactly one per-call record exists for it with its disposition and hold_end and no request or response byte, token or token id; no refusal body or note carries a limit, a total, an instance name or a credential.
ac17: Given the conformance fixture and the governance vectors, then every flipped cell verifies against a live engine, the vectors verify at their next minor version with the new executing cases, and every pre-existing case is unchanged.
ac18: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass covering money and the threat list) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-4-wire-hold-release-reroute-reject.md (line 66)
