+++
id = "int-rykpjv"
kind = "intent"
title = "11-5 Cross-platform & CI batch — Windows parity, _live un-gating, earlier matrix, docs probe, coverage"
created = "2026-11-29"
tags = ["bmad", "type-chore", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-11-5-cross-platform-and-ci-batch.md#e86eebf5"
+++

Problem: Six retro items (AI-29/35/38/37/54/71 + epic-7-retro-item-2, plus two 11-1 defers) record cross-platform and CI gaps: survival tests silently skip on Windows, five _live tests run only on Linux, the 3-OS matrix never runs before a PR is opened, the per-commit CI policy is practice-not-document, nothing notices when docs.ktesio.dev stops serving pages (it silently died for two weeks in August), and the coverage-gate item is stale (main is already ≥95%).

Acceptance checks:
ac1: Given a feature-branch push with no PR, when CI triggers, then the full job set including the 3-OS test matrix and coverage runs (verified by the workflow file's triggers + a dry-run dispatch where possible)
ac2: Given the docs site loses a page, when the probe next runs, then the workflow fails naming that page (structure verified; live-fire depends on the site's current state)
ac3: Given the 5 formerly Linux-only _live tests, when the suite runs on macOS and Windows legs, then they run and pass via the readiness handshake
ac4: Given Windows CI, when the new Windows-positive adoption tests run, then they assert the kill-on-close reconcile semantics and pass
ac5: Given the merged coverage number measured on this branch, when AI-71 is closed, then the entry records the real figure ≥95
ac6: Given the full battery, when run at story end, then all green

Status: done
Full text: _bmad-output/implementation-artifacts/spec-11-5-cross-platform-and-ci-batch.md
