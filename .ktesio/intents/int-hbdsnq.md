+++
id = "int-hbdsnq"
kind = "intent"
title = "Deferred: Not settled by a run: an upgrade where the binary was replaced at the same path (/proc/self/exe r..."
created = "2026-12-03"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Not settled by a run: an upgrade where th... c0d75f07#2ba837e9"
+++

source_spec: docs-port findings item 23 (in-place upgrades; decision dec-k7pb8m) summary: Not settled by a run: an upgrade where the binary was replaced at the same path (/proc/self/exe reading … (deleted) on Linux, Homebrew's Cellar path), and an upgrade under systemd Type=simple or as a container's PID 1, where the old host's exit may end the unit or the container. Nothing in begin_upgrade handles either; the docs list them as untested. evidence: crates/hekma-host/src/lib.rs (begin_upgrade), docs/hosting.md. Trigger: an upgrade drill on Linux under systemd and in a container.

Deferred from: From the docs-port findings, Shim, Handoff and crash recovery (items 22–24) — review, 2026-12-02
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 5f886e023621
