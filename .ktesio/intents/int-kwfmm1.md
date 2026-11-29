+++
id = "int-kwfmm1"
kind = "intent"
title = "Deferred: The Caller guard (labels::check_caller_labels) has one caller today, the child open, where it is ..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-9-bound-labels.m...~3#dd05b646"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: Caller guard) summary: The Caller guard (labels::check_caller_labels) has one caller today, the child open, where it is vacuous for a fresh Run; the store's Caller upsert (RunRecords::replace_labels with LabelSource::Caller, which never replaces a bound row at the SQL level) has no production caller yet. evidence: domain/runs/ops.rs (open_child), store/runs_sqlite.rs (replace_labels, #[cfg_attr(not(test), allow(dead_code))] on the port method). Trigger: stories 22.1/23.1 (announce and identity-header Caller labels) — route every Caller...

Deferred from: Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
