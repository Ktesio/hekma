+++
id = "dec-q24d9p"
kind = "decision"
title = "Architecture: Amendments (2026-10-19) — ratified from story 17-1's bounded-options proposal (_bmad-output..."
created = "2026-11-29"
tags = ["bmad"]
source = "_bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md@Invariants & Rules/Amendments (2026-10-19) — ratified f...#9e6dcbd3"
+++

- **AD-2 (2026-10-19):** the publishable-crate list gains `hekma-host` (bin + lib; the AD-20
  Service Host — depends only on `hekma-engine`'s public API plus its own Control-API types). The
  CI boundary-gate allowlist gains `|host` in the same change; the automation pin follows.
- **AD-20 (2026-10-19):** the three deferred decisions are settled: name `hekma-host`, HTTP stack
  **axum 0.8** (NFR-8 review — the marginal axum/tower crates ride the hyper/http/tokio stack
  already in-tree; the `cargo tree` diff is recorded in 17-3's PR — where axum enters; erratum
  2026-10-19, the original application said 17-2 —, hyper-direct the honest
  fallback), and AD-18's outcome re-ratified coarse. Picked by Islam 2026-10-19, applied verbatim.
- **AD-18 (2026-10-19):** reopen trigger (1) is measured and closed. 17-1's `--serve-shape` run of
  record (linux x86_64, release, review-hardened; CI-blocking): read p99 **5.07 ms** vs < 1000 ms
  (~197× headroom); CPU **1.94 %/instance** over the schedule-aware conservative effective count
  of 10 vs ≤ 2 % (~1.03× — the tight budget; process-wide and load-model-sensitive, so any host
  demand growth re-runs `--serve-shape` before a scaling claim); RSS **0.96 MiB**/instance vs
  ≤ 50 MiB (~52×). The bounded stop stalls in-flight reads ~2.0 s (4 of 610 fleet samples) —
  bounded, amortizing, no cascade. **The coarse two-mutex model is re-ratified;** the per-instance
  plan (`ai-63b-lock-model-decision-2026-08-27.md`) stays archived behind the standing triggers.

Source: _bmad-output/planning-artifacts/architecture/architecture-ktesio-2026-07-02/ARCHITECTURE-SPINE.md
