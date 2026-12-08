+++
id = "int-752dsb"
kind = "intent"
title = "Deferred: A Restart Policy relaunch begins a new Run in today's code (a fresh run id and per-run total), so..."
created = "2026-12-08"
supersedes = ["int-58gebz"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A Restart Policy relaunch begins a new Ru... d417ecce#b8115caa"
+++

source_spec: spec-19-2-the-wire-fence-block-breach-action.md (Design Notes: Restart Policy relaunch) summary: A Restart Policy relaunch begins a new Run in today's code (a fresh run id and per-run total), so a per-run block fence does not carry into it; a fenced agent that crashes and is relaunched gets a fresh per-run budget each relaunch, bounded only by the Restart Policy and any cumulative ceiling. Surfaced by a diagnostic at relaunch (note_relaunch_lifts_per_run_fence) and in docs/hosting.md. evidence: crates/hekma-engine/src/domain/supervisor/spawn.rs mints a fresh RunId on every (re)spawn; the spine's Run (AD-25) spans Restart Policy relaunches. Trigger: story 21.2 (the AD-25 Run that spans relaunches) — carry the per-run fence reasons across a relaunch in the same change. resolved: story 21-2 (spec-21-2-runs-as-first-class-entities.md: a relaunch keeps the Run, so the per-run latch and fence carry; the relaunch diagnostic is removed) 2026-11-02

Deferred from: implementation of spec-19-2-the-wire-fence-block-breach-action (2026-10-30)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
