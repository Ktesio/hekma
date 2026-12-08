+++
id = "int-gaty87"
kind = "intent"
title = "Deferred: The Caller guard (labels::check_caller_labels) has one caller today, the child open, where it is ..."
created = "2026-12-08"
supersedes = ["int-rqzc6q"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The Caller guard (labels::check_caller_la... 21f35d03#749f3e22"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: Caller guard) summary: The Caller guard (labels::check_caller_labels) has one caller today, the child open, where it is vacuous for a fresh Run; the store's Caller upsert (RunRecords::replace_labels with LabelSource::Caller, which never replaces a bound row at the SQL level) has no production caller yet. evidence: domain/runs/ops.rs (open_child), store/runs_sqlite.rs (replace_labels, #[cfg_attr(not(test), allow(dead_code))] on the port method). Trigger: stories 22.1/23.1 (announce and identity-header Caller labels) — route every Caller-label write through both. partly-absorbed: story 22-1 (2026-11-12) — a Run-Key child open routes its Caller labels through check_caller_labels (domain/runs/keys.rs::open_child_as → ops::open_child). There is still no Caller label update after creation, so the Caller upsert's first caller stays with 23.1/23.2. Re-pointed trigger: stories 23.1/23.2 (identity-header and announce Caller labels). resolved: story 23-2 (a re-announce of an open identity upserts its Caller labels through check_caller_labels and replace_labels(LabelSource::Caller) — domain/runs/announce.rs::renew; the port method's dead-code allow stays only on its doc) 2026-11-13

Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
