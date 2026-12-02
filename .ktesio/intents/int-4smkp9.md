+++
id = "int-4smkp9"
kind = "intent"
title = "Gateway complement — identity headers and recipes"
created = "2026-12-02"
supersedes = ["int-kq420j"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-8-gateway-complement.md#819a1a27"
+++

Problem: The shared Metering Proxy (23-1, in build) already adds the outbound identity headers — x-hekma-run-id and x-hekma-labels — to every forwarded call, on by default, never content and never a credential (AD-26; security review R5.10/T6.4). But the Operator switch 23-1 ships is one serve flag, --no-identity-headers, and a flag cannot reach the host that matters: the auto-started Service Host (21-4) is launched with fixed arguments by the first CLI write, so an Operator who wants the headers off toward a provider — exactly the case PRD §6's note names ("FR-51's identity headers ...

Acceptance checks:
ac1: Given identity headers on (the default) and a proxied call for a Run with bound labels team=core and a Caller label job=7, then the upstream receives exactly x-hekma-run-id: <the run id> and x-hekma-labels: job=7,team=core (sorted, percent-encoded k=v items) and no other Hekma-added header — never a request or response byte, never an hk_ token or token id, never a limit, total or instance name (R5.10, T6.4; the 23-1 names confirmed unchanged, proxy-wire v1 additive-only).
ac2: Given hekma proxy set identity-headers off, then the write routes through the Service Host, the value persists in proxy_state, exactly one proxy_setting event is committed with its outbox row and on SSE, the command returns only after the writer acks (published before ack), and the very next call through the proxy carries neither identity header — no host restart; hekma proxy show, GET /v0/proxy and --json report identity-headers off.
ac3: Given an auto-started host (no flags), when the stored setting is off, then every proxied call omits the identity headers — the durable setting reaches the host a flag cannot.
ac4: Given hekma serve --no-identity-headers over a stored on (and --identity-headers over a stored off), then headers are off (on) for that host run only, the stored value is unchanged and survives the next start, the started notice names the disagreement, and GET /v0/proxy shows forced_by_flag: true; passing both flags is a usage error.
ac5: Given a binding litellm with --identity-headers on while the root is off, then only that binding's forwarded calls carry the headers; a binding with off over a root on omits them; --identity-headers inherit (and the column's unset) returns the binding to the root setting; each change is one binding event and applies to the next call; a supervised Run's Run-route call (no binding) always follows the root.
ac6: Given a client that sends its own x-hekma-* request headers, then none reaches the upstream whether identity headers are on or off — the strip rule is unchanged by this story.
ac7: Given PATCH /v0/proxy with the Operator bearer, then 200 with the effective settings; given {"identity_headers": "banana"}, then a typed 400; given any non-Operator credential class, then 403 — the authority-matrix row is table-tested.
ac8: Given the sentinel no-leak scenario (a sentinel Run Key, a sentinel custodied reference and sentinel request/response content through calls with headers on and off), then every outbound header the upstream fake receives carries no sentinel — the matrix extended to the switch surfaces.
ac9: Given the docs, then docs/gateways.md exists, states "not a model gateway" in its own words with what stays with gateways (multi-provider routing, caching, fallback chains, org-wide key vaults), carries exactly the two recipes (binding-in-front; supervised agent via metering.upstream_base_url), marks every repo-unsourced gateway fact "to verify against the gateway's docs", and nowhere claims the recipes are validated or supported; docs/attach.md's gateway line is present tense and links to it; the docs probe pins all of this.
ac10: Given a state directory from the landed chain, when the engine opens, then user_version steps to this story's number, proxy_state.identity_headers reads 1 (headers stay on — no behaviour change on upgrade), and an older binary refuses the dir.
ac11: Given any attempt to reach the setting as an agent — an instance config set key, a config.toml edit, a non-Operator credential on the PATCH route — then none of them changes it: the setting lives in state.db behind Operator-only surfaces, never in an Agent Home (the T4.8 posture).
ac12: Given the CLI, then hekma proxy show/set and hekma binding set --identity-headers behave per the I/O matrix with the existing exit classes, routed writes and read-only reads, proven in crates/hekma/tests/proxy_cli.rs.
ac13: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; one independent adversarial review pass over the public-contract surface (config keys, routes, CLI verbs, the confirmed header names) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-8-gateway-complement.md
