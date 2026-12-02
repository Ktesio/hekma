+++
id = "les-66y27d"
kind = "lesson"
title = "Before merging a PR that removes or renames a shared API, merge current main into it and re-run the gates"
created = "2026-12-01"
paths = ["crates/**", ".github/workflows/ci.yml"]
tags = ["merge", "ci", "stacked-prs"]
source = "_bmad-output/implementation-artifacts/epic-24-retro-2026-12-01.md"
+++

What went wrong: #451 replaced bare .lock() on the engine mutexes with named lock scopes; #484 added tests that called .lock(). Each PR was green on its own base, #451's head did not contain #484, and main went red on every leg (E0599 on RegistryCell) for about 59 minutes until #494.
Do instead: for a stack or any PR that changes a type other code calls, merge current main into the head and re-run the required checks right before merging, or grep open and just-merged PRs for the old call.
Example: RegistryCell has no .lock(); engine.rs tests added after the branch point still called it.
