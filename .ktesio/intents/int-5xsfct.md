+++
id = "int-5xsfct"
kind = "intent"
title = "1: Run and Control Any Agent Through One Lifecycle"
created = "2026-11-29"
links = ["depends_on:int-pjbkam", "depends_on:int-empgg2", "depends_on:int-t40rkd", "depends_on:int-tgzx00", "depends_on:int-wa2rpq", "depends_on:int-4bdnvt", "depends_on:int-yss68g"]
supersedes = ["int-b5dzvz"]
tags = ["bmad", "epic", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: An Operator can register a manifest-described agent, drive it through one lifecycle (start/pause/resume/stop), watch the Fleet, and trust crash handling and persistence — on Linux, macOS, and Windows. Includes the brownfield foundation (5-crate workspace, SQLite, tokio, CI boundary gates) introduced only as each story needs it.

Its stories are child intents this one depends on, with their acceptance checks held verbatim (13 checks across 7 stories).

Stories:
- int-pjbkam: Story 1.1: Restructure into the five-crate workspace without breaking the shipping CLI
- int-empgg2: Story 1.2: Register and remove Agent Instances with isolated Agent Homes
- int-t40rkd: Story 1.3: Bring any simple agent via a manifest adapter
- int-tgzx00: Story 1.4: Start and stop any registered agent identically on all three OSes
- int-wa2rpq: Story 1.5: Pause and resume with honest, per-OS semantics
- int-4bdnvt: Story 1.6: Survive agent crashes: detection, restart policy, and orphan adoption
- int-yss68g: Story 1.7: See the whole Fleet and trust it across reboots

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 290)
