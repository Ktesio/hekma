+++
id = "asm-3yre93"
kind = "assumption"
title = "accept"
created = "2026-11-30"
links = ["depends_on:int-5f74ds"]
paths = [".github/workflows/ci.yml", "docs/testing.md", "scripts/test_automation.py"]
tags = ["ci", "status-in-progress"]
confidence = 0.8
leash = 50
+++

Accept that PRs from forks get no CI run from ci.yml once pull_request is dropped (maintainer pushes the branch to run it); documented in ci.yml and docs/testing.md

Assumed: accept
