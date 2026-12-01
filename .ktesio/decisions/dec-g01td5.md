+++
id = "dec-g01td5"
kind = "decision"
title = "No CI for fork PRs (no pull_request trigger)"
created = "2026-12-01"
links = ["implements:int-5f74ds"]
supersedes = ["asm-3yre93"]
paths = [".github/workflows/ci.yml", "docs/testing.md"]
tags = ["ci"]
+++

ci.yml triggers on push "**", schedule and workflow_dispatch only (#487). A PR from a fork gets no ci.yml run until a maintainer pushes its branch to Ktesio/hekma; the trade-off is stated in ci.yml's trigger comment and docs/testing.md. Confirmed against main after #487/#488/#491 merged.
