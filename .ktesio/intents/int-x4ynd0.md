+++
id = "int-x4ynd0"
kind = "intent"
title = "Agents in CI — the GitHub Actions recipe and dogfood lane"
created = "2026-11-29"
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-20-2-agents-in-ci.md#ac616c36"
+++

Problem: Teams letting review bots loose in CI have no recipe for bounding what an agent can burn — FR-47 (Epic 20) calls for a documented GitHub Actions recipe (budget-capped agent, wall-clock bounded, usage into $GITHUB_STEP_SUMMARY, exit-code honesty) exercised by a dogfood lane in this repository's own CI, not merely documented.

Acceptance checks:
ac1: Given the lane on a PR, both legs pass deterministically (no wall-clock sleeps; the breach leg proves the paused row + breach fields from show --json).
ac2: Given the rendered step summary, tokens/dollars appear with estimate_label; cached/dollars absent fields stay absent (never 0).
ac3: Given python3 scripts/check_docs.py + npm run --prefix docs build, both pass with the new page.
ac4: Given a reader copying the page into their workflow, every command exists on the frozen CLI surface (allowlist-verified fences) and the musl download is checksum-verified.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-20-2-agents-in-ci.md
