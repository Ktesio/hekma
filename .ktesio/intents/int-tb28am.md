+++
id = "int-tb28am"
kind = "intent"
title = "Deferred: A Restart Policy relaunch begins a new Run in today's code (a fresh run id and per-run total), so..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-19-2-the-wire-fence...~2#cf2264f9"
+++

source_spec: spec-19-2-the-wire-fence-block-breach-action.md (Design Notes: Restart Policy relaunch) summary: A Restart Policy relaunch begins a new Run in today's code (a fresh run id and per-run total), so a per-run block fence does not carry into it; a fenced agent that crashes and is relaunched gets a fresh per-run budget each relaunch, bounded only by the Restart Policy and any cumulative ceiling. Surfaced by a diagnostic at relaunch (note_relaunch_lifts_per_run_fence) and in docs/hosting.md. evidence: crates/hekma-engine/src/domain/supervisor/spawn.rs mints a fresh RunId on every (re)...

Deferred from: Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
