+++
id = "int-607bz1"
kind = "intent"
title = "Deferred: Windows adopted-process exit-code retrieval"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-11-1-engine-robustn...#a15b806a"
+++

source_spec: spec-11-1-engine-robustness-batch.md summary: Windows adopted-process exit-code retrieval — AI-13's "exit code unavailable" rationale is Unix-specific; on Windows the HANDLE opened at adoption could yield the code via GetExitCodeProcess. evidence: Blind-hunter finding from the 11-1 review (2026-09-11); belongs in the cross-platform batch (11-5). resolved: story 11-5 (2026-09-11) — the adopted-handle poll in crates/ktesio-engine/src/backends/windows/mod.rs (WindowsProcess::reap_if_exited, adopted arm) already reads the REAL exit code via GetExitCodeProcess and reports Exited...

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
