+++
id = "int-qsrn64"
kind = "intent"
title = "Deferred: A host killed MID-PROBE-WAIT (crash, kill -9) leaves the instance row starting with a possibly-or..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-18-1-readiness-prob...~2#db14884f"
+++

source_spec: spec-18-1-readiness-probes.md (review round 1, 2026-10-24) summary: A host killed MID-PROBE-WAIT (crash, kill -9) leaves the instance row starting with a possibly-orphaned process: the readiness-timeout failure never lands (the start path died holding the lock), and the open-time reconcile does not classify a starting row whose process is still alive as probe-failed — the next command adopts the surviving process and proceeds as if no gate had been declared. Honest classification needs a starting-row + live-process + declared-probe arm in the open/reconcile path (or a persist...

Deferred from: Deferred from: review round 1 of spec-18-1 (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
