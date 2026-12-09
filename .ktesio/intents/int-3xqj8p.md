+++
id = "int-3xqj8p"
kind = "intent"
title = "Deferred: activity is recorded when a call closes, so a child whose one call runs longer than the idle and ..."
created = "2026-12-09"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A call still in flight does not keep its ... 3a01c539#6069e61c"
+++

A call still in flight does not keep its parent from the sweep. source_spec: intent int-0m56ax (found on the way) summary: activity is recorded when a call closes, so a child whose one call runs longer than the idle and silent windows together (75 minutes by default), with nothing else beneath, does not keep its parent; the parent's end then ends the child. A Run's own sweep already reads activity this way. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (runs_kept_from_below reads last_activity_at and lease_expires_at, not open_calls). Trigger: calls that can run longer than an hour.

Deferred from: Children end with any parent (int-0m56ax, 2026-12-08)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at cc2c77482249
