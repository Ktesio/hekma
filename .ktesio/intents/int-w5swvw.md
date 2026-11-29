+++
id = "int-w5swvw"
kind = "intent"
title = "Deferred: TCK usage/observed row-count helpers conflate DB open/query errors with zero rows, producing misl..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: _bmad-output/implementat...~8#29c4409a"
+++

source_spec: _bmad-output/implementation-artifacts/spec-6-4-prove-any-adapter-with-the-conformance-test-kit.md summary: TCK usage/observed row-count helpers conflate DB open/query errors with zero rows, producing misleading "have 0" timeout reasons instead of the actual error. evidence: Story 6-4 adversarial review (blind-hunter + edge-case-hunter); diagnostic polish only — the section still fails on timeout. Propagate Result through the helpers when touched next. resolved: story 15-3 (2026-10-17) — usage_row_count/observed_row_count return Result with named open/query errors, the share...

Deferred from: Deferred from: code review of spec-6-3-govern-and-interact-with-hermes-end-to-end-uj-1-for-real (2026-08-31)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
