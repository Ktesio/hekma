+++
id = "dec-jtjm8f"
kind = "decision"
title = "telemetry docs: no reconciled series exported yet"
created = "2026-12-01"
paths = ["docs/telemetry.md"]
tags = ["docs-port-findings", "unattended"]
+++

Ruling (docs): telemetry.md no longer implies `reconciled` series are exported.

Finding: the exporter emits only `estimated` series (payload tests show the label machinery supports `reconciled`, but nothing feeds it); an open deferred item tracks wiring a reconciled point. Decision: say so plainly in docs/telemetry.md, keep the structural rule (a reconciled figure will be its own series). Not building the exporter producer here: out of scope for a docs/code agreement pass and a design choice (when to emit, per Run vs per instance, cardinality) for Islam.
