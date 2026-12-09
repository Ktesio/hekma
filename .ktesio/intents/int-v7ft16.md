+++
id = "int-v7ft16"
kind = "intent"
title = "Deferred: close, stop and drain now end the Runs beneath the ones matched, but the dry run, the confirmatio..."
created = "2026-12-09"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@run close --dry-run and its confirmation ... 48287053#f19bb735"
+++

run close --dry-run and its confirmation do not list the Runs beneath. source_spec: intent int-0m56ax (assumption asm-d0dd3z) summary: close, stop and drain now end the Runs beneath the ones matched, but the dry run, the confirmation, the command output and the Control API answers name only the matched Runs. evidence: crates/hekma/src/cli/lifecycle.rs (plan_close), crates/hekma-host/src/control/routes.rs (set_act, runs_close). docs/commands.md says so. Trigger: an Operator surprised by what a close ended.

Deferred from: Children end with any parent (int-0m56ax, 2026-12-08)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at cc2c77482249
