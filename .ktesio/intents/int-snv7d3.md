+++
id = "int-snv7d3"
kind = "intent"
title = "One test-support home for the embedding suites"
created = "2026-11-29"
tags = ["bmad", "type-refactor", "status-open"]
source = "_bmad-output/implementation-artifacts/spec-10-1-embedding-test-support-consolidation.md#5198305b"
+++

Problem: The epic-7 suites accumulated duplicated test infrastructure: 5+ near-identical manifest-TOML builders (uj3::write_flow_manifest, three in events_subscription.rs, perf-budgets write_heartbeat_manifest) and 2 lag-accumulating try_recv drain implementations (uj3::drain_receiver over the raw receiver, plus the EventSubscription-typed drain in events_subscription.rs). A schema or convention change must now be replicated by hand in every copy — the exact failure mode #164 predicted.

Acceptance checks:
ac1: Given the consolidated module, when any suite's fixture shape changes, then exactly ONE place edits.
ac2: Given all suites, when the full battery runs, then every assertion is unchanged and everything passes (fmt/clippy/tests/tarpaulin ≥95%/check_docs/test_automation).
ac3: Given the boundary gate, then kt's normal/build graph is unchanged.

Status: ready-for-dev
Full text: _bmad-output/implementation-artifacts/spec-10-1-embedding-test-support-consolidation.md
