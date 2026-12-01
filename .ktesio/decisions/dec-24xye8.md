+++
id = "dec-24xye8"
kind = "decision"
title = "llvm-cov report excludes test code, conformance bins and engine examples"
created = "2026-12-01"
links = ["implements:int-5f74ds"]
supersedes = ["asm-nvp1k1"]
paths = [".github/workflows/ci.yml", "scripts/test_automation.py"]
tags = ["ci", "coverage"]
+++

The coverage job's llvm-cov report uses --ignore-filename-regex 'crates/hekma-conformance/src/bin/|crates/hekma-engine/examples/|(^|/)tests(/|\.rs$)': tests/ directories and tests.rs modules (as tarpaulin excluded), plus the conformance test-support bins and engine examples. Inline #[cfg(test)] modules inside source files are still counted (llvm-cov cannot exclude them by filename); without them the figure was 95.82%. The temporary coverage-compare.yml this record first named was removed before #491 merged.
