+++
id = "int-d23s67"
kind = "intent"
title = "12: Durable Detach & the Production-Usable Observed Channel (12-1..12-4, one PR)"
created = "2026-12-02"
supersedes = ["int-cf6vz8"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-epic-12-durable-detach-observed-channel.md#331f8e56"
+++

Problem: An agent started with kt agent start dies when the CLI exits, and the engine-observed metering channel is not production-usable: streamed completions go unmetered, https:// upstreams are refused, and a store failure silently loses observed usage.

Acceptance checks:
ac1: Given a self-reported agent started with --detach, when the CLI exits, then the child is alive, the spawn record remains, and the next kt command adopts it with usage continuity (unix proven e2e; windows-positive counterpart per convention).
ac2: Given an engine-observed manifest, when start --detach, then refusal fires before any state transition with reason + remediation, exit code documented.
ac3: Given a streaming completion through the observed listener, when the upstream returns an SSE terminal usage frame, then exactly one ledger event lands with the streamed counts and budgets enforce on it.
ac4: Given https:// upstream, when an agent makes a streamed call, then the request is forwarded over TLS and usage lands (self-signed-root test proves the composition).
ac5: Given a store failure MidRun, when observed usage drains, then events park and retry with identical dedup keys; after 3 same-front failures the poisoned event is SKIPPED loudly and the rest keep counting; terminal failure announces loss.
ac6: Given all four stories merged, cargo fmt/clippy/test, check_docs, and the ≥95% coverage gate pass; cargo tree shows one rustls+ring.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-epic-12-durable-detach-observed-channel.md
