+++
id = "int-qhqd7r"
kind = "intent"
title = "An authenticated proxy beyond loopback"
created = "2026-12-01"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-5-authenticated-proxy-beyond-loopback.md#cabcb3d2"
+++

Problem: The shared Metering Proxy binds 127.0.0.1 only — ProxyStartError::NonLoopback is a start error and there is no flag to widen it — so a client on another machine cannot point its base URL at Hekma at all. The hk_pxy_ proxy-access credentials story 23-1 mints through hekma binding are accepted by nothing ("nothing accepts either credential in this release"), which also leaves 23-1's issue output and docs saying so. The port-squatting risk is named in AD-22's Stated limit (another OS user binds the fixed port while no owner holds it) with the socket-activation recommendation expli...

Acceptance checks:
ac1: Given hekma serve --metering-listen 0.0.0.0:8400 with no --proxy-tls-cert/--proxy-tls-key, then the start is refused with exit 2 before anything binds or opens, naming the address and the remediation (the --listen refusal's shape); given... (line 46)
ac2: Given a group- or world-readable proxy private-key or certificate file on Unix, then the start is refused naming the path and the owner-only remediation (the secrets-file rule); on Windows the check is the documented no-op and the docs s... (line 47)
ac3: Given a TLS 1.1-only client against the proxy's TLS listener, then the handshake fails and nothing is served (the floor is TLS 1.2 through rustls's safe defaults); given a plain-HTTP request on that listener, then the connection fails th... (line 48)
ac4: Given --metering-listen 0.0.0.0:8400 with the TLS pair, then exactly one proxy listener (still one per data-path owner — no second listener) binds 0.0.0.0:8400 over TLS, control.json, the started notice and GET /v0/proxy name the schem... (line 49)
ac5: Given a call on the non-loopback listener with no credential at all, then 401 hekma_authentication_required (static body, x-should-retry: false), the request body is not read past a small bound and no upstream connection is opened — a ... (line 50)
ac6: Given a supervised Run's Run Key presented by a non-loopback peer on the non-loopback listener, then 401 hekma_unknown_credential and nothing is forwarded (R5.5); given the same key from a loopback peer on the same listener, then the cal... (line 51)
ac7: Given hekma binding credential issue openai --class proxy-access and a call presenting the hk_pxy_ token in the API-key slot (authorization: Bearer or x-api-key) under /openai on the non-loopback listener, then the call is attributed to ... (line 52)
ac8: Given the same call and the binding holds a custodied key, then the credential is stripped and the binding's custodied key inserted toward the binding's pinned origin under 22-2's swap rules (https, verification on, canonical origin equa... (line 53)
ac9: Given the same credential under another binding's prefix, or on a Run route, then 403 hekma_credential_out_of_scope, nothing forwarded, the upstream fake sees nothing; given any hk_pxy_ presentation on a loopback-bound listener, or in x-... (line 54)
ac10: Given hekma binding credential revoke openai --class proxy-access and a call presenting the revoked token sent immediately after the command returns — no sleep — then 401 hekma_credential_revoked (the recently-revoked set covers the ... (line 55)
ac11: Given the mode matrix over a proxy-access-authenticated call (no Run Key, no announce): under off it is served; under shadow it is served with the unscented Anomaly on the binding's Run (once) and the counter; under enforce it is refused... (line 56)
ac12: Given a loopback-bound proxy (default or explicit), then every request, refusal and response is byte-identical to the 23-1/22-2/22-3 behaviour (the whole existing wire table), no credential is required, and hk_pxy_ is unknown there.
ac13: Given each bind value: 127.0.0.1:8400 and any 127.0.0.0/8 address are loopback; 0.0.0.0:…, [::]:…, a routable address and any hostname are non-loopback — a hostname input is refused with a remediation to pass an IP literal; a ::1 p... (line 58)
ac14: Given a proxy bind on a host where the interactive-user check finds other login-capable users, then the started notice carries the warning naming the risk and the recommendation; given a host where the check cannot tell, then the notice ... (line 59)
ac15: Given a non-loopback bind with --proxy-allowed-hosts set, then a Host not on the list is 403 hekma_bad_host before any dial (22-2's row); given the allow-lists empty on a non-loopback bind, then no Host/Origin restriction applies beyond ... (line 60)
ac16: Given the sentinel scenario (issue → TLS calls → revoke → kill -9 → restart) with a sentinel hk_pxy_ token and a sentinel custodied key, then the raw-byte scans (state.db and its -wal/-shm, the calls store, every log, control.jso... (line 61)
ac17: Given --autostart with a non-loopback --metering-listen or any --proxy-tls-*/--proxy-public-host flag, then the usage-class refusal mirroring the explicit-listener flags; given an upgrade from a pre-22-5 state directory, then user_versio... (line 62)
ac18: Given the docs, then docs/run-keys.md's "An authenticated proxy beyond loopback" section ships (TLS + a credential, the credential's shape and show-once rule, not-a-Scent-Check), docs/metering-proxy.md carries the beyond-loopback section... (line 63)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-5-authenticated-proxy-beyond-loopback.md
