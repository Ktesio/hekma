+++
id = "int-mqxmyg"
kind = "intent"
title = "The shared Metering Proxy: Tasks & Acceptance (2)"
created = "2026-12-02"
supersedes = ["int-3zkghs"]
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-23-1-shared-metering-proxy.md@Tasks & Acceptance (2)/#537d611f"
+++

Part of: The shared Metering Proxy

Acceptance checks:
ac12: Given a proxied completion with usage, then exactly one usage row exists for (run, call id), exactly one calls record with the call id, run id, token id when presented, Control Depth, binding, disposition pass, outcome completed, status and status class, model, tokens, sub-second start and end, and latency, and no request or response byte in either; given the close job failing then succeeding (a test seam), then still exactly one row and one record; given the store failing for every attempt, then the record is retried, never forwarded twice, and after the bounded attempts skipped with a diagnostic naming the call id and run id; given a 402-refused call, then a record with disposition block, outcome refused, no usage row.
ac13: Given the permit pool exhausted (a test seam holding the writer), then a new call waits at most 1 s and gets 503 hekma_ledger_unavailable, the upstream fake receives nothing, and a call already holding a permit still writes its close record.
ac14: Given a kill -9 of the Service Host with calls in flight, then on the next start every open_calls row the dead process owned is closed — recovered when the ledger holds its usage row, else crash with unknown tokens — rows owned by a live process are left alone, and no usage row is duplicated.
ac15: Given a client that disconnects while its call is upstream, then the upstream request is cancelled, a record with outcome client-disconnect and unknown tokens is written, and no usage row is invented.
ac16: Given a streaming chat completion, then the request carries stream_options.include_usage unless the client set stream_options, the buffered SSE response is relayed whole, and its terminal usage frame is metered; the docs state that time to first token equals the full response time through the proxy.
ac17: Given a Run with a current breach under warn, then every relayed response for it (and for Runs beneath it) carries x-hekma-breach naming the latched codes; given identity headers on (the default), then the upstream fake sees x-hekma-run-id and x-hekma-labels and never a token, token id or content; with --no-identity-headers, neither.
ac18: Given hekma binding create openai --prefix /openai --upstream https://api.openai.com/v1 --label team=core, then the binding exists, one binding event is in the outbox and on SSE, show prints http://127.0.0.1:<port>/openai as the client base URL, and the same works through POST /v0/bindings; a prefix under /_hekma, a duplicate or overlapping-equal prefix, an upstream with userinfo, a query or a non-http(s) scheme, and a custodied key that is not a secret: reference are refused naming the field; a non-Operator credential on any binding route is 403 forbidden.
ac19: Given hekma binding credential issue openai --class announce, then an hk_ann_ token is printed once with a not-shown-again note, only its hash and token id are stored, a second issue revokes the first, credential list shows token ids and states only, and no read route, event, SSE frame, export or log carries the token; the same for --class proxy-access (hk_pxy_); neither credential is accepted by the proxy or any route in this release, and the docs say so.
ac20: Given hekma binding delete openai, then the binding's Run and its split Runs end with cause binding-removed, further calls on /openai get 404 hekma_no_route, and the deletion is one event; given a label change on a binding, then its open Runs' bound labels and Policy resolutions change in the same job.
ac21: Given an upgrade from a v17 state dir whose old host pinned --metering-listen P and adopts exactly one running engine-observed agent, when the new host binds P, then that agent's calls (no path prefix) reach its own Run through the legacy route until the Run ends, and hekma ps notes it started before the shared proxy; given more than one such agent, then none gets the legacy route and a diagnostic names them; user_version is 18 and an older binary refuses the dir.
ac22: Given 1,000 open Runs in the snapshot and 64 concurrent clients against a loopback upstream fake, then the proxy adds ≤ 10 ms p99 to a non-streaming call (the CI-seed gate), and the measured numbers are recorded in docs/testing.md.
ac23: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass covering money and the threat list) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-1-shared-metering-proxy.md (line 57)
