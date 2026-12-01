+++
id = "int-cr85ca"
kind = "intent"
title = "Deferred: No Windows enumerator: Shims run on Unix only (24-1 phase 2), so Windows Runs stay unreported"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-4-bypass-detecti...#c1665abc"
+++

source_spec: spec-22-4-bypass-detection-in-the-shim.md (T3: Windows) summary: No Windows enumerator: Shims run on Unix only (24-1 phase 2), so Windows Runs stay unreported. The Job-list plus GetExtendedTcpTable enumerator lands with the Windows Shim. evidence: crates/hekma-engine/src/backends/mod.rs (tree_remote_addrs). Trigger: the Windows Shim (24-1's named-pipe phase).

Deferred from: From spec-22-4 (bypass detection in the Shim) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
