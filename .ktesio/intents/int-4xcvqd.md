+++
id = "int-4xcvqd"
kind = "intent"
title = "Deferred: The LiteLLM and Portkey recipes in docs/gateways.md are examples: Hekma's half is tested against ..."
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-8-gateway-comple...#0ffbdf71"
+++

source_spec: spec-21-8-gateway-complement.md (Tasks 7, Ask First O4: the recipes) summary: The LiteLLM and Portkey recipes in docs/gateways.md are examples: Hekma's half is tested against the OpenAI-compatible fake upstream, but neither gateway runs in CI (no network), and every gateway-side fact (base URL form, port, key header, whether it reads custom headers for attribution) is marked "to verify against the gateway's docs". evidence: docs/gateways.md, the docs probe in scripts/test_automation.py. Trigger: a recorded manual pass against a real gateway (the docs/agents.md validation patter...

Deferred from: From spec-21-8 (gateway complement — identity headers and recipes) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
