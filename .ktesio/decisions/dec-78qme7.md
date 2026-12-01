+++
id = "dec-78qme7"
kind = "decision"
title = "hekma-host takes the Handoff flags, HEKMA_HANDOFF, HEKMA_SHIM and its own shim command"
created = "2026-12-01"
paths = ["crates/hekma-host/src/main.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Item 22/24. `hekma-host` gets parity with `hekma serve` for Handoff Mode and the Shim: `--handoff`, `--no-handoff`, `HEKMA_HANDOFF` and `HEKMA_SHIM` resolve through shared functions in the hekma-host library (`handoff_mode`, `shim_exe_from_env`), and the binary answers the hidden `shim` command so it is its own Shim program. The docs said it takes the same flags; making the code match is small, and a container on `hekma-host` (PID 1) otherwise can never use the Shim. It still takes no `--upgrade` (a client command of `hekma serve`), and the docs say so. Alternative rejected: documenting the gap, which would leave the container image, the case Handoff exists for, without it. Tests: binary_flags.rs (help, bad HEKMA_HANDOFF refused before the state dir is touched, `shim` contract against a real Shim hello), and unit tests on the shared functions.
