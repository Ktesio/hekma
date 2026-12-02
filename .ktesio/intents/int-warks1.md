+++
id = "int-warks1"
kind = "intent"
title = "An authenticated proxy beyond loopback: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-22-5-authenticated-proxy-beyond-loopback.md@Tasks & Acceptance (2)/#1723addb"
+++

Part of: An authenticated proxy beyond loopback

Acceptance checks:
ac14: Given a proxy bind on a host where the interactive-user check finds other login-capable users, then the started notice carries the warning naming the risk and the recommendation; given a host where the check cannot tell, then the notice says it cannot tell; the docs carry the recommendation (socket activation through systemd or launchd, a single-user host, or a privileged port where the OS allows) and the warning path is proven with a stubbed user list (R5.8).
ac15: Given a non-loopback bind with --proxy-allowed-hosts set, then a Host not on the list is 403 hekma_bad_host before any dial (22-2's row); given the allow-lists empty on a non-loopback bind, then no Host/Origin restriction applies beyond loopback (TLS and the credential carry the boundary) and the docs say so; loopback binds and peers keep the loopback-literal default (O5).
ac16: Given the sentinel scenario (issue → TLS calls → revoke → kill -9 → restart) with a sentinel hk_pxy_ token and a sentinel custodied key, then the raw-byte scans (state.db and its -wal/-shm, the calls store, every log, control.json, serve.log, before and after a checkpoint) and the no-leak matrix (events, outbox, SSE, every response body, the upstream fake's received headers, OTLP) find neither sentinel anywhere.
ac17: Given --autostart with a non-loopback --metering-listen or any --proxy-tls-*/--proxy-public-host flag, then the usage-class refusal mirroring the explicit-listener flags; given an upgrade from a pre-22-5 state directory, then user_version is unchanged (no schema step), every loopback behaviour is unchanged, and an older binary accepts the directory as before.
ac18: Given the docs, then docs/run-keys.md's "An authenticated proxy beyond loopback" section ships (TLS + a credential, the credential's shape and show-once rule, not-a-Scent-Check), docs/metering-proxy.md carries the beyond-loopback section and the socket-activation recommendation, docs/hosting.md extends the recipe, and custody through a non-loopback proxy is called supported only once R5.1-R5.10 pass in CI (§11's verdict); given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial security pass, plus the AI-55 release-surface pass for the new flags and wire rows) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-5-authenticated-proxy-beyond-loopback.md (line 59)
