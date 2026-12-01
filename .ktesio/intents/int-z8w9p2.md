+++
id = "int-z8w9p2"
kind = "intent"
title = "Hekma — the Control Plane for Agent Workloads: FR-40: ACP backend support"
created = "2026-12-01"
tags = ["bmad", "status-in-progress", "part"]
source = "_bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md@FR-40: ACP backend support/#35073703"
+++

Part of: Hekma — the Control Plane for Agent Workloads

Acceptance checks:
ac112: FR-40: ACP backend support — Any agent that speaks the Agent Client Protocol (ACP) v1 can be registered, started and supervised as a Hekma backend via the builtin acp kind. Core controls — start, stop, pause, resume, send, stop escal... (line 392)
ac113: FR-40: Usage is acquired in tiers — engine-observed, then the stderr sentinel — and ACP context usage is surfaced but never billed. When no tier yields usage, the surfaces show an honest not-available marker naming the tiers attempte... (line 398)
ac114: FR-40: Client capabilities beyond the ACP baseline are not advertised; requests for them are refused with a surfaced diagnostic. (line 401)
ac115: FR-40: A detached start is refused (the protocol's pipes die with the spawner); the session resumes at the next start's handshake when the agent supports it. (line 403)

Status: review
Full text: _bmad-output/planning-artifacts/prds/prd-ktesio-2026-07-02/prd.md (line 392)
