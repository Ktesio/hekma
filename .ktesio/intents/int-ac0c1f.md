+++
id = "int-ac0c1f"
kind = "intent"
title = "Deferred: Every committed bound-label change (verb, config write, relaunch, adoption) calls domain::runs::p..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-9-bound-labels.m...#956fd4c4"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: the Policy hook) summary: Every committed bound-label change (verb, config write, relaunch, adoption) calls domain::runs::policy::labels_changed inside the same writer job, but the hook returns no changes: Policies do not exist yet. A Run created with configuration labels does not call it (creation is not a label change), so Policy resolution at creation is 21.3's own step. evidence: domain/runs/policy.rs (no-op body; under test it notes each call on the returned RunChanges, which pins every path), domain/runs/ops.rs (write_labels). Trig...

Deferred from: Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
