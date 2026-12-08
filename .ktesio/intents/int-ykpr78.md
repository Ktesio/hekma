+++
id = "int-ykpr78"
kind = "intent"
title = "Deferred: Windows adopted-process exit-code retrieval"
created = "2026-12-08"
supersedes = ["int-wg3dmc"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Windows adopted-process exit-code retrieval 3c89f1b5#8f5341fd"
+++

source_spec: spec-11-1-engine-robustness-batch.md summary: Windows adopted-process exit-code retrieval — AI-13's "exit code unavailable" rationale is Unix-specific; on Windows the HANDLE opened at adoption could yield the code via GetExitCodeProcess. evidence: Blind-hunter finding from the 11-1 review (2026-09-11); belongs in the cross-platform batch (11-5). resolved: story 11-5 (2026-09-11) — the adopted-handle poll in crates/ktesio-engine/src/backends/windows/mod.rs (WindowsProcess::reap_if_exited, adopted arm) already reads the REAL exit code via GetExitCodeProcess and reports Exited { code: Some(n) }, so a Windows adopted exit flows into the crash cause's Exited(Some) arm carrying its true code; the supervisor's CrashInput::Exited(None) if adopted cause (domain/supervisor.rs) is now documented as the Unix-shaped case (Windows reaches it only for a genuinely unreadable code), and ai13_adopted_process_exit_records_the_unavailable_exit_code_cause (tests/adoption.rs) records the per-OS split. Windows-hosted proof: the windows-latest matrix leg runs the adoption suite + the cfg(windows)-hosted backend tests; compile-checked on Unix via cargo check -p ktesio-engine --target x86_64-pc-windows-gnu.

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
