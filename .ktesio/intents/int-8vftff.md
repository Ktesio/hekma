+++
id = "int-8vftff"
kind = "intent"
title = "Deferred: The lifecycle-command overrun kill is SINGLE-PID"
created = "2026-12-02"
supersedes = ["int-nbcmmf"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The lifecycle-command overrun kill is SIN... b8b3e040#939bbda9"
+++

source_spec: spec-18-4-cooperative-pause-drain.md (review round 1, 2026-10-24 — item D2) summary: The lifecycle-command overrun kill is SINGLE-PID — run_bounded_command kills the direct child only (kill_and_reap_bounded → std::process::Child::kill, plus the KillOnDrop fire-and-forget guard), NOT the child's process group / job object (the STOP ladder's escalation is group-based; this seam is not). A pause command that spawns its own children and then overruns its cap leaves those GRANDCHILDREN orphaned and running after the kill — the engine reports the overrun honestly (with the bounded-reap note when even the direct child would not confirm), but the collateral processes are the adapter's to manage. A process-group/job-object lifecycle for spawned commands needs a backend-trait seam (spawn-into-group + group-kill across Linux/macOS/Windows job objects) — an adapter-api/backend shape change, not a review patch. evidence: crates/hekma-engine/src/domain/supervisor/drain.rs (run_bounded_command — plain Command::spawn, kill_and_reap_bounded, KillOnDrop; no process_group/job-object plumbing, contrast the stop ladder's group-based escalation); the B7 TERM-immune drill (sh -c "trap '' TERM; sleep 60") pins the direct-child kill only. Trigger: an adapter's pause command reports orphaned grandchildren after a cap kill (or a review of a future command-spawning surface asks for group semantics).

Deferred from: review round 1 of spec-18-4 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
