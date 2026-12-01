+++
id = "int-jfshvv"
kind = "intent"
title = "Deferred: backends::shim_listen/shim_connect return Unsupported on Windows"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-1-one-shim-per-s...~2#32720b3c"
+++

source_spec: spec-24-1-one-shim-per-supervised-process.md (Phase 2: the Windows transport) summary: backends::shim_listen/shim_connect return Unsupported on Windows; the named pipe with an owner-only DACL lands with the wiring. evidence: crates/hekma-engine/src/backends/mod.rs. Trigger: phase 2.

Deferred from: From spec-24-1 (one Shim per supervised process) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
