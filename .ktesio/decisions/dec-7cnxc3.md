+++
id = "dec-7cnxc3"
kind = "decision"
title = "Change proposal: Adoptability (Observability, CI Recipes, the Adapter Gallery)"
created = "2026-11-29"
tags = ["bmad", "change-proposal", "status-approved"]
source = "_bmad-output/planning-artifacts/sprint-change-proposal-2026-10-23-adoptability.md#d83c6ced"
+++

Status: APPROVED 2026-10-23 (Islam, Batch mode) — proposal as drafted; D1 = option (a); D2 = verbatim; D3 = in-repo. Applied the same day on branch docs/adoptability.

## Section 1 — Issue Summary
**Problem statement.** Hekma runs agents well, but a newcomer's first hour lacks the artifacts
adoption runs on. Governance metrics do not feed the Grafana/Datadog stacks enterprises already
live inside; there is no recipe for running a governed bot in CI (the "agents that can't run away
in your pipeline" fear is unserved); and there is no validated index of which agents run under
Hekma today beyond the per-adapter docs pages. Islam's brainstorm ratified three workstreams —
OTLP telemetry export, agents-in-CI, the adapter gallery — and the Analyst pass verified the repo
claims they rest on.

**Issue type:** new strategic requirement (adoption/positioning); nothing failed.

**Evidence — what the three workstreams build on (Analyst-verified):**

| Need | Today in Hekma | Evidence |
| --- | --- | --- |
| Metrics derived from committed engine events | `EngineEvent` = Transition / BudgetBreach / UsageUpdate on a bounded broadcast bus; payloads schema-versioned; subscribers are read-only and can never block supervision | `crates/hekma-engine/src/domain/bus.rs:113-123`, `:25-34`, `:35-48` |
| A host-owned exporter surface | `hekma-host` flags `--listen`/`--bearer-secret`/`--state-dir`/`--metering-listen`/`--log-capture`; the host is already the HTTP adapter (AD-20) | `crates/hekma-host/src/main.rs:47-111` |
| Durable export discipline exists to borrow from | The outbox: `GET /v0/export` + ack cursor, monotonic seq, written at the same three commit points | `docs/control-api.md:75-76`, `:180-301` |
| CI recipe artifact base | Static musl x86_64 leg ships `hekma` + `hkm` +...

Full text: _bmad-output/planning-artifacts/sprint-change-proposal-2026-10-23-adoptability.md
