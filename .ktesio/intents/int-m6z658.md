+++
id = "int-m6z658"
kind = "intent"
title = "Deferred: a child Run ended with its parent only inside a supervised agent"
created = "2026-12-09"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Closing a Run left its child Runs open 9ec575f7#4f976811"
+++

Closing a Run left its child Runs open. source_spec: intent int-0m56ax (rulings dec-ryffsq, dec-b2xk8t, dec-camzqw) summary: a child Run ended with its parent only inside a supervised agent. Closing a grouping Run, removing a binding or the sweep's silent window left the Runs beneath open with valid Run Keys. evidence: crates/hekma-engine/src/domain/runs/ops.rs (close, move_to); the new tests failed before the fix. resolved: any end of a Run ends every open Run beneath it and revokes their credentials; the sweep spares a Run with a busy, held or parked Run beneath it; a Selector stop or drain reports a member its own set ended as done 2026-12-08

Deferred from: Children end with any parent (int-0m56ax, 2026-12-08)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at cc2c77482249
