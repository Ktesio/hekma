+++
id = "asm-7jw6ah"
kind = "assumption"
title = "keep"
created = "2026-11-30"
links = ["depends_on:int-5f74ds"]
paths = [".github/workflows/ci.yml", ".github/workflows/coverage-compare.yml", "scripts/test_automation.py"]
tags = ["ci", "status-in-progress"]
confidence = 0.75
leash = 2
+++

Keep the #[cfg(not(tarpaulin_include))] marker in code and set --cfg tarpaulin_include in the llvm-cov job, rather than renaming the cfg across six crates in this PR

Assumed: keep
