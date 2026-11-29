+++
id = "int-8bh70e"
kind = "intent"
title = "Windows detached stdio leak fix + Linux-CI detach-e2e skip scoped to x86-64"
created = "2026-11-29"
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-15-4-windows-stdio-leak-and-x86-skip-scope.md#74bc8f41"
+++

Problem: (A, Fibery 181) On Windows, a detached agent inherits its spawning hekma command's stdio pipe WRITE-ENDS — any script capturing agent start --detach output via pipes blocks until the agent exits. Root cause RESOLVED by investigation (2026-10-16): std's default Windows spawn passes NO PROC_THREAD_ATTRIBUTE_HANDLE_LIST while bInheritHandles=TRUE, and every stdio std provides (Stdio::from(File), null(), piped()) is created/duplicated INHERITABLE — so the detached child inherits EVERY inheritable handle in the parent's table, including kt's own stdout/stderr pipe write-ends. The in...

Acceptance checks:
ac1: Given a Windows host with a piped parent, when a detached start's command exits, then the parent's pipes EOF within the bound (the regression test's assertion) — and the non-detached paths are byte-unchanged.
ac2: Given a panic between clear and restore, then the three handles are restored (the guard's test arm).
ac3: Given linux CI on arm64, when the adoption/detach family runs, then the detach e2e executes (no skip); given x86-64, it still skips with #109 named.
ac4: Given the local battery, then cargo check/clippy/fmt --target x86_64-pc-windows-gnu + the full Unix gates pass; no Unix behavior change.
ac5: Docs carry the corrected mechanism (no false "std restricts inheritance" claims remain).

Status: done
Full text: _bmad-output/implementation-artifacts/spec-15-4-windows-stdio-leak-and-x86-skip-scope.md
