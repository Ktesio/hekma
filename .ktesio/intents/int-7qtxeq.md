+++
id = "int-7qtxeq"
kind = "intent"
title = "11-1 Engine robustness batch — 11 honest-diagnostic and correctness fixes"
created = "2026-11-29"
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-11-1-engine-robustness-batch.md#513d3a0b"
+++

Problem: Eleven retro action items (AI-4/7/8/9/12/13/14/15/16/41/44) record places where ktesio-engine is silently dishonest — errors that name the wrong path, pauses that report success they can't back, a crash-reaper that ignores persistent poll failures, a usage ledger that drops events on INSERT failure, O(N) lookups, and adoption that skips budget re-evaluation.

Acceptance checks:
ac1: Given the working tree, when cargo check --workspace --all-targets runs, then it compiles with zero errors and zero dead_code warnings
ac2: Given each of the 11 items, when its test runs, then it asserts the honest behavior described in the I/O matrix and fails against the pre-fix code's behavior where distinguishable
ac3: Given a budget-breached run is adopted after engine restart, when the reaper settles, then a breach event exists and the instance is paused/stopped per policy without further usage
ac4: Given a usage event whose INSERT fails, when the next drain runs, then the cursor has not advanced past it and the event commits on retry exactly once (dedup key holds)
ac5: Given kt agent show <name> --json on an unknown name, when it runs, then exit code 3 with the NotFound diagnostic (M2 contract unchanged)
ac6: Given the full battery (fmt, clippy -D warnings, tests, check_docs), when run at story end, then all green

Status: done
Full text: _bmad-output/implementation-artifacts/spec-11-1-engine-robustness-batch.md
