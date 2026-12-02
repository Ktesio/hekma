+++
id = "int-da3k2k"
kind = "intent"
title = "14: ACP Backend Support (14-1..14-6, batch epic)"
created = "2026-12-02"
supersedes = ["int-ah3vjb"]
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-epic-14-acp-backend-support.md#d420c36d"
+++

Problem: Integrating any new backend agent into Hekma costs bespoke adapter work, while the industry has converged on the Agent Client Protocol (ACP) — Zed's JSON-RPC-over-stdio standard, spoken natively by Gemini CLI and Hermes Agent (hermes-acp) and via adapters by Claude Code. Hekma cannot currently front any of them without per-agent work, and its metering pipeline silently drops cached tokens even for the agents it does support.

Acceptance checks:
ac1: Given an ACP v1 agent binary, when registered with --kind acp and a launch command and started, then the handshake completes, state reaches running, a sent prompt streams the agent's chunks into the output log and events, and stop terminates cleanly after session/cancel.
ac2: Given a turn in flight, when a second send arrives, then it is refused with a surfaced in-flight error and the first turn is unaffected.
ac3: Given the agent emits usage_update, when updates arrive, then the context-usage figure is surfaced (log + show --json) and is NOT written into the billing ledger.
ac4: Given usage from ANY tier of the billing path (observed base-URL or sentinel), when a turn completes, then input/output/cached token counts land in the ledger exactly once (dedup keys stable) and token budgets enforce on the total including cached.
ac5: Given a source reporting a known cached shape, when parsed, then cached_tokens persists and cost derives at the configured cached rate — or at the input rate when none is configured, surfacing the conservative default in docs.
ac6: Given no billing-grade usage source, when the fleet is listed, then the token/cost cells show the honest — with a notice naming the tiers attempted (and the context-usage state), and nothing is fabricated.
ac7: Given an agent advertising loadSession, when the engine exits and the next command re-adopts, then the session resumes via session/load; otherwise a new session opens with an honest note.
ac8: Given all stories merged, the four house gates pass, coverage ≥ 95% holds, the adapter contract's public surface shows no diff (semver clean), and no new dependency enters the tree.

Status: in-progress
Full text: _bmad-output/implementation-artifacts/spec-epic-14-acp-backend-support.md
