+++
id = "int-zkrhrx"
kind = "intent"
title = "Scent-Check Modes"
created = "2026-12-02"
supersedes = ["int-71cezr"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-3-scent-check-modes.md#f0b57365"
+++

Problem: The three Scent-Check Modes exist only as data. Since 21-3 every Policy row carries scent_check, the one pure resolver resolves it through the tie order (off < shadow < enforce), and the stored per-Run resolution and the published snapshot carry it — but create/change refuses shadow/enforce with scent-unavailable, so no Operator can set a mode, nothing on the data path reads the resolved value, and PRD §13 Q9 (the default mode per environment) is undecided. The shared proxy (23-1) serves every call that has an upstream, whether or not it carries an identity; it refuses unknown a...

Acceptance checks:
ac1: Given hekma policy create p --selector env=prod --scent-check shadow and … --scent-check enforce (and the same through hekma policy change and POST/PATCH /v0/policies), then each succeeds, the row stores the mode, the change event carries it, --clear scent-check removes it, and no surface answers scent-unavailable anymore; off still round-trips.
ac2: Given an upgrade from a pre-22-3 state directory, then the default Policy's scent_check is still off, no write touched it or any other row, and a default Policy the Operator edited (any field) is byte-identical to its edited state (R3.6 — the off decision needs no upgrade write).
ac3: Given the mode × credential-state matrix (the I/O Impact Matrix below), for each cell, then the proxy's outcome, per-call record, counters and status code are exactly the table's — proven as one table-driven test over a hand-built snapshot plus end-to-end legs against the upstream fake.
ac4: Given a call with an unknown or revoked Run Key under each of off, shadow and enforce, then the answer is byte-for-byte 23-1's 401 hekma_unknown_credential / 401 hekma_credential_revoked, nothing is forwarded, and no unscented Anomaly or counter is raised for it (O4: the mode governs no-credential attribution, not failed authentication).
ac5: Given an enforce refusal, then the response is the typed 401 hekma_unscented_call body with x-should-retry: false, the upstream fake received nothing, a request body present was drained without being buffered whole, the body echoes no credential, no Run name and no content, a per-call record exists with disposition enforce, outcome refused, status 401, and a GET/HEAD/OPTIONS unscented call is refused the same way (no safe-method exemption — unlike block).
ac6: Given shadow, then an unscented call is served (the response relayed unchanged), the attributed Run gains the unscented Anomaly on the first such call with exactly one anomalies-changed event, hekma ps lists it, further unscented calls do not re-emit the event, a Policy change moving the Run to off or enforce clears the Anomaly in the same re-resolving job, and an enforce-refused call never sets it.
ac7: Given a Run latched under block and unscented under enforce, then the answer is the 402 fence body byte for byte (the fence is checked first) and the record says block; given warn, pause or stop, then each behaves identically under off, shadow and enforce (R3.3 — the mode never changes how Breach Actions behave).
ac8: Given a Caller-opened child Run beneath an enforce parent making an unscented call, then it is refused 401 hekma_unscented_call (the chain's strictest mode); given a hint-child beneath a valid Run Key under enforce, then it is served (scented through the key).
ac9: Given a Run Key tightening its own Run's mode through PATCH /v0/runs/{id}/limits with scent_check, then the effective mode rises (source caller in the resolution), the answer carries the effective mode, a lower value is refused with the caller-refusal class, the tighten never reaches a sibling or parent, and an Operator/Host sending scent_check on that route gets 422 naming the Policy surface.
ac10: Given telemetry, then no new OTLP v1 counter exists (22-1's precedent), the unscented counts surface through the Anomaly, the proxy's counters and the once-a-minute diagnostic, and the counter's landing with 24-5 is recorded in deferred-work (O7).
ac11: Given 10,000 unscented calls with randomized junk headers, then the counters and any series stay bounded and no client-supplied string or token becomes a label or log value (R3.5); the refusal body and diagnostics are static.
ac12: Given the state directory, then no schema step ran (user_version unchanged from whatever 23-1/22-2 landed), the new Anomaly and disposition values are data-only, and an older binary reading the directory skips the unknown anomaly name (the decode rule).
ac13: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed on the review's §7.9 and this spec's threat list) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-3-scent-check-modes.md
