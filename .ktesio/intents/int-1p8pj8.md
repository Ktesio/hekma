+++
id = "int-1p8pj8"
kind = "intent"
title = "Detached continuation: run persistence, honest logs between commands, paused-stray handling, supervision in..."
created = "2026-11-29"
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-15-2-detached-continuation.md#2de0cf6f"
+++

Problem: A detached instance is not really CONTINUED across commands: every hekma command re-adopts it and mints a fresh Run — so per-run budgets/usage reset to 0 (Fibery 206) and an already-breached budget RE-FIRES on every command (duplicate breaches.log records + repeated actions; Fibery 205). Between commands, agent logs --follow shows nothing new (the attributed log is only written by a live engine's tailer; Fibery 207). A detached child paused then released stays SIGSTOPped and unsupervised forever (Fibery 178). And Fleet surfaces cannot show whether an instance is detached or sessi...

Acceptance checks:
ac1: Given a detached instance breached in Run R and N subsequent commands, then breaches.log holds exactly ONE event per breached scope for R (no re-fire) and the action fired once.
ac2: Given stop+start of that instance, then a fresh Run mints and the latch resets (unchanged restart semantics, still pinned by the control-leg test).
ac3: Given a detached instance that metered usage in a prior command, when show runs in a later command, then per-run totals reflect the continued Run (non-zero), cumulative unchanged.
ac4: Given a pre-v9 state DB, when adopted, then run_id mints with a one-time note (back-compat).
ac5: Given a detached instance writing output between commands, when logs --follow runs in a new command, then new raw lines appear with the un-attributed qualifier surfaced once.
ac6: Given pause on a detached instance then command exit, then the child is SIGCONTed before release with a note; given an engine death mid-pause, then adoption keeps it paused with the stranded note.
ac7: Given list/show on detached, session-bound, and stopped instances, then the indicator distinguishes them and stopped never implies supervised.
ac8: Full gates green: fmt, clippy -D warnings, workspace tests, check_docs; frozen JSON surfaces re-pinned.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-15-2-detached-continuation.md
