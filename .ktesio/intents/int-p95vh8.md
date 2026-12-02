+++
id = "int-p95vh8"
kind = "intent"
title = "Deferred: The auto-started host's idle check counts starting/running/paused/stopping instances as live, so ..."
created = "2026-12-02"
supersedes = ["int-s6vr16"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The auto-started host's idle check counts... 437b4eca#70e39db8"
+++

source_spec: spec-21-4-one-data-path-owner.md (Design Notes: the auto-started host lifetime) summary: The auto-started host's idle check counts starting/running/paused/stopping instances as live, so a failed instance whose Restart Policy relaunch is still in its backoff does not hold the host: an idle window that elapses inside a crash-loop backoff (no command for 30 s) drains the host and the relaunch never runs. The row stays failed with its crash cause — honest, but the restart is lost. evidence: crates/hekma-host/src/lib.rs (autostart_idle_exit) reads Engine::list states only; the backoff plan lives in the reaper task (engine.rs spawn_reaper), which has no public "restart pending" read. Trigger: story 21-2 (Runs carry their status durably) — count a Run with a pending relaunch as live, or expose the reaper's pending plans.

Deferred from: implementation of spec-21-4-one-data-path-owner (2026-11-02)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
