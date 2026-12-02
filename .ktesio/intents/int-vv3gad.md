+++
id = "int-vv3gad"
kind = "intent"
title = "Export for ephemeral hosts — the outbox and log capture modes"
created = "2026-12-02"
supersedes = ["int-w6te1w"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-17-4-export-for-ephemeral-hosts-outbox-and-log-capture-modes.md#e4d5781b"
+++

Problem: A Host on an ephemeral disk loses the engine's event record when the container dies. Today's pull is per-instance/per-family (resync_events) with no global order and no acknowledgement; and a Host whose agent output may carry user content has no way to keep that content off disk — agent.log grows unbounded (crates/hekma-engine/src/domain/supervisor/mod.rs:335).

Acceptance checks:
ac1: Given a running engine, GET /v0/export hands bounded batches in ONE global order across transitions/breaches/usage; POST /v0/export/ack advances a cursor that survives a host restart; un-acked events re-pull; retention is bounded and any eviction of un-acked events is surfaced (retained_from + typed refusal), never silent.
ac2: Given the same run, resync_events answers byte-identically to 17-3 (wire pin) — the outbox is purely additive.
ac3: Given --log-capture full (default), serve/spawn behavior is byte-identical to 17-3; metadata leaves no content at rest after stop but real sizes/hashes/timestamps; off writes nothing and every surface shows honest absence plus the degraded-metering note.
ac4: Given a long-running agent, agent.log never exceeds the 10MB bound and metering stays double-count-free across truncations; given serve --state-dir on a Host-chosen volume, lock/db/secrets/outbox live there and a second owner is refused by name (docs state the placement).
ac5: Given handoff: the four house gates pass, coverage ≥ 95%, the (empty) tree diff is recorded in the PR.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-17-4-export-for-ephemeral-hosts-outbox-and-log-capture-modes.md
