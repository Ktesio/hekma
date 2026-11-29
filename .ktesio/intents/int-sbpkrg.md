+++
id = "int-sbpkrg"
kind = "intent"
title = "Story 20.3: The adapter gallery (FR-48)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 20: Adoptability.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: Ten seed entries — Copilot CLI, Hermes, OpenCode, Claude Code, Codex, Gemini CLI, goose, Crush, Aider, Cursor CLI — each a validated manifest or an honestly named gap, under `docs/adapters/`. (line 1372)
ac2: The honesty table per entry, in the Capability Declaration vocabulary (guaranteed / best-effort / unsupported) with explicit absence tokens — never a fabricated pass or implied zero (AI-18); tables carry upstream stability status and the re-validation duty (the docs/agents.md discipline, generalized). (line 1374)
ac3: A CI validation lane runs `hekma-conformance` over every gallery manifest against bundled fake/shim execs (the `hermes_shim` precedent) — CI never launches real agents; a failing manifest, or an entry claiming more than its validation proves, fails the build. (line 1378)
ac4: Metering honesty: where no tier yields usage, the entry shows the not-available marker naming the tier (the FR-40 precedent), never a blank. (line 1381)
ac5: Public pages carry no planning-provenance wording — enforced by the `check_docs` gate; the authoring guide cites `docs/adapter-contract.md` (the conformance crate has no README). (line 1383)
ac6: Additions respect SM-C1: an entry ships only when its controls behave uniformly. (line 1385)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1371)
