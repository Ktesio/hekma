+++
id = "asm-f9m5rc"
kind = "assumption"
title = "A Run that owns no process and ends frees the Runs it held or parked beneath it"
created = "2026-12-03"
links = ["implements:int-m06vn1"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs"]
tags = ["sweep"]
confidence = 0.8
leash = 50
+++

The hook is in ops::move_to (every end path: close, close_run_as/by, binding removal, the sweep's silent-window end); the process cascade's own ends of in-process children skip it, since the cascade ends every Run beneath anyway. held_ancestor stops at the first ended ancestor, matching the snapshot chain and PARKED_RUNS_SQL. Freed Runs restart their idle window only if they were parked or held just before the end.
