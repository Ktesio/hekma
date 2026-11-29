+++
id = "int-gsn7cv"
kind = "intent"
title = "Story 13.1: Close the memory.dir strip gap on the invocation-override path (epic-5 retro A1)"
created = "2026-11-29"
tags = ["bmad", "story", "epics-split", "status-done"]
ref = "_bmad-output/planning-artifacts/epics.md"
+++

Description: the acceptance checks below are the story as epics.md writes it.

Part of Epic 13: Engine Correctness & the Supervisor Module Boundary.

Acceptance checks (verbatim from epics.md; line numbers are the file's):
ac1: The operator-spoofed `memory.dir` strip (`start_inner`'s 2b-memory-spoof block) covers the local effective-config path only; when invocation overrides exist (engine-observed instance), the re-fold can resurrect a hand-set `memory.dir` into `apply_config_mapping`, delivering through a declared mapping (hermes → `HERMES_HOME`) with no DC-10 notice. Fix: make delivery refusal uniform across both config paths (strip or refuse identically), surface the degradation honestly, pin the strip with tests at BOTH layers (none exists today), and correct the stale docs claim. **Resolution (2026-09-19):** the DELIVERY defect was already closed by story 11-3 (`bee7d48`) — the override-branch strip exists (`supervisor.rs:1191-1205`, comment "(2b-memory-spoof, the override branch — story 11-3, A1)") and its engine-observed pin (`tests/observed_metering.rs:826`) mutation-verifies; the retro's "no test pins any layer" was half-stale. 13-1's remaining truth: the LOCAL-path strip (5-1's E4) shipped with no pin — landed here (`tests/memory.rs::a_hand_set_memory_dir_never_reaches_a_plain_start_surfaces`, mutation-verified, positive-controlled). Tracker + retro item reconciled closed. (line 1060)

Status: done
Full text: _bmad-output/planning-artifacts/epics.md (line 1059)
