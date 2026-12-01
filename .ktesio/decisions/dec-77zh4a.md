+++
id = "dec-77zh4a"
kind = "decision"
title = "tarpaulin_include marker stays in code; the llvm-cov job does not set it"
created = "2026-12-01"
links = ["implements:int-5f74ds"]
supersedes = ["asm-7jw6ah"]
paths = [".github/workflows/ci.yml", "scripts/test_automation.py"]
tags = ["ci", "coverage"]
+++

Corrects asm-7jw6ah. The `#[cfg(not(tarpaulin_include))]` attributes stay in the six crates, but the llvm-cov job does NOT pass `--cfg tarpaulin_include`: as a real cfg it compiles the marked items out (E0601, hermes_shim lost its main). So the marked code is now built and counted in coverage, which makes the gate stricter; the total was still 95.64% on #491. test_automation.py pins that ci.yml sets neither that cfg nor cargo-tarpaulin. The marker is now inert; renaming or removing it is optional cleanup.
