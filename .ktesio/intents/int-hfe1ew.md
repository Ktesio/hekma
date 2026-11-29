+++
id = "int-hfe1ew"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads — FR-40: ACP backend support"
created = "2026-11-29"
supersedes = ["int-n5sxqw"]
tags = ["bmad", "prd-split"]
ref = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md"
+++

Description: Part of the PRD "Hekma — the Control Plane for Agent Workloads".

Acceptance checks (verbatim from the PRD; line numbers are the PRD's):
ac1: Usage is acquired in tiers — engine-observed, then the stderr sentinel — and ACP context usage is surfaced but never billed. When no tier yields usage, the surfaces show an honest not-available marker naming the tiers attempted. Nothing is fabricated. (line 398)
ac2: Client capabilities beyond the ACP baseline are not advertised; requests for them are refused with a surfaced diagnostic. (line 401)
ac3: A detached start is refused (the protocol's pipes die with the spawner); the session resumes at the next start's handshake when the agent supports it. (line 403)

Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md
