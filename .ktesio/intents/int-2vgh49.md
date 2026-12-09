+++
id = "int-2vgh49"
kind = "intent"
title = "Deferred: a Run's end ends its whole open subtree in the same writer job, and a sweep pass limits the Runs ..."
created = "2026-12-09"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@One end can cascade any number of Runs in... 7b3a8fb7#523acbc2"
+++

One end can cascade any number of Runs in one writer transaction. source_spec: intent int-0m56ax (both review passes) summary: a Run's end ends its whole open subtree in the same writer job, and a sweep pass limits the Runs it ends, not the Runs beneath them. Callers are capped at 1,000 open Runs per root; the Operator and a Host are not. evidence: crates/hekma-engine/src/domain/runs/ops.rs (move_to_with), domain/runs/lease.rs (SWEEP_BATCH). Chunking would need the proxy to keep fencing the Runs not yet ended. Trigger: an Operator-built tree of many thousands of Runs.

Deferred from: Children end with any parent (int-0m56ax, 2026-12-08)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at cc2c77482249
