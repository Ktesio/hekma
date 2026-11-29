+++
id = "int-bgma5a"
kind = "intent"
title = "Deferred: Per-instance collector endpoints / tenant headers are deferred"
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: sprint-change-proposal-2...~10#0fe57eae"
+++

source_spec: sprint-change-proposal-2026-10-23-adoptability.md §4.6 (per-agent collector routing) summary: Per-instance collector endpoints / tenant headers are deferred; v1 exports one fleet-wide stream to one configured endpoint. evidence: AD-21's config surface (one --otlp-endpoint). Trigger: a multi-tenant Host needs per-agent routing.

Deferred from: Deferred from: sprint-change-proposal-2026-10-23-adoptability (correct-course, Batch, 2026-10-23)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
