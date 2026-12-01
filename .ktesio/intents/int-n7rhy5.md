+++
id = "int-n7rhy5"
kind = "intent"
title = "Deferred: A held call's end is recorded as disconnect for any dropped connection (an orderly close and a re..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-4-wire-hold-rele...~2#0b893ad6"
+++

source_spec: spec-23-4-wire-hold-release-reroute-reject.md (Design Notes: what the proxy can see when a held call ends) summary: A held call's end is recorded as disconnect for any dropped connection (an orderly close and a reset are not told apart, so client-timeout is never written); process-exit (the owning process exiting with calls parked) and crash (a hard kill, closed at the next open) are not written as hold ends — the crash closure records outcome crash with no hold_end. evidence: metering/proxy/forward.rs (CloseGuard), store/calls_sqlite.rs (the crash closure). Trigger: Handoff ...

Deferred from: From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
