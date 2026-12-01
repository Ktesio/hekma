+++
id = "asm-gbdzk7"
kind = "assumption"
title = "as stated"
created = "2026-11-30"
links = ["depends_on:int-5f74ds"]
paths = [".github/workflows/ci.yml", "scripts/ci_changes.py", "scripts/test_automation.py"]
tags = ["ci", "status-in-progress"]
confidence = 0.85
leash = 2
+++

Diff a push against its before commit only when a CI run on before concluded success; otherwise against the merge-base with main; otherwise run everything

Assumed: as stated
