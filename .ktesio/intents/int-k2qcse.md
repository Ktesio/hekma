+++
id = "int-k2qcse"
kind = "intent"
title = "23: Attach and Wire Control"
created = "2026-11-29"
links = ["depends_on:int-j89rmr", "depends_on:int-p1tb4z", "depends_on:int-ek82xf", "depends_on:int-egs19s"]
supersedes = ["int-6enbbg"]
tags = ["bmad", "epic", "status-open"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: **(2026-10-30 — opened via correct-course.)** Framework flows and plain clients become Runs with little or no integration, and Hekma can hold, reroute or reject a Run's calls without touching its process. Realizes FR-51, FR-52, FR-56 and part of FR-43.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (19 checks across 4 stories).

Stories:
- int-j89rmr: Story 23.1: The shared Metering Proxy (FR-51, AD-26)
- int-p1tb4z: Story 23.2: Self-announce, run identities and Leases (FR-52)
- int-ek82xf: Story 23.3: Inbound OTLP and `observed` Runs (AD-28)
- int-egs19s: Story 23.4: Wire hold, release, reroute and reject (FR-56, FR-43, FR-7)

Status: backlog
Full text: _bmad-output/planning-artifacts/epics.md (line 1570)
