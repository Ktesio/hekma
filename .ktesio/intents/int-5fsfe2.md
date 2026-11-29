+++
id = "int-5fsfe2"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-48: Adapter gallery"
created = "2026-11-29"
supersedes = ["int-eb4p74"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: The gallery opens with ten seed entries — Copilot CLI, Hermes, OpenCode, Claude Code, Codex, Gemini CLI, goose, Crush, Aider, Cursor CLI — each a validated manifest or an honestly named gap. (line 525)
ac2: The honesty table uses the Capability Declaration vocabulary (guaranteed / best-effort / unsupported) with an explicit absence token where a capability or its metering is untested — never a fabricated pass or an implied zero (AI-18). (line 527)
ac3: Every gallery manifest is validated in CI by `hekma-conformance`; a manifest that fails, or an entry claiming more than its validation proves, fails the build. (line 530)
ac4: Where no metering tier yields usage, the entry shows the honest not-available marker naming the tier (the FR-40 precedent), never a blank. (line 532)
ac5: Public gallery pages carry no planning-provenance wording (epic/story/proposal references) — enforced by the `check_docs` gate. (line 534)
ac6: Additions respect SM-C1: an entry ships only when its controls behave uniformly; breadth is not the metric. (line 536)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
