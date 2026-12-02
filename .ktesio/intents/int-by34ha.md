+++
id = "int-by34ha"
kind = "intent"
title = "Inbound OTLP and `observed` Runs"
created = "2026-12-02"
links = ["depends_on:int-pzmc05", "depends_on:int-qa7h77"]
supersedes = ["int-tfwwze"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-23-3-inbound-otlp-and-observed-runs.md#6fe01634"
+++

Problem: The observed Control Depth has no producer. ControlDepth::Observed, its verb × depth cells (list and usage from its telemetry, budgets and warn honored, every acting verb fails fast), the Glossary's strict ladder and the FR-19 amendment ("observed Runs carry only the usage their own telemetry reports, labeled estimated") all exist on paper — the 2026-10-30 reviews called the depth a GAP and the fix pass answered them with FR-51's inbound-OTLP bullet — but nothing in Hekma accepts telemetry from a client: a framework flow that only exports OTel cannot become a Run, FR-52's thir...

Split into 2 parts with 16 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-23-3-inbound-otlp-and-observed-runs.md
