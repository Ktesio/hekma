+++
id = "int-0t5rtq"
kind = "intent"
title = "Deferred: Windows AI-14 fail-closed spawn arm has no runtime test on any host (compile-checked + clippy-cle..."
created = "2026-12-08"
supersedes = ["int-k92qt5"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Windows AI-14 fail-closed spawn arm has n... 6915044d#0d0b974d"
+++

source_spec: spec-11-1-engine-robustness-batch.md summary: Windows AI-14 fail-closed spawn arm has no runtime test on any host (compile-checked + clippy-clean on x86_64-pc-windows-gnu only). evidence: Blind-hunter + verification-gap findings from the 11-1 review (2026-09-11); needs a Windows CI leg → 11-5 (AI-29/35/38/54 batch). resolved: story 11-5 (2026-09-11) — a #[cfg(test)] module in crates/ktesio-engine/src/backends/windows/mod.rs (cfg-allowed in the boundary gate's backends home) hosts the arm's tests ON the windows-latest CI leg: spawn_of_a_real_child_verifies_a_nonzero_creation_time_and_stops_clean drives the production spawn of a real fake_agent and asserts the verified non-zero creation-time fingerprint (never the 0 sentinel), and start_time_read_fails_closed_for_an_absent_pid pins the failed-read path (None from the process_start_time seam) that the spawn arm fails closed on. Compile-checked on Unix via cargo check -p ktesio-engine --lib --profile test --target x86_64-pc-windows-gnu.

Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
