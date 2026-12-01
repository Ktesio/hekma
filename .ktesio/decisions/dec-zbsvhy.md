+++
id = "dec-zbsvhy"
kind = "decision"
title = "Automatic reconcile reference: compatibility is pre-release only"
created = "2026-12-01"
supersedes = ["dec-hbmyn9"]
paths = ["crates/hekma/src/cli/run.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Supersedes dec-hbmyn9 on its compatibility rationale; the reference scheme itself is unchanged.

Correction: reconciliation is unreleased (on main since v0.11.0 only), so no shipped release built the unsuffixed reference. Keeping the default form (source host, no note) unchanged spares only state.db files written by pre-release builds. Also corrected: a retry of an older suffix-less provider- or note-sourced submission is NOT harmless on such a dev database. The new reference differs, so it can re-store figures X and, if a later correction Y was stored, make X the newest submission again (reverting Y). This affects unreleased builds only.
