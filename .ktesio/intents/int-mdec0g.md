+++
id = "int-mdec0g"
kind = "intent"
title = "Wire hold, release, reroute and reject"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-4-wire-hold-release-reroute-reject.md#cfa837f9"
+++

Problem: The shared Metering Proxy (23-1) fenced calls but cannot steer them. The snapshot's Disposition carries only block bits, so a pause or stop Breach Action on a wire or announced Run still falls back to warn with a depth-fallback Anomaly, pause/resume/stop/drain on a child Run or a wire Run are refused (verb-unavailable, naming the depth), the hold/release/reroute/reject row of the verb table is available: false everywhere, and those verbs take no Selector. An Operator cannot pause a wire Run at all — not while a framework flow runs away, not to drain one, not to move it onto a che...

Acceptance checks:
ac1: Given a Run holding any mix of disposition reasons over itself or an ancestor (verb reject, breach block, breach stop, verb hold, breach pause, reroute), when a new call arrives, then the effective disposition is the highest per the prec... (line 53)
ac2: Given reasons of more than one kind on one Run, when a verb acts, then it clears only its own reason: release clears the hold reason and leaves reject, reroute and breach reasons standing (the answer says which remain); reroute --off cle... (line 54)
ac3: Given a held Run and three new calls arriving A, B, C, when the Run is released, then they leave the hold queue in arrival order (their upstream forwards then run concurrently, so the upstream may receive them in any order), each request... (line 55)
ac4: Given a call already forwarded when the hold lands, then it completes, is billed and meters normally — the hold's answer and the qualified pause note both say that calls already sent complete.
ac5: Given a held Run at the per-Run cap (or over the held-byte budget), when a new call arrives, then it gets the typed retryable hold-full response (503, x-should-retry: true, retry-after: 1), no upstream dial happens, a record with disposi... (line 57)
ac6: Given a Run with calls parked, then hekma ps shows the Run held with the held-call count and the oldest held call's age (human and --json, within the coalesce bound), the exception-first view lists it, and --json carries the Run's active... (line 58)
ac7: Given a held call that ends without a release — the client times out, the connection drops, the owning process exits, or the host crashes — then the per-call record carries which (client-timeout, disconnect, process-exit, crash), the... (line 59)
ac8: Given a call parked under a Run Key that is revoked before release (or whose Run ended, or whose scent mode moved to enforce, or that gained a reject reason), when the Run is released, then the parked call is re-validated against the cur... (line 60)
ac9: Given hekma binding route add <binding> <route> --upstream <url> and hekma reroute <run> --via <binding>/<route> on a Run with parked calls, then the parked calls are forwarded to the route's upstream (hold_end rerouted, disposition rero... (line 61)
ac10: Given a reroute whose route declares no custodied key while the Run's custodied key is not pinned for the route's origin, then the reroute is refused at set time with a remediation naming the origin and the key; given a route with its ow... (line 62)
ac11: Given hekma reject <run> with parked calls, then every parked call receives the typed non-retryable response (status 402, the proxy-wire v1 envelope, x-should-retry: false — the breach body byte for byte for breach reasons, the verb's ... (line 63)
ac12: Given a supervised Run with a wire path whose adapter declares pause unsupported, when the Operator pauses it, then the Run is held at the metering proxy, the CLI prints a qualifier note (stderr), the event carries the qualifier, hekma p... (line 64)
ac13: Given a wire or announced Run with a Policy pause action, when usage breaches it, then the Run's new calls hold (no depth-fallback Anomaly) until the ceiling is raised, which releases them; given a stop action there, then its calls are r... (line 65)
ac14: Given a held Run and a graceful host stop, then each parked call receives the retryable 503 hekma_hold_interrupted and a retried call is held again by the next host; given kill -9, then the calls fail as connection errors, every open_cal... (line 66)
ac15: Given an observed Run, then every hold-family verb fails fast naming the depth; given a supervised (no wire) Run, then it fails fast naming the Metering Source; given a Selector matching several Runs, then the verb lists the set, confirm... (line 67)
ac16: Given any held, rerouted or rejected call, then exactly one per-call record exists for it with its disposition and hold_end and no request or response byte, token or token id; no refusal body or note carries a limit, a total, an instance... (line 68)
ac17: Given the conformance fixture and the governance vectors, then every flipped cell verifies against a live engine, the vectors verify at their next minor version with the new executing cases, and every pre-existing case is unchanged.
ac18: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass covering money and the threat... (line 70)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-4-wire-hold-release-reroute-reject.md
