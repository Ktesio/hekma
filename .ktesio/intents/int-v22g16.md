+++
id = "int-v22g16"
kind = "intent"
title = "Deferred: The engine-level cross-lifetime detach e2e (detached_start_survives_a_clean_engine_exit_and_the_n..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-epic-12-durable-det...~2#ccf565d5"
+++

source_spec: spec-epic-12-durable-detach-observed-channel.md summary: The engine-level cross-lifetime detach e2e (detached_start_survives_a_clean_engine_exit_and_the_next_engine_adopts) still runtime-skips on the linux-x86 CI leg (pre-existing #109 mitigation); the CLI-level e2e covers the behavior there, but the facade-level harness runs only on macOS/Windows legs. evidence: epic-12 step-04 verification-gap reviewer (rounds 1+2, 2026-09-15) — compensation verified (unskipped kt-binary e2e on Linux); fold into the #109 re-exec-deadlock follow-up.

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
