+++
id = "int-dwb08f"
kind = "intent"
title = "Deferred: A configured key replaces a Caller label on the same key, and if the configuration later drops th..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-9-bound-labels.m...~4#8e367312"
+++

source_spec: spec-21-9-bound-labels.md (Design Notes: the planners) summary: A configured key replaces a Caller label on the same key, and if the configuration later drops the key, the Caller's value does not come back (the Caller row was replaced, not shadowed). The same holds for a verb label set over a Caller key and then removed. Bound wins by design; the Caller can set the label again where its surface allows. evidence: domain/runs/labels.rs (plan_config_sync, plan_label_change). Trigger: an operator or Host report of a lost Caller label, or story 23.1 if identity-header labels need to...

Deferred from: Deferred from: implementation of spec-21-9-bound-labels (2026-11-03)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
