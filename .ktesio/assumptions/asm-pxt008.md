+++
id = "asm-pxt008"
kind = "assumption"
title = "add field"
created = "2026-12-03"
links = ["depends_on:int-gdcjjk"]
paths = ["crates/hekma-engine/src/domain/supervisor/mod.rs", "crates/hekma-engine/src/domain/supervisor/reaper.rs", "crates/hekma-engine/src/engine.rs", "crates/hekma-host/src/lib.rs", "crates/hekma/tests/shim_cli.rs"]
tags = ["bug", "ci", "coverage", "cross-os", "docs-port", "docs-port-findings", "handoff", "merge", "stacked-prs", "test", "unattended", "windows"]
confidence = 0.85
leash = 50
+++

Add a public `skipped` field to HostRecovery (hekma-engine 0.12.0 is unreleased; noted in CHANGELOG)

Assumed: add field
