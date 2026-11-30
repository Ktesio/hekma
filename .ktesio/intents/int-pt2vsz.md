+++
id = "int-pt2vsz"
kind = "intent"
title = "Deferred: Per-call records do not carry a scented field, and the Host read surface cannot filter unscented ..."
created = "2026-11-30"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-3-scent-check-mo...~2#f395e445"
+++

source_spec: spec-22-3-scent-check-modes.md (Design Notes: what 22-3 does not do) summary: Per-call records do not carry a scented field, and the Host read surface cannot filter unscented calls (only disposition=enforce refusals). evidence: domain/calls.rs (no column); the unscented flag rides only to the close job. Trigger: a Host asking to list unscented served calls (a calls-store field).

Deferred from: From spec-22-3 (Scent-Check Modes) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
