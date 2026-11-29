+++
id = "int-kj88sr"
kind = "intent"
title = "22: Run Identity and Key Custody"
created = "2026-11-29"
links = ["depends_on:int-vnenxz", "depends_on:int-dqkp7b", "depends_on:int-25b4gs", "depends_on:int-nnnh1a", "depends_on:int-yncbfd"]
supersedes = ["int-4qpvbs"]
tags = ["bmad", "epic", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-10-30 — opened via correct-course.)** One credential ends the bypass, makes listing accurate in attach mode and carries the run binding. The Run Key is the provider API key the agent holds (Islam's ruling). Realizes FR-53 and FR-54 and part of FR-51. Security-relevant: key custody needs the security review the PRD names before it is documented as supported.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (16 checks across 5 stories).

Stories:
- int-vnenxz: Story 22.1: Run Keys — minting, hashing, refresh and revocation (FR-53, AD-22)
- int-dqkp7b: Story 22.2: The Run Key in the API-key slot — key custody by default (FR-53, AD-22)
- int-25b4gs: Story 22.3: Scent-Check Modes (FR-53)
- int-nnnh1a: Story 22.4: Bypass detection in the Shim (FR-54, AD-23)
- int-yncbfd: Story 22.5: An authenticated proxy beyond loopback (FR-51, AD-20, AD-26)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1523)
