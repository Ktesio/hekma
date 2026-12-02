+++
id = "int-ydaprp"
kind = "intent"
title = "The Run Key in the API-key slot — key custody by default: Tasks & Acceptance (1)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-22-2-key-custody.md@Tasks & Acceptance (1)/#effe13e5"
+++

Part of: The Run Key in the API-key slot — key custody by default

Acceptance checks:
ac1: Given a registered instance whose manifest maps provider.api_key to an env target and whose config sets provider.api_key = "secret:PROVIDER", when it starts, then the agent's API-key variable holds this launch's Run Key (hk_run_…), its base-URL variable holds <proxy url>/_hekma/runs/<run id>, HEKMA_RUN_KEY is present, and a sentinel-seeded run proves (via the conformance fake, on Linux, macOS and Windows) that the custodied sentinel appears in no environment variable, no argv entry, no file under the Agent Home and no inherited descriptor — while the Run Key and the proxy URL do appear.
ac2: Given the same instance, when its calls cross the proxy, then the upstream fake asserts: no hk_ token in any header, exactly one credential header carrying the custodied sentinel in the provider's scheme, no x-hekma-* headers, and per-call records carry the run id and token id as today (R2.5).
ac3: Given a flag or file mapping of provider.api_key, then registration is refused naming the key and the remediation ("map provider.api_key to an env target; a flag or file target would put the provider key on the command line or in the Agent Home"); given the same secret delivered by a second leaf, a pass-through agent.OPENAI_API_KEY = "secret:X", or OPENAI_API_KEY in the launch env, then start is refused naming the conflicting delivery and the migration ("remove the other delivery; set provider.api_key to the secret reference") (R2.1).
ac4: Given custody on and a sentinel OPENAI_API_KEY (and each variable on the list) in the Service Host's environment, then the agent's environment lacks it — the allowlist is forced on for the spawn (the OS floor PATH/HOME unchanged) and the provider-variable list is enumerated and versioned in the docs (R2.3).
ac5: Given an engine-observed instance with no held key, then start is refused before any state change with the remediation ("set provider.api_key to a secret:NAME reference, or switch the adapter's metering source to self-reported"); given a self-reported one, it starts and shows supervised (no wire) (R2.14).
ac6: Given a Run Key from an uncredentialed path — a labelled binding's Run with no credential, the unattributed Run, a child of a header-announced Run — its calls are forwarded with whatever key the client sent and never the custodied key, under every Scent-Check Mode; given a child Run of a supervised custodied Run, its calls keep custody (R2.7).
ac7: Given a Run Key in the API-key slot whose Run holds no key or is not custody-eligible, then the answer stays 400 hekma_custody_unavailable with 23-1's remediation body, byte for byte.
ac8: Given a custodied call, then the outbound scheme is https, certificate verification is on, and the outbound origin equals a pinned origin after canonicalisation (https://Host matches https://host:443, nothing else); an instance or binding naming an origin not on the key's list is refused at start/creation with the remediation; given a config.toml edit that changes metering.upstream_base_url followed by a forced relaunch, then the frozen custody origin is unchanged and the call still goes to the pinned origin (R2.6).
ac9: Given a path outside the key's allow-list (a batch or file endpoint), then 400 hekma_path_not_allowed, nothing forwarded, the upstream fake sees nothing; an inference path is forwarded (R2.18).
ac10: Given a request whose Host is not a loopback literal or an Operator-configured name, or whose Origin is present and unlisted (rebinding-shaped), then 403 hekma_bad_host before any upstream dial; given an OPTIONS preflight, then no Access-Control-* header is ever added and no preflight is answered permissively (R2.8).
ac11: Given an upstream fake that echoes the presented key in a 401 body and a header, then the relayed response carries the mask hekma_redacted_key in place of every exact occurrence (R2.9).
ac12: Given the Operator changing the secrets-file entry, then a call 30 s later carries the new sentinel; the cache is memory-only and its bound is stated in the docs (R2.11).
ac13: Given hekma agent config get provider.api_key --reveal, then a secret_revealed event naming the secret (never a value) is committed and on SSE before the value prints; the event carries no sentinel (R2.15).
ac14: Given the fake agent dialing the provider fake directly with its environment key, then the provider fake refuses it — the Run Key is not a provider key (fail closed) (R2.17).
ac15: Given hekma ps / run show (human and --json), then each supervised Run shows custody on or off with the reason (no-held-key, opted-out, pre-custody); a Run live at upgrade shows pre-custody and its next launch picks custody up (R2.13).
ac16: Given the sentinel scenario (custody on → calls → reveal → relaunch → kill -9 → restart), then a byte scan of state.db (+-wal/-shm), the calls store, every log, Agent Home, control.json and serve.log finds no custodied sentinel and no Run Key, before and after a checkpoint; the no-leak matrix covers the custodied key and every token class on every surface (R2.1/R2.15, extending 22-1's matrix).
ac17: Given an upgrade from a v18 state dir, then user_version is 19, a running agent keeps its environment unchanged (pre-custody), and an older binary refuses the dir; provider.isolate_home = "on" points HOME (and the XDG variables on Unix; USERPROFILE and the profile variables on Windows) inside the Agent Home, and the docs name the trade-off.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-2-key-custody.md (line 49)
