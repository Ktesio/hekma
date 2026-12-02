+++
id = "int-8jzwes"
kind = "intent"
title = "Selectors on every verb and hekma budget"
created = "2026-12-02"
links = ["depends_on:int-mpc4v5", "depends_on:int-tawkpt"]
supersedes = ["int-w56cde"]
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md#674c381a"
+++

Problem: FR-50's acting half does not exist. Every lifecycle verb still addresses one Agent Instance by name; the only Selector fan-out is hekma label's, and it is CLI-local — the Control API has no Selector resolution, no set token (the 21-9 deferral, Fibery 608), so a Host cannot act on a set at all. There is no hekma budget: an Operator reads limits through per-instance config, and a limit set on a *Run* exists only where 21-2 put it (child Runs at open). The within-Run latch re-arm and the live un-fence exist only for the Policy trigger (21-3); raising a ceiling through any other path...

Split into 2 parts with 15 acceptance checks; each part is an intent this one depends on.

Status: review
Full text: _bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md
