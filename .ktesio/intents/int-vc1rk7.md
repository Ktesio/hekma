+++
id = "int-vc1rk7"
kind = "intent"
title = "Run Keys: minting, hashing, refresh and revocation: Tasks & Acceptance (2)"
created = "2026-12-03"
supersedes = ["int-r4ca9f"]
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-22-1-run-keys.md@Tasks & Acceptance (2)/#59c16517"
+++

Part of: Run Keys: minting, hashing, refresh and revocation

Acceptance checks:
ac13: Given the scenario mint → use → refresh → revoke → kill -9 → restart, then a byte scan of state.db, its -wal and -shm, every log, every Agent Home, control.json, serve.log and the spawn record finds no sentinel token (before and after a WAL checkpoint), and the no-leak matrix (stdout, stderr, --json, engine and instance logs, breaches.log, events, outbox, SSE, every Control API response but the one-time ones, OTLP payloads) carries no Run Key, refresh or announce token — only token ids.
ac14: Given each issue, rotation and revocation, then exactly one credential event per token is on the bus, in the outbox and on SSE (the Selector filter matches it by its Run), carrying the token id and never a token or hash.
ac15: Given a v16 state dir with a running supervised agent, when the engine opens, then user_version is 17, tokens and its indexes exist, the running agent keeps running with no Run Key (hekma run keys says it started before Run Keys) and gets one at its next launch; an older binary refuses the v17 dir as too new.
ac16: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial security pass) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-1-run-keys.md at 5f886e023621 (line 58)
