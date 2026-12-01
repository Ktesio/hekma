+++
id = "dec-mj5pbk"
kind = "decision"
title = "Docs-only base: green push-run before, else merge-base with main, else full CI"
created = "2026-12-01"
links = ["implements:int-5f74ds"]
supersedes = ["asm-gbdzk7"]
paths = ["scripts/ci_changes.py", ".github/workflows/ci.yml"]
tags = ["ci"]
+++

scripts/ci_changes.py diffs (with --no-renames) against the push's `before` only when it is an ancestor of HEAD and a successful ci.yml PUSH run of Ktesio/hekma itself exists on it (fork runs do not count); otherwise against the merge-base with origin/main; otherwise, for non-push events, or on any error, every Rust step runs. Paths Rust reads under docs/ (RUST_READS_GLOBS) count as Rust. The gated steps run unless the output is exactly rust=false, and gated jobs run even if `changes` fails. Supersedes the looser wording of asm-gbdzk7 with what shipped in #488.
