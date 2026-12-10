+++
id = "int-j4dthq"
kind = "intent"
title = "Deferred: hekma agent resume --dry-run reports would-resume for a Run whose agent is running"
created = "2026-12-10"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A --dry-run resume of a running agent doe... 1d00b917#945edb0f"
+++

A --dry-run resume of a running agent does not predict the refusal. source_spec: docs-port findings item 28 (found on the way) summary: hekma agent resume --dry-run reports would-resume for a Run whose agent is running; the transition gate's refusal (and its parked-calls sentence) surfaces only in the act, as the dry run's own comment says of the instance verb's refusals. evidence: crates/hekma/src/cli/lifecycle.rs (plan_one plans only the Run-level refusals). Trigger: an operator surprised by the refusal after a clean dry run.

Deferred from: From the docs-port findings, item 28 (resume refusal; intent int-j3vt2e superseding int-f2yxaq, 2026-12-09)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 46b1cb314225
