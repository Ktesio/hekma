+++
id = "asm-k0s3pc"
kind = "assumption"
title = "keep frame"
created = "2026-12-03"
links = ["depends_on:int-gdcjjk"]
paths = ["crates/hekma-engine/src/domain/supervisor/mod.rs", "crates/hekma-engine/src/domain/supervisor/reaper.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/lib.rs", "crates/hekma/tests/shim_cli.rs"]
tags = ["bug", "ci", "coverage", "cross-os", "docs-port", "docs-port-findings", "handoff", "merge", "stacked-prs", "test", "unattended", "windows"]
confidence = 0.9
leash = 50
+++

Keep the handoff Ready frame unchanged (count only) so an old predecessor and new successor still interoperate; skipped names go only in the successor's notice

Assumed: keep frame
