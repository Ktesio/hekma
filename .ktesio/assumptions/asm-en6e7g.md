+++
id = "asm-en6e7g"
kind = "assumption"
title = "script"
created = "2026-11-30"
links = ["depends_on:int-5f74ds"]
paths = [".github/workflows/ci.yml", "scripts/ci_changes.py", "scripts/test_automation.py"]
tags = ["ci", "status-in-progress"]
confidence = 0.8
leash = 2
+++

Implement the changes detection as a repo Python script instead of dorny/paths-filter: no new third-party action, and the base-commit rule needs custom logic

Assumed: script
