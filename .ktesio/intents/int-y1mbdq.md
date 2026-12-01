+++
id = "int-y1mbdq"
kind = "intent"
title = "Deferred: shim-rpc v1 has write_stdin but no subscribe_stdout push frames yet, so an ACP session's stdout c..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-24-1-one-shim-per-s...~3#66c42885"
+++

source_spec: spec-24-1-one-shim-per-supervised-process.md (Phase 2: ACP stdio across a restart) summary: shim-rpc v1 has write_stdin but no subscribe_stdout push frames yet, so an ACP session's stdout cannot ride a Shim. evidence: crates/hekma-engine/src/shim/proto.rs. Trigger: phase 2 (the ACP backend moving onto the Shim).

Deferred from: From spec-24-1 (one Shim per supervised process) — phase 1 build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
