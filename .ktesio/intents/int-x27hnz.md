+++
id = "int-x27hnz"
kind = "intent"
title = "Deferred: A failed provider-host resolution keeps the last good addresses silently"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-4-bypass-detecti...~3#f9fbae68"
+++

source_spec: spec-22-4-bypass-detection-in-the-shim.md (T1: resolution failures) summary: A failed provider-host resolution keeps the last good addresses silently; the spec's one rate-limited diagnostic is not emitted. A host never resolved is listed with no addresses and never matches. evidence: crates/hekma-engine/src/domain/bypass.rs (HostResolver). Trigger: an Operator unable to tell why a host is never reported.

Deferred from: From spec-22-4 (bypass detection in the Shim) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
