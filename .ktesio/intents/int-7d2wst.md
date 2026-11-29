+++
id = "int-7d2wst"
kind = "intent"
title = "Deferred: The config-write re-arm runs on every budget.*/cost.rate.* write, so a budget.breach_action chang..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-6-selectors-and-...~6#b9799bd8"
+++

source_spec: spec-21-6-selectors-and-hekma-budget.md (Design Notes: the config-write trigger) summary: The config-write re-arm runs on every budget.*/cost.rate.* write, so a budget.breach_action change re-fires an already-latched breach under the new action at the write (the latch is keyed by action) instead of at the next usage event, and it re-resolves only the instance's process-owning Run — a child priced at a stored instance-sourced Rate stays one read behind until its next re-resolution (the 21-3 round-4 item 6, unchanged). evidence: domain/registry_limits.rs (rearm_after_config_wri...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
