+++
id = "asm-g0psqa"
kind = "assumption"
title = "A Run that owns no process and ends frees the Runs only it held or parked beneath it"
created = "2026-12-08"
links = ["implements:int-m06vn1"]
supersedes = ["asm-f9m5rc"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs"]
tags = ["sweep"]
confidence = 0.8
leash = 50
+++

The hook is in ops::move_to (every end path: close, close_run_as/by, binding removal, the sweep's silent-window end); the process cascade's own ends of in-process children skip it, since the cascade ends every Run beneath anyway. held_ancestor walks past an ended ancestor only to find a paused agent (dec-8gcj5g); an Operator hold stops there. Freed Runs restart their idle window only if they were parked or held just before the end.

Supersedes asm-f9m5rc, brought up to the code at 8b0fbbc4. Not accepted or rejected.
