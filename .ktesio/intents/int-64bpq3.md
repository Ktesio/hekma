+++
id = "int-64bpq3"
kind = "intent"
title = "Selectors on every verb and hekma budget"
created = "2026-12-08"
links = ["depends_on:int-59s1vq", "depends_on:int-m9pfx5"]
supersedes = ["int-78rwws", "int-kyne7e"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md#76f4c422.43a14895"
+++

Problem: FR-50's acting half does not exist. Every lifecycle verb still addresses one Agent Instance by name; the only Selector fan-out is hekma label's, and it is CLI-local — the Control API has no Selector resolution, no set token (the 21-9 deferral, Fibery 608), so a Host cannot act on a set at all. There is no hekma budget: an Operator reads limits through per-instance config, and a limit set on a *Run* exists only where 21-2 put it (child Runs at open). The within-Run latch re-arm and the live un-fence exist only for the Policy trigger (21-3); raising a ceiling through any other path...

Split into 2 parts with 15 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-21-6-selectors-and-hekma-budget.md at 7c0a48bf3af5
