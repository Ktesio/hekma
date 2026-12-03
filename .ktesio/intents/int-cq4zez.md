+++
id = "int-cq4zez"
kind = "intent"
title = "Deferred: TCK usage/observed row-count helpers conflate DB open/query errors with zero rows, producing misl..."
created = "2026-12-03"
links = ["touches:int-mxqttm"]
supersedes = ["int-xnzwm8"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@TCK usage/observed row-count helpers conf... ff8912bf#d4328b1f"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md summary: TCK usage/observed row-count helpers conflate DB open/query errors with zero rows, producing misleading "have 0" timeout reasons instead of the actual error. evidence: Story 6-4 adversarial review (blind-hunter + edge-case-hunter); diagnostic polish only — the section still fails on timeout. Propagate Result through the helpers when touched next. resolved: story 15-3 (2026-10-17) — usage_row_count/observed_row_count return Result with named open/query errors, the shared wait poll propagates the FIRST read error immediately (never a "have 0" timeout), and the inverted pin (usage_row_helpers_name_db_errors_and_propagate_them_ immediately) proves the immediacy under the full 30s budget.

Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
