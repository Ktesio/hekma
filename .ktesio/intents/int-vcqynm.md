+++
id = "int-vcqynm"
kind = "intent"
title = "Self-announce, run identities and Leases: Tasks & Acceptance (2)"
created = "2026-12-02"
tags = ["bmad", "type-feature", "status-done", "part"]
source = "_bmad-output/implementation-artifacts/spec-23-2-self-announce-run-identities-and-leases.md@Tasks & Acceptance (2)/#6ec6940e"
+++

Part of: Self-announce, run identities and Leases

Acceptance checks:
ac12: Given an announcing first call under Scent-Check enforce, then the call is SERVED (announcing obtains an identity — the review's T9.1/R3.7 posture, stated in the docs as attribution-not-authentication), and the Run's subsequent calls presenting its Run Key are scented (22-3's key rule); under shadow, the announcing call is served and the Run carries the unscented Anomaly until a Policy change clears it (22-3's reserved announce row, filled) — the fence still wins over everything (a fenced announcing call answers 402 with the credentials riding the response).
ac13: Given hekma run revoke-keys on an announced Run and a call presenting its key sent immediately after the command returns, then 401 hekma_credential_revoked (22-1's no-sleep guarantee through 23-1's snapshot); given that revoked key presented together with an announce header claiming the SAME identity, then the 401 wins — failed authentication precedes the announce claim, and the claim on the still-open Run mints nothing.
ac14: Given the per-root cap: a Run Key or announce chain with 1,000 open descendants, then the next open or announce below that root is refused (409 too-many-children on the endpoint) or attributed to the parent with the rate-limited diagnostic (header channel) — never a silent extra Run; the Operator and Host are not capped.
ac15: Given only the proxy-owning engine runs the sweeper: a read-only CLI engine never sweeps, a second engine beside the host never sweeps, and after a kill -9 of the Service Host and restart the sweep resumes from durable state (a Run that went silent before the crash is still silent, one event, no re-issue).
ac16: Given an upgrade from a v19 (or next-numbered) state directory, then user_version is 20, existing open Runs carry last_activity_at from updated_at and no Lease, no Run's status or depth changed at upgrade, and an older binary refuses the directory.
ac17: Given a sentinel Run Key and refresh credential minted by each channel, then after mint → present → heartbeat → close → sweep → restart, the raw bytes of state.db (+ -wal/-shm), the calls store, logs, control.json, serve.log and every Agent Home contain no sentinel (before and after a checkpoint), and every read surface carries token ids only.
ac18: Given the sweeper at 100,000 open Runs, then its job reads only the two partial indexes (no full scan — pinned by EXPLAIN in the store tests), and an announce claim adds no wait beyond 23-1's existing create bound on the hot path.
ac19: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed with the security review's §7.1/§7.9 and this spec's threat list) done.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-2-self-announce-run-identities-and-leases.md (line 56)
