+++
id = "dec-r4xtmn"
kind = "decision"
title = "Skipped test-matrix legs run on ubuntu-latest"
created = "2026-12-01"
links = ["implements:int-5f74ds"]
supersedes = ["asm-fezy3c"]
paths = [".github/workflows/ci.yml"]
tags = ["ci"]
+++

The test matrix's runs-on is `needs.changes.outputs.rust != 'false' && matrix.os || 'ubuntu-latest'`: on a docs/records-only push every leg keeps its check name but runs on ubuntu-latest, so no macOS or Windows runner is spent. Confirmed against main after #488.
