+++
id = "int-bgkx2v"
kind = "intent"
title = "Wire hold, release, reroute and reject"
created = "2026-12-02"
links = ["depends_on:int-s0nfc1", "depends_on:int-a2aj1g"]
supersedes = ["int-mdec0g"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-4-wire-hold-release-reroute-reject.md#1eba089a"
+++

Problem: The shared Metering Proxy (23-1) fenced calls but cannot steer them. The snapshot's Disposition carries only block bits, so a pause or stop Breach Action on a wire or announced Run still falls back to warn with a depth-fallback Anomaly, pause/resume/stop/drain on a child Run or a wire Run are refused (verb-unavailable, naming the depth), the hold/release/reroute/reject row of the verb table is available: false everywhere, and those verbs take no Selector. An Operator cannot pause a wire Run at all — not while a framework flow runs away, not to drain one, not to move it onto a che...

Split into 2 parts with 18 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-4-wire-hold-release-reroute-reject.md
