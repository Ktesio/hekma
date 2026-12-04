+++
id = "int-bwj5gz"
kind = "intent"
title = "A compacted Run keeps whether it was priced"
created = "2026-12-04"
links = ["implements:dec-pzyra8"]
supersedes = ["int-8xe7jb"]
paths = ["crates/hekma-engine/src/domain/runs/retention.rs", "crates/hekma-engine/src/store/retention_sqlite.rs", "crates/hekma/src/cli/run.rs"]
tags = ["retention", "metering", "status-done"]
+++

Problem: a Run with no resolved Rate and no cost shows `—` for dollars while live, but compaction kept only its cost, so `hekma run show` of the compacted Run printed `$0.00 (estimated)`, and its JSON (and the Control API's 410 `compacted_run` body) said `cost_micros: 0`: a fabricated zero (AI-18).

Fix: compaction records whether the Run was priced, by the live view's rule (cost > 0, or its stored Policy resolution resolved a Rate), in a one-way schema step (v31) adding `compacted_runs.priced`. An unpriced summary has a null cost and renders `—`.

Acceptance checks:
ac1: Given an ended Run with no cost and no resolved Rate, when it is compacted, then its summary's cost is null (JSON `cost_micros: null`) and `hekma run show` prints `—` for its dollars, not `$0.00 (estimated)`.
ac2: Given an ended Run with a resolved Rate and no cost, when it is compacted, then its summary keeps a true `0` (`$0.00 (estimated)`); a Run with a cost keeps that cost.
ac3: Given a state directory at schema 30 holding compacted summaries, when it opens, then it migrates one way to schema 31: a summary with a non-zero cost is priced, and one with a zero cost keeps `0` with `pricing_known: false`, and `hekma run show` says the `$0.00` may be an unpriced Run.
ac4: Given a compacted unpriced Run, when `GET /v0/runs/{id}` answers 410 `run-compacted`, then the body's `compacted_run.cost_micros` is null.
ac5: Docs (runs, commands, control-api, architecture), CHANGELOG and release notes name the change and schema 31; fmt, clippy, workspace tests and check_docs are green.
