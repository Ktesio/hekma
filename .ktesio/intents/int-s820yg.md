+++
id = "int-s820yg"
kind = "intent"
title = "Control API additions for the terminal (C2): features, verbs, dry runs, rate, calls summary, suffix, kinds"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-1r4n3v"]
paths = ["crates/hekma-engine/src/domain/insight.rs", "crates/hekma-engine/src/engine/insight.rs", "crates/hekma-host/src/control/insight.rs", "crates/hekma-host/src/control/sse.rs", "docs/control-api.md"]
tags = ["hekma-terminal", "control-api", "status-done"]
+++

Goal: the engine and Control API serve what `hekma top`, `status`, `why` and the verb feedback need (plan "API additions", Appendix B §2 A0-A8, Appendix C corrections #14, #15, #16, #21, #30), additively on /v0, Operator bearer only, marked "since 0.13.0" in docs/control-api.md, with schema_version unchanged and `hekma ps --json` byte-identical. Also: breach latch times, an open SSE stream keeps an auto-started host alive (8 h cap), usage by period and explain in the engine.

Acceptance checks:
ac1 (A0): Given GET /v0/version, then it carries `features[]` naming each addition this host serves.
ac2 (A1): Given `?include=verbs` on GET /v0/runs or /v0/runs/{id}, then each verb carries `{available, code, reason}` from the same planner whose refusal the act answers as its 409; a reroute is offered before its route is chosen.
ac3 (A1): Given `{"dry_run": true}` on POST /v0/runs/{id}/{verb}, then the answer is `{schema_version, dry_run: true, run_id, verb, would, acts_on, from, to, reasons[], affected_runs[]}` or the act's own refusal, nothing changes, and only the Operator bearer may ask (close included).
ac4 (A2): Given `?include=rate`, then the burn rate covers the trailing 60 s from ledger timestamps, is null below 2 samples, and projects seconds to the tightest token limit (computed in the engine; dollar limits not projected yet).
ac5 (#15): Given `?include=latched`, then each latched breach carries the time it latched.
ac6 (A4): Given GET /v0/calls/summary?by=model|run|binding|day&from&to&run&binding, then records are summed per group with money in micro-dollars and its estimate label; another `by` is 400 invalid-by.
ac7 (A5): Given GET /v0/runs/resolve?suffix= (and Engine::resolve_run_suffix), then Runs whose id ends in a 6-26 character Crockford suffix are listed with `unique`; 6 keeps a given suffix's collision chance under 0.01% at 100,000 Runs; a bad suffix is 400 invalid-suffix.
ac8 (A6): Given GET /v0/events?kinds=, then only those kinds reach the client, filtered at the SSE writer (replay included); an unknown kind is 400 invalid-kinds.
ac9 (A7/D8): Given an open SSE stream, then it counts as in flight for the auto-start idle exit for at most 8 h, and GET /v0/host shows `event_streams` with the time left.
ac10 (7.2): Given Engine::usage_for_period(instance, from, to), then the ledger's per-update rows inside the window are summed with their estimated cost.
ac11 (3.3): Given Engine::explain(target), then an agent or Run answers `Explanation{state, since, causes[], remedies[]}` with config keys and commands.
ac12: Given every addition, then hekma-engine and hekma-host tests cover it, cargo-semver-checks passes (additive only), and docs/control-api.md and the CHANGELOG describe it.

PR: Ktesio/hekma#571.

Status: done
