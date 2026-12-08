+++
id = "int-0017yd"
kind = "intent"
title = "Deferred: TCK polling helpers hard-code engine storage internals (usage_events/agent_instances SQLite schem..."
created = "2026-12-08"
links = ["touches:int-mxqttm"]
supersedes = ["int-9bx0ca"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@TCK polling helpers hard-code engine stor... 412e6a9f#5325dd0c"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md summary: TCK polling helpers hard-code engine storage internals (usage_events/agent_instances SQLite schema, agents/<name>/logs/agent.log path, adapter.json snapshot layout) instead of public engine seams. evidence: Story 6-4 adversarial review (blind-hunter); coupling is intra-workspace and CI-tested today, but breaks silently if engine storage/layout changes. Switch to public engine APIs (e.g. read_agent_log) when available. resolved: story 15-3 (2026-10-17) — every read with an existing public seam now routes through it (read_agent_log for log polls incl. the heartbeat-freeze proof, O(1) fleet_entry for the registered metering source, adapter::resolve for the --dump pair, EnginePaths for every state-root-relative path; scoped to tck.rs — uj3.rs keeps its own path joins BY DESIGN as the recorded test-infra module, not the kit surface); the two reads with NO seam (usage row counts, the registered-snapshot launch boolean) stay direct with the frozen-v1 residual coupling documented on the helpers and in docs/adapter-contract.md — no silent breakage remains.

Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
