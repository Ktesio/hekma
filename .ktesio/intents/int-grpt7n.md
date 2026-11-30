+++
id = "int-grpt7n"
kind = "intent"
title = "Deferred: No per-binding switch for the intake"
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-3-inbound-otlp-a...~2#bbf7aead"
+++

source_spec: spec-23-3-inbound-otlp-and-observed-runs.md (Design Notes: deferrals) summary: No per-binding switch for the intake; the announce credential is the switch (no credential, no intake). evidence: crates/hekma-host/src/control/auth.rs (the OtlpIntake cell). Trigger: an Operator asks for one.

Deferred from: From spec-23-3 (inbound OTLP and observed Runs) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
