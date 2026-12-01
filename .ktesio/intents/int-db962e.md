+++
id = "int-db962e"
kind = "intent"
title = "Self-announce, run identities and Leases"
created = "2026-11-30"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-2-self-announce-run-identities-and-leases.md#07f6db48"
+++

Problem: A framework or plain client that Hekma did not start can only become a wire Run by accident — a hint split or a binding's shared Run — and only on its first call: Hekma learns the Run exists when traffic arrives, cannot tell one client's job from another's beneath the same binding before that, and never learns a discovered Run went away (23-1's wire Runs stay open forever; the cap bounds them instead of the truth). The hk_ann_ announce credentials 23-1 issues are inert — nothing accepts one, the Heartbeat route family has no route, and 22-1's authority matrix refuses a Run Ke...

Acceptance checks:
ac1: Given a first call through the proxy on binding /openai carrying x-hekma-announce: job-7 and x-hekma-labels: team=a, then the call is served, one Run exists with identity binding:openai/job-7, depth announced (the announcing call is its ... (line 45)
ac2: Given POST /v0/runs/announce with binding openai's hk_ann_ credential and {external_id: "job-7", labels: {team: a}}, then the answer is 201 with the Run (depth observed, wire_path false — it announced without traffic), lease_expires_at... (line 46)
ac3: Given any other credential class on POST /v0/runs/announce — operator bearer, Run Key, refresh, proxy-access — then 403 forbidden; given the hk_ann_ of binding A announcing, then the Run's identity namespace is binding A's, the Run c... (line 47)
ac4: Given a hint split job-7 on binding openai (a wire Run from an earlier call) and a later announce under the same identity on either channel, then the Run is ONE Run — same id, depth wire → announced with one changed event, the Lease ... (line 48)
ac5: Given a re-announce of an open identity, then 200 (endpoint) or no credential headers (header channel): the Lease is renewed, Caller labels upsert, and NO new Run Key or refresh credential is minted — a revoked key cannot be re-minted ... (line 49)
ac6: Given an announce beneath a supervised Run's route or beneath a presented Run Key, then the claimed Run is a CHILD (run:<parent> + external id): its usage rolls up to the parent, every ancestor's ceilings apply, and the parent's block fe... (line 50)
ac7: Given a Run whose Lease expires with no heartbeat and no identified traffic, then the sweeper marks it silent — one StatusChanged event, hekma ps lists it through 21-5's existing filter — and NOTHING else changes: its next call is se... (line 51)
ac8: Given a Run Key heartbeating a Run outside its subtree, or an hk_ann_ heartbeating a Run its credential did not create, then 403 (out-of-scope / forbidden); given a heartbeat on an ended Run, then 409 run-ended naming the re-announce path.
ac9: Given a wire Run (a binding's Run, a split, a hint child, the unattributed Run) with no traffic past the 15-minute inactivity window, then silent; given a Run — Lease-holding or wire — silent past the 60-minute silent window, then en... (line 53)
ac10: Given a live supervised agent idle past every window, then its Run stays active — the sweeper never marks a process-owning Run silent (its process is its heartbeat); its exit, not the sweeper, ends it, and a silent marking can never re... (line 54)
ac11: Given the Run Key closing its own Run (22-1's close route, now also the creating hk_ann_ for its Runs), then the Run ends (cause closed), the Lease is gone and the tokens are revoked — "a Run that announces its end" is the close verb; ... (line 55)
ac12: Given an announcing first call under Scent-Check enforce, then the call is SERVED (announcing obtains an identity — the review's T9.1/R3.7 posture, stated in the docs as attribution-not-authentication), and the Run's subsequent calls p... (line 56)
ac13: Given hekma run revoke-keys on an announced Run and a call presenting its key sent immediately after the command returns, then 401 hekma_credential_revoked (22-1's no-sleep guarantee through 23-1's snapshot); given that revoked key prese... (line 57)
ac14: Given the per-root cap: a Run Key or announce chain with 1,000 open descendants, then the next open or announce below that root is refused (409 too-many-children on the endpoint) or attributed to the parent with the rate-limited diagnost... (line 58)
ac15: Given only the proxy-owning engine runs the sweeper: a read-only CLI engine never sweeps, a second engine beside the host never sweeps, and after a kill -9 of the Service Host and restart the sweep resumes from durable state (a Run that ... (line 59)
ac16: Given an upgrade from a v19 (or next-numbered) state directory, then user_version is 20, existing open Runs carry last_activity_at from updated_at and no Lease, no Run's status or depth changed at upgrade, and an older binary refuses the... (line 60)
ac17: Given a sentinel Run Key and refresh credential minted by each channel, then after mint → present → heartbeat → close → sweep → restart, the raw bytes of state.db (+ -wal/-shm), the calls store, logs, control.json, serve.log an... (line 61)
ac18: Given the sweeper at 100,000 open Runs, then its job reads only the two partial indexes (no full scan — pinned by EXPLAIN in the store tests), and an announce claim adds no wait beyond 23-1's existing create bound on the hot path.
ac19: Given handoff: fmt, clippy -D warnings, the workspace tests, check_docs.py (+ --self-test), test_automation.py pass; changed-line coverage ≥ 95%; the two-pass review (own + one independent adversarial pass briefed with the security rev... (line 63)

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-2-self-announce-run-identities-and-leases.md
