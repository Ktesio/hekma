+++
id = "int-9zchkw"
kind = "intent"
title = "The shared Metering Proxy: Tasks & Acceptance (1)"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-23-1-shared-metering-proxy.md@Tasks & Acceptance (1)/#5e950086"
+++

Part of: The shared Metering Proxy

Acceptance checks:
ac1: Given hekma serve with no --metering-listen, when it starts for the first time on a state directory, then one proxy listens on 127.0.0.1 at an OS-picked port, the port is recorded, control.json, the started notice and GET /v0/proxy name ... (line 46)
ac2: Given two engine-observed instances started on one host (with or without a pinned port), then both run, each agent's environment carries OPENAI_BASE_URL=<proxy url>/_hekma/runs/<its run id> and no per-instance listener exists; each agent... (line 47)
ac3: Given a call with a valid Run Key in x-hekma-run-key and the client's own provider key in authorization, on a binding path, then the call is attributed to the key's Run (the binding's labels do not apply), forwarded with the client's key... (line 48)
ac4: Given an unknown Run Key, then 401 hekma_unknown_credential; given a revoked one, 401 hekma_credential_revoked; given hekma run revoke-keys on a Run and a call presenting its key sent immediately after the command returns — no sleep ... (line 49)
ac5: Given a Run Key whose Run is not the Run route's Run or one of its descendants, on that Run route, then 403 hekma_run_out_of_scope and nothing is forwarded; given a child's Run Key on its parent's Run route, then the call is attributed t... (line 50)
ac6: Given a binding /openai with labels team=core and no Run Key on the call, then the call goes to the binding's Run (created on the first call, depth wire, bound labels with origin binding), its upstream is the binding's upstream with the ... (line 51)
ac7: Given 50 concurrent first calls on a new binding, then exactly one binding Run exists afterwards and every call is attributed to it; given the writer not taking the create within 1 s (a test barrier), then each waiting call gets 503 hekm... (line 52)
ac8: Given x-hekma-run: job-7 beneath a supervised agent's Run route, then the call is attributed to a child Run of that Run (depth wire, the hosting instance, Caller labels from x-hekma-labels, identity run:<parent>/job-7), a second call wit... (line 53)
ac9: Given a supervised Run whose cumulative block ceiling is crossed by a proxied call, then the call that crossed it is relayed, the breach commits with its latch, the snapshot carries the block reason before the writer acks the batch, and ... (line 54)
ac10: Given a wire Run (no instance) with a Policy block ceiling, then its proxied usage commits and breaches like a supervised Run's and the fence applies, with no depth-fallback Anomaly for block; given a Policy pause on that Run, then it ac... (line 55)
ac11: Given a host restart (engine reopen) with a block latch on an open Run, then the reason is in the first snapshot the proxy reads — before it accepts a connection — whether or not the configured action changed since.
ac12: Given a proxied completion with usage, then exactly one usage row exists for (run, call id), exactly one calls record with the call id, run id, token id when presented, Control Depth, binding, disposition pass, outcome completed, status ... (line 57)
ac13: Given the permit pool exhausted (a test seam holding the writer), then a new call waits at most 1 s and gets 503 hekma_ledger_unavailable, the upstream fake receives nothing, and a call already holding a permit still writes its close rec... (line 58)
ac14: Given a kill -9 of the Service Host with calls in flight, then on the next start every open_calls row the dead process owned is closed — recovered when the ledger holds its usage row, else crash with unknown tokens — rows owned by a ... (line 59)
ac15: Given a client that disconnects while its call is upstream, then the upstream request is cancelled, a record with outcome client-disconnect and unknown tokens is written, and no usage row is invented.
ac16: Given a streaming chat completion, then the request carries stream_options.include_usage unless the client set stream_options, the buffered SSE response is relayed whole, and its terminal usage frame is metered; the docs state that time ... (line 61)
ac17: Given a Run with a current breach under warn, then every relayed response for it (and for Runs beneath it) carries x-hekma-breach naming the latched codes; given identity headers on (the default), then the upstream fake sees x-hekma-run-... (line 62)
ac18: Given hekma binding create openai --prefix /openai --upstream https://api.openai.com/v1 --label team=core, then the binding exists, one binding event is in the outbox and on SSE, show prints http://127.0.0.1:<port>/openai as the client b... (line 63)
ac19: Given hekma binding credential issue openai --class announce, then an hk_ann_ token is printed once with a not-shown-again note, only its hash and token id are stored, a second issue revokes the first, credential list shows token ids and... (line 64)
ac20: Given hekma binding delete openai, then the binding's Run and its split Runs end with cause binding-removed, further calls on /openai get 404 hekma_no_route, and the deletion is one event; given a label change on a binding, then its open... (line 65)
ac21: Given an upgrade from a v17 state dir whose old host pinned --metering-listen P and adopts exactly one running engine-observed agent, when the new host binds P, then that agent's calls (no path prefix) reach its own Run through the legac... (line 66)
ac22: Given 1,000 open Runs in the snapshot and 64 concurrent clients against a loopback upstream fake, then the proxy adds ≤ 10 ms p99 to a non-streaming call (the CI-seed gate), and the measured numbers are recorded in docs/testing.md.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-1-shared-metering-proxy.md (line 46)
