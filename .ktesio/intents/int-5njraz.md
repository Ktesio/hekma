+++
id = "int-5njraz"
kind = "intent"
title = "Deferred: Windows AI-14 fail-closed spawn arm has no runtime test on any host (compile-checked + clippy-cle..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-11-1-engine-robustn...~2#d49484bd"
+++

source_spec: spec-11-1-engine-robustness-batch.md summary: Windows AI-14 fail-closed spawn arm has no runtime test on any host (compile-checked + clippy-clean on x86_64-pc-windows-gnu only). evidence: Blind-hunter + verification-gap findings from the 11-1 review (2026-09-11); needs a Windows CI leg → 11-5 (AI-29/35/38/54 batch). resolved: story 11-5 (2026-09-11) — a #[cfg(test)] module in crates/ktesio-engine/src/backends/windows/mod.rs (cfg-allowed in the boundary gate's backends home) hosts the arm's tests ON the windows-latest CI leg: spawn_of_a_real_child_verifies_a_nonzero_creation...

Deferred from: Deferred from: implementation of spec-7-5-benchmark-the-performance-budgets (review triage, 2026-09-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
