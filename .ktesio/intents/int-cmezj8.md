+++
id = "int-cmezj8"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-48: Adapter gallery"
created = "2026-12-02"
supersedes = ["int-m8byjh"]
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-48: Adapter gallery/#b7bcd97f"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac154: FR-48: Adapter gallery — The docs ship an adapter gallery: a curated page of Agents that run under Hekma, each entry backed by a manifest validated against the conformance kit in CI, with a per-capability honesty table.
ac155: FR-48: The gallery opens with ten seed entries — Copilot CLI, Hermes, OpenCode, Claude Code, Codex, Gemini CLI, goose, Crush, Aider, Cursor CLI — each a validated manifest or an honestly named gap. (line 525)
ac156: FR-48: The honesty table uses the Capability Declaration vocabulary (guaranteed / best-effort / unsupported) with an explicit absence token where a capability or its metering is untested — never a fabricated pass or an implied zero (AI-18). (line 527)
ac157: FR-48: Every gallery manifest is validated in CI by hekma-conformance; a manifest that fails, or an entry claiming more than its validation proves, fails the build. (line 530)
ac158: FR-48: Where no metering tier yields usage, the entry shows the honest not-available marker naming the tier (the FR-40 precedent), never a blank. (line 532)
ac159: FR-48: Public gallery pages carry no planning-provenance wording (epic/story/proposal references) — enforced by the check_docs gate. (line 534)
ac160: FR-48: Additions respect SM-C1: an entry ships only when its controls behave uniformly; breadth is not the metric. (line 536)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 521)
