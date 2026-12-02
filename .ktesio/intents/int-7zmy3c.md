+++
id = "int-7zmy3c"
kind = "intent"
title = "Deferred: A host killed MID-PROBE-WAIT (crash, kill -9) leaves the instance row starting with a possibly-or..."
created = "2026-12-02"
supersedes = ["int-qsrn64"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A host killed MID-PROBE-WAIT (crash, kill... bb318252#ae1731bc"
+++

source_spec: spec-18-1-readiness-probes.md (review round 1, 2026-10-24) summary: A host killed MID-PROBE-WAIT (crash, kill -9) leaves the instance row starting with a possibly-orphaned process: the readiness-timeout failure never lands (the start path died holding the lock), and the open-time reconcile does not classify a starting row whose process is still alive as probe-failed — the next command adopts the surviving process and proceeds as if no gate had been declared. Honest classification needs a starting-row + live-process + declared-probe arm in the open/reconcile path (or a persisted probe-start marker the reconciler can time out). evidence: crates/hekma-engine/src/domain/supervisor/spawn.rs — the transition to failed runs only in-process (the TimedOut arm); the adoption path (orphan/open reconcile) has no readiness arm. The detached-start story's terminal-state guarantee holds only same-lifetime. Trigger: a Host kills the service mid-start and reports the instance stuck starting (or a running agent that never passed its gate).

Deferred from: review round 1 of spec-18-1 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
