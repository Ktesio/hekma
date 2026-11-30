+++
id = "int-97v1nx"
kind = "intent"
title = "The Run Key in the API-key slot — key custody by default"
created = "2026-11-30"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-2-key-custody.md#58654a2d"
+++

Problem: Today the agent holds the real provider key. apply_config_mapping resolves every secret:NAME leaf and places the cleartext into the agent's environment, onto its argv (a Flag target — warn-only since AI-39) or into a rendered file inside its Agent Home (a File target); agent.* pass-through leaves go to the environment verbatim. Everything an agent prints, writes, uploads, commits or is tricked into revealing draws from what it was given. The child-environment allowlist that would fence this (17-2) is off by default, and its OS floor keeps HOME anyway — so a custodied agent woul...

Acceptance checks:
ac1: Given a registered instance whose manifest maps provider.api_key to an env target and whose config sets provider.api_key = "secret:PROVIDER", when it starts, then the agent's API-key variable holds this launch's Run Key (hk_run_…), its... (line 49)
ac2: Given the same instance, when its calls cross the proxy, then the upstream fake asserts: no hk_ token in any header, exactly one credential header carrying the custodied sentinel in the provider's scheme, no x-hekma-* headers, and per-ca... (line 50)
ac3: Given a flag or file mapping of provider.api_key, then registration is refused naming the key and the remediation ("map provider.api_key to an env target; a flag or file target would put the provider key on the command line or in the Age... (line 51)
ac4: Given custody on and a sentinel OPENAI_API_KEY (and each variable on the list) in the Service Host's environment, then the agent's environment lacks it — the allowlist is forced on for the spawn (the OS floor PATH/HOME unchanged) and t... (line 52)
ac5: Given an engine-observed instance with no held key, then start is refused before any state change with the remediation ("set provider.api_key to a secret:NAME reference, or switch the adapter's metering source to self-reported"); given a... (line 53)
ac6: Given a Run Key from an uncredentialed path — a labelled binding's Run with no credential, the unattributed Run, a child of a header-announced Run — its calls are forwarded with whatever key the client sent and never the custodied ke... (line 54)
ac7: Given a Run Key in the API-key slot whose Run holds no key or is not custody-eligible, then the answer stays 400 hekma_custody_unavailable with 23-1's remediation body, byte for byte.
ac8: Given a custodied call, then the outbound scheme is https, certificate verification is on, and the outbound origin equals a pinned origin after canonicalisation (https://Host matches https://host:443, nothing else); an instance or bindin... (line 56)
ac9: Given a path outside the key's allow-list (a batch or file endpoint), then 400 hekma_path_not_allowed, nothing forwarded, the upstream fake sees nothing; an inference path is forwarded (R2.18).
ac10: Given a request whose Host is not a loopback literal or an Operator-configured name, or whose Origin is present and unlisted (rebinding-shaped), then 403 hekma_bad_host before any upstream dial; given an OPTIONS preflight, then no Access... (line 58)
ac11: Given an upstream fake that echoes the presented key in a 401 body and a header, then the relayed response carries the mask hekma_redacted_key in place of every exact occurrence (R2.9).
ac12: Given the Operator changing the secrets-file entry, then a call 30 s later carries the new sentinel; the cache is memory-only and its bound is stated in the docs (R2.11).
ac13: Given hekma agent config get provider.api_key --reveal, then a secret_revealed event naming the secret (never a value) is committed and on SSE before the value prints; the event carries no sentinel (R2.15).
ac14: Given the fake agent dialing the provider fake directly with its environment key, then the provider fake refuses it — the Run Key is not a provider key (fail closed) (R2.17).
ac15: Given hekma ps / run show (human and --json), then each supervised Run shows custody on or off with the reason (no-held-key, opted-out, pre-custody); a Run live at upgrade shows pre-custody and its next launch picks custody up (R2.13).
ac16: Given the sentinel scenario (custody on → calls → reveal → relaunch → kill -9 → restart), then a byte scan of state.db (+-wal/-shm), the calls store, every log, Agent Home, control.json and serve.log finds no custodied sentinel... (line 64)
ac17: Given an upgrade from a v18 state dir, then user_version is 19, a running agent keeps its environment unchanged (pre-custody), and an older binary refuses the dir; provider.isolate_home = "on" points HOME (and the XDG variables on Unix; ... (line 65)
ac18: Given the docs, then docs/run-keys.md carries §10's threat-model text (adapted for final names only), custody is labeled preview — not yet supported, and no doc, release note or help text says or implies custody contains an agent, pro... (line 66)
ac19: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed on the review's §7.3... (line 67)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-2-key-custody.md
