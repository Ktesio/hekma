+++
id = "asm-nvp1k1"
kind = "assumption"
title = "exclude"
created = "2026-11-30"
links = ["depends_on:int-5f74ds"]
paths = [".github/workflows/ci.yml", ".github/workflows/coverage-compare.yml", "scripts/test_automation.py"]
tags = ["ci", "status-in-progress"]
confidence = 0.7
leash = 2
+++

Exclude tests/ directories and tests.rs modules from the llvm-cov report, matching tarpaulin's default exclusion of test code

Assumed: exclude
