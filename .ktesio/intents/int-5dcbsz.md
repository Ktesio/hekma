+++
id = "int-5dcbsz"
kind = "intent"
title = "Deferred: The disposition event is a Run event (disposition-changed, the cause naming the reason and actor)..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-4-wire-hold-rele...~7#a4f84f7b"
+++

source_spec: spec-23-4-wire-hold-release-reroute-reject.md (Tasks: the disposition event) summary: The disposition event is a Run event (disposition-changed, the cause naming the reason and actor), not a separate EngineEvent::Disposition family; no wake notification from the writer — parked calls re-read the snapshot every 250 ms. evidence: domain/runs/mod.rs (RunEventKind::DispositionChanged), metering/proxy/hold.rs (RECHECK). Trigger: a consumer needing the held count on the event.

Deferred from: From spec-23-4 (wire hold, release, reroute and reject) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
