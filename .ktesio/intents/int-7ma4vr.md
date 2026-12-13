+++
id = "int-7ma4vr"
kind = "intent"
title = "New read commands for the terminal (C3): status, events, why, doctor, calls summary, agent usage --since, short Run ids"
created = "2026-12-13"
links = ["implements:int-enj9yb"]
supersedes = ["int-yca1ct"]
paths = ["crates/hekma/src/cli/status.rs", "crates/hekma/src/cli/events.rs", "crates/hekma/src/cli/sse.rs", "crates/hekma/src/cli/why.rs", "crates/hekma/src/cli/doctor.rs", "crates/hekma/src/cli/calls.rs", "crates/hekma/src/cli/usage_period.rs", "crates/hekma/src/cli/run_ref.rs", "docs/commands.md", "docs/output.md"]
tags = ["hekma-terminal", "cli", "status-done"]
+++

Goal: the CLI gains the read commands the terminal plan names (first part, Suggestions 8; Appendix A §B; Appendix C corrections #14, #19, #20, #21), each a thin frontend over the engine and the Control API additions C2 shipped (int-1r4n3v), with `--json` documents at `schema_version: 1` (D12) documented in docs/output.md, and no host ever started by a read.

Acceptance checks:
ac1 (3.1): Given `hekma status`, then it prints HOST, PROXY, FLEET, RUNS and UPDATE rows (plus STATE when the schema needs a migration or cannot be read), finds the host with find() and never starts one, reads the state through its own read-only open, and `--json` prints the documented schema v1 document.
ac2 (3.1, #20): Given `hekma status`, then the UPDATE row reads the passive check's cache only, never the network; HEKMA_NO_UPDATE_CHECK, KTESIO_NO_UPDATE_CHECK and CI=true turn it off and it says which; `status` runs no passive check of its own.
ac3 (3.2): Given the blocking SSE parser `cli/sse.rs`, then frame fixtures cover multi-line data, id, comments, every line ending, lagged and filter-error markers without an id.
ac4 (3.2, #21): Given `hekma events [--selector] [--kinds] [--since <seq>] [--json]`, then it never starts a host (none running: exit 1), prints NDJSON `{schema_version:1, seq, event}` with the host's markers as records with `seq: null`, maps 409 cursor-below-retention and cursor-past-tail to exit 2, and exits 0 when the host shuts down; an integration test runs it against a real `hekma serve`.
ac5 (3.3): Given `hekma why <agent|run>`, then it narrates Engine::explain (causes with config key and source, SINCE, the remedies that act now and those the planner refuses) and computes nothing; `--json` is `{schema_version: 1, ...Explanation}`.
ac6 (6.5, #19): Given `hekma doctor`, then it checks the state dir, secrets.toml and shim-host-key through the engine's owner-only check (skip, "not checked here", where the check does not apply), a stale control.json, host build skew, a pending schema migration, a missing Policy Rate, the host's handoff check and TLS (host-only, never starting a host), and the terminal's colour, UTF-8 locale and width; it exits 1 only when a check fails; `--json` is schema v1.
ac7 (7.1): Given `hekma calls summary --by model|run|binding|day [--from --to --run --binding] [--json]`, then it prints the engine's Engine::calls_summary groups and totals (money through render_dollars) and `--json` is the same document GET /v0/calls/summary answers.
ac8 (7.2): Given `hekma agent usage <name> --since <period>`, then it prints Engine::usage_for_period for a duration back from now (30m, 24h, 7d, 2w) or an RFC 3339 time, and `--json` is `{schema_version: 1, ...UsagePeriod}`.
ac9 (7.3, #14): Given any command that takes a Run id, then it also takes a unique suffix (6-26 characters, a copied `…` and `run_` dropped) resolved through Engine::resolve_run_suffix (or GET /v0/runs/resolve when only a host can read the state); an ambiguous suffix exits 2 listing the candidates; a registered agent's name wins over a suffix.
ac10: Given every command above, then docs/commands.md has its section, docs/output.md its schema, the CHANGELOG an Unreleased entry, and tests cover it.

Status: done
