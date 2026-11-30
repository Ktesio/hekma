+++
id = "int-ajhagx"
kind = "intent"
title = "14.6: Cached tokens across the metering pipeline (D8, ACP-independent — FOUNDATION)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 14.6: Cached tokens across the metering pipeline (D...#ed6810f1"
+++

The gap predates ACP and bites every kind: metering/parse.rs explicitly ignores prompt_tokens_details (OpenAI's cached_tokens home) and total_tokens; the Rate cost model carries only input/output prices; the ledger has no cached column. This story: ParsedUsage parses the three provider cached shapes (OpenAI prompt_tokens_details.cached_tokens; Anthropic cache_read_input_tokens + cache_creation_input_tokens; Gemini cachedContentTokenCount) — absence of a known field parses as known-zero, unknown fields stay uninterpreted (honest lower bound); the ledger gains an additive nullable cached_to...

Part of: Epic 14: ACP Backend Support

Acceptance checks:
ac1: The gap predates ACP and bites every kind: metering/parse.rs explicitly ignores prompt_tokens_details (OpenAI's cached_tokens home) and total_tokens; the Rate cost model carries only input/output prices; the ledger has no cached column. ... (line 1139)
ac2: Execution order (amended 2026-09-19 — metering is critical): 14-1 (transport core) → 14-6 (cached-token pipeline foundation) → 14-3 (ACP usage acquisition) → 14-2 (sessions across lifetimes) → 14-5 (hermes deprecation path) →... (line 1152)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1138)
