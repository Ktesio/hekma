+++
id = "int-4hm86v"
kind = "intent"
title = "11-7 Orchestration & review process batch — pins, patterns, tracker closure"
created = "2026-11-29"
tags = ["bmad", "type-chore", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-11-7-orchestration-and-review-process.md#4bca7ca0"
+++

Problem: Six retro items (AI-17/19/55/56/57/58 + epic-6-retro-item-9) record process debts: test_automation's semver pins are file-wide substrings that could pass via the wrong site, the two-pass review default doesn't cover release-surface changes, three proven working patterns (resumable-subagent recovery, draft-then-ratify architect decisions) were never written down, a stale sprint-status sync target no longer exists, and the four #168-ratified carry-forward verdicts were never mirrored into the tracker.

Acceptance checks:
ac1: Given ci.yml's semver job loses its baseline-pinned check-release step, when test_automation runs, then it fails naming the scoped pin (simulated by inspection of the slice boundaries; no ci.yml edit needed to prove the scoping)
ac2: Given the tracker, when a reader opens AI-63/65/66/69 or the carry-forward entry, then each records its #168-ratified disposition and none carries stale open framing
ac3: Given AGENTS.md, when loaded, then AI-55/57/58 are present as Engineering patterns
ac4: Given the gates, when run, then test_automation + check_docs green with the battery unchanged

Status: done
Full text: _bmad-output/implementation-artifacts/spec-11-7-orchestration-and-review-process.md
