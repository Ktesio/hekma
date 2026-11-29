+++
id = "int-dfgsey"
kind = "intent"
title = "AI-17: Pin workspace toolchain to 1.96.1 via rust-toolchain.toml"
created = "2026-11-29"
tags = ["bmad", "type-chore", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-ai-17-pin-workspace-toolchain.md#1053891d"
+++

Problem: The workspace MSRV is 1.96.1 (bundled libsqlite3-sys 0.38.1 needs cfg_select!, stabilized in 1.96.1), but a bare cargo here resolves to a lower toolchain (mise pins rust and, absent a toolchain file, falls back below MSRV), so contributors must type cargo +1.96.1 for every gate or the build fails with E0658.

Acceptance checks:
ac1: Given the repo root has rust-toolchain.toml, when I run bare cargo --version in the repo, then it reports 1.96.1.
ac2: Given the pin exists, when I run the full gate suite with bare cargo (fmt/clippy/test/tarpaulin) plus the python + grep gates, then all pass with no +1.96.1.
ac3: Given the pin exists, when I run cargo +1.96.1 --version, then it still reports 1.96.1 (explicit form unbroken).
ac4: Given scripts/test_automation.py, when it runs, then all tests pass — including the MSRV-floor assertions.
ac5: Given CI, when it runs, then the stable jobs test on stable and the msrv job still proves the 1.96.1 floor (both coverages preserved).
ac6: Given the release workflow, when a tag is pushed, then release artifacts are built with stable, not forced onto 1.96.1.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-ai-17-pin-workspace-toolchain.md
