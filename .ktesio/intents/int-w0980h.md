+++
id = "int-w0980h"
kind = "intent"
title = "Deferred: Every committed bound-label change (verb, config write, relaunch, adoption) calls domain::runs::p..."
created = "2026-12-02"
supersedes = ["int-ac0c1f"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Every committed bound-label change (verb,... 98ab3c0f#3c948b1c"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: the Policy hook) summary: Every committed bound-label change (verb, config write, relaunch, adoption) calls domain::runs::policy::labels_changed inside the same writer job, but the hook returns no changes: Policies do not exist yet. A Run created with configuration labels does not call it (creation is not a label change), so Policy resolution at creation is 21.3's own step. evidence: domain/runs/policy.rs (no-op body; under test it notes each call on the returned RunChanges, which pins every path), domain/runs/ops.rs (write_labels). Trigger: story 21.3 — fill the hook with the Run's Policy re-resolution and resolve Policies at Run creation.

Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
