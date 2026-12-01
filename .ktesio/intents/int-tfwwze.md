+++
id = "int-tfwwze"
kind = "intent"
title = "Inbound OTLP and `observed` Runs"
created = "2026-11-30"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-3-inbound-otlp-and-observed-runs.md#36ed67cb"
+++

Problem: The observed Control Depth has no producer. ControlDepth::Observed, its verb × depth cells (list and usage from its telemetry, budgets and warn honored, every acting verb fails fast), the Glossary's strict ladder and the FR-19 amendment ("observed Runs carry only the usage their own telemetry reports, labeled estimated") all exist on paper — the 2026-10-30 reviews called the depth a GAP and the fix pass answered them with FR-51's inbound-OTLP bullet — but nothing in Hekma accepts telemetry from a client: a framework flow that only exports OTel cannot become a Run, FR-52's thir...

Acceptance checks:
ac1: Given hekma serve with binding openai and its active hk_ann_ credential, when a client POSTs a well-formed OTLP/HTTP+JSON metrics batch to the Control API's /v1/metrics with authorization: Bearer hk_ann_…, then the answer is 200, the b... (line 43)
ac2: Given a first batch whose resource attributes carry hekma.run.external_id=job-7 and hekma.label.team=core, then exactly one Run exists with identity binding:openai/job-7, depth observed (wire_path: false), the binding's bound labels plus... (line 44)
ac3: Given a hint split job-7 already discovered on binding openai (a wire Run) — or the same identity announced through 23-2's header or endpoint channel — when telemetry arrives for job-7, then it is ONE Run: the id is kept, the depth i... (line 45)
ac4: Given a first post whose gen_ai.client.token_usage sums are input=1200/cached=100 and a second whose input=1500/cached=100, then exactly two usage rows exist for the Run with metering_source: "telemetry-reported", instance NULL and call ... (line 46)
ac5: Given a third post whose input sum is 200 (the client restarted its counter), then the committed delta is 200, the stored counter is 200, and one rate-limited diagnostic notes the re-base; given a post repeating unchanged cumulative valu... (line 47)
ac6: Given a Run whose calls pass through the Metering Proxy (proxied usage rows exist, wire_path: true), when its telemetry arrives, then NO telemetry usage row is committed for it, the skipped points are reported in partialSuccess.rejectedD... (line 48)
ac7: Given an observed Run with a per-run Token Budget and telemetry deltas that cross it, then the breach commits in the same transaction exactly as a proxied crossing would under the resolved action — warn fires its loud signals (event, h... (line 49)
ac8: Given a malformed JSON body, then 400 with the typed Control API error envelope and nothing parsed; given well-formed batches carrying a point without gen_ai.token.type, a histogram or gauge gen_ai.client.token_usage family, an unknown m... (line 50)
ac9: Given content-type: application/x-protobuf or a gRPC content type, then 415 with a static body naming the documented Collector translation and nothing parsed; given application/json; charset=utf-8, then the batch is accepted; given a bod... (line 51)
ac10: Given a binding at 23-2's open-identity cap when a new identity's telemetry arrives, then 409 too-many-children (the endpoint channel's code) and no Run is created; given the writer job not acking within 1 s (a test barrier), then 503 wi... (line 52)
ac11: Given an observed Run whose telemetry stops, then 23-2's sweeper takes it silent then ended (silent-window) exactly as for any Lease-holding Run (no tokens to revoke — it holds none; its identity row is kept), and its next telemetry po... (line 53)
ac12: Given an upgrade from a v20 (or next-numbered) state directory, then user_version is 21, telemetry_counters exists, no existing Run's status, depth, labels or usage changed at upgrade, and an older binary refuses the directory; given a k... (line 54)
ac13: Given a sentinel string placed in every part of an inbound batch this spec does not consume (other metric names and families, scope metadata, descriptions, units, unknown resource attributes) and a sentinel hk_ann_ in the Authorization h... (line 55)
ac14: Given the credential of binding A posting batches, then every identity it claims is in binding:A's namespace and carries A's bound labels — no attribute or body field can move a claim into another binding's namespace or another Run (th... (line 56)
ac15: Given telemetry-reported usage priced, then rows resolve a Rate exactly as 23-1's wire-Run rows do (the Run's Policy flat Rate, else the default Policy's model-keyed entry for the point's gen_ai.request.model attribute when present — r... (line 57)
ac16: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed with the security rev... (line 58)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-3-inbound-otlp-and-observed-runs.md
