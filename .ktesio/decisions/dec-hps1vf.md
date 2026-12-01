+++
id = "dec-hps1vf"
kind = "decision"
title = "Changes detection is a repo script, not a third-party action"
created = "2026-12-01"
links = ["implements:int-5f74ds"]
supersedes = ["asm-en6e7g"]
paths = [".github/workflows/ci.yml", "scripts/ci_changes.py"]
tags = ["ci"]
+++

The `changes` job runs scripts/ci_changes.py (no dorny/paths-filter): no new third-party action, and the base-commit rule needs custom logic. Pinned by CiChangesTests in scripts/test_automation.py. Confirmed against main after #488.
