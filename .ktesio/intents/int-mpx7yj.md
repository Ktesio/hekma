+++
id = "int-mpx7yj"
kind = "intent"
title = "Deferred: The hold-full and held-dropped Anomalies are not raised"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-4-wire-hold-rele...#9692127a"
+++

source_spec: spec-23-4-wire-hold-release-reroute-reject.md (Tasks: hold.rs; AC: hold-full) summary: The hold-full and held-dropped Anomalies are not raised; a full queue is a typed 503 and a counted refusal, and a dropped held call names its cause on the Run's last_hold_end and in its record. evidence: metering/proxy/forward.rs (the hold block). Trigger: the next proxy story, or an Operator report that a full queue went unnoticed.

Deferred from: From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
