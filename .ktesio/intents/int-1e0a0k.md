+++
id = "int-1e0a0k"
kind = "intent"
title = "Run Keys: minting, hashing, refresh and revocation"
created = "2026-12-01"
supersedes = ["int-950qz3"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-1-run-keys.md#12af2c8e"
+++

Problem: A Run has an id, labels, budgets and a status, but no credential of its own. The Control API has one credential class (the operator/Host bearer), so nothing a Run's own process holds can act on that Run — an in-process framework cannot open a child Run beneath itself without the Operator's bearer, and FR-43's child attribution has no carrier. Every later identity story (the shared proxy's identification, key custody, Scent-Check, announce, the proxy beyond loopback) needs one token format, one hash-at-rest rule, one revocation path that the data path sees on the next call, and on...

Acceptance checks:
ac1: Given a mint of each class, then the token is its prefix plus exactly 52 Crockford base32 characters, two mints never collide across 10,000 draws, the stored row holds only the 32-byte hash and the token id (the first 12 hex of the hash)... (line 46)
ac2: Given a supervised start, then the agent's environment carries HEKMA_RUN_KEY (and nothing in its argv or Agent Home does), the key authenticates on the Control API as a Run Key of that Run once the launch record has committed, effective-... (line 47)
ac3: Given two forced Restart Policy relaunches of one Run, then each launch carried a different Run Key, the first two are refused (credential-revoked) and the third works, the run id, budgets and labels are unchanged, each launch's key was ... (line 48)
ac4: Given an Operator stop that ends the Run, then every remaining active token of the Run is revoked in the same job (run-ended) and the snapshot no longer holds it; child Runs that outlive the end keep their own keys.
ac5: Given POST /v0/runs with the operator bearer, then the 201 carries credentials {run_key, refresh_credential, token_id} exactly once (no later read — GET /v0/runs/{id}, GET /v0/runs/{id}/keys, the listing, SSE, export, CLI --json — re... (line 50)
ac6: Given a supervised Run's Run Key as bearer, then it may open a child under its own Run or a descendant (the child's labels are Caller labels; its own Run Key and refresh credential come back once), close a descendant child, and tighten l... (line 51)
ac7: Given a Run Key opening its 1,001st open child beneath one parent, then it is refused 409 too-many-children; the Operator bearer is not capped.
ac8: Given a refresh with a Run's active refresh credential, then the response returns a new Run Key and a new refresh credential once, the old Run Key is refused on the next request, and the used refresh credential is retired; presenting the... (line 53)
ac9: Given hekma run revoke-keys <RUN> (cascade default), then the Run's active tokens and every active token minted under them (a child opened with the revoked Run Key, that child's refresh chain) are revoked, the command reports each by run... (line 54)
ac10: Given a Run-Key-authorized open whose authentication passed but whose token is revoked before its writer job runs (a test barrier), then the job refuses credential-revoked and nothing it would have written exists; a job that committed be... (line 55)
ac11: Given a token in a Control API path or query (/v0/runs/hk_run_…, ?key=hk_run_…, percent-encoded), then the answer is 400 credential-in-url with a static body and, when it names an active token, that token is revoked (exposed-in-url);... (line 56)
ac12: Given the operator bearer on a Run-Key-only route (POST /v0/runs/refresh), then 403 forbidden; given a supervised Run's Run Key on a non-loopback --listen listener, then 401 unauthorized; given an unknown token, then 401 unauthorized and... (line 57)
ac13: Given the scenario mint → use → refresh → revoke → kill -9 → restart, then a byte scan of state.db, its -wal and -shm, every log, every Agent Home, control.json, serve.log and the spawn record finds no sentinel token (before an... (line 58)
ac14: Given each issue, rotation and revocation, then exactly one credential event per token is on the bus, in the outbox and on SSE (the Selector filter matches it by its Run), carrying the token id and never a token or hash.
ac15: Given a v16 state dir with a running supervised agent, when the engine opens, then user_version is 17, tokens and its indexes exist, the running agent keeps running with no Run Key (hekma run keys says it started before Run Keys) and get... (line 60)
ac16: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial security pass) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-1-run-keys.md
