+++
id = "int-q8mvaz"
kind = "intent"
title = "13.1: Close the memory.dir strip gap on the invocation-override path (epic-5 retro A1)"
created = "2026-11-29"
tags = ["bmad", "story", "status-done"]
source = "_bmad-output/planning-artifacts/epics.md@Story 13.1: Close the memory.dir strip gap on the invocat...#83919261"
+++

The operator-spoofed memory.dir strip (start_inner's 2b-memory-spoof block) covers the local effective-config path only; when invocation overrides exist (engine-observed instance), the re-fold can resurrect a hand-set memory.dir into apply_config_mapping, delivering through a declared mapping (hermes → HERMES_HOME) with no DC-10 notice. Fix: make delivery refusal uniform across both config paths (strip or refuse identically), surface the degradation honestly, pin the strip with tests at BOTH layers (none exists today), and correct the stale docs claim. Resolution (2026-09-19): the DELIVER...

Part of: Epic 13: Engine Correctness & the Supervisor Module Boundary

Acceptance checks:
ac1: The operator-spoofed memory.dir strip (start_inner's 2b-memory-spoof block) covers the local effective-config path only; when invocation overrides exist (engine-observed instance), the re-fold can resurrect a hand-set memory.dir into app... (line 1060)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1059)
