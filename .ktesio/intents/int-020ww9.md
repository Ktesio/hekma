+++
id = "int-020ww9"
kind = "intent"
title = "Deferred: docs/commands.md, docs/runs.md and the CHANGELOG said only stop and drain name hekma run close"
created = "2026-12-12"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@After #556, the docs said only stop and d... 9f94633a#cb7dfb53"
+++

After #556, the docs said only stop and drain name hekma run close, gave the hold-family refusal only for a Run reached through its own Run Key, and said the lifecycle verbs act on any Run that owns no process. source_spec: docs-port findings item 33 (points 1, 2, 3 and 6, docs only; intent int-hczvr7) summary: docs/commands.md, docs/runs.md and the CHANGELOG said only stop and drain name hekma run close; docs/control-api.md, the commands run-id row, the runs verb table note and the CHANGELOG and RELEASE_NOTES headings gave the hold-family refusal only for a Run reached through its own Run Key; docs/metering-proxy.md "Seeing it" and three RELEASE_NOTES entries (with their CHANGELOG pairs) said the verbs act on any Run with no process; docs/commands.md, docs/runs.md and RELEASE_NOTES gave "a child Run" unqualified as a Run with a wire path; the RELEASE_NOTES Selectors entry still said a child's calls cannot be acted on yet. evidence: read against run_verb_target in crates/hekma-engine/src/domain/runs/verbs.rs (every branch past the ended-Run check ends naming hekma run close, while a resume refused under a Run above that holds it gets held_by_parent's refusal, which names that Run; only the keyed branch's "(a reject does not end the Run)" is particular to stop and drain), lifecycle_target and reaches_proxy_below in crates/hekma-engine/src/domain/runs/dispositions.rs, and open_child_run in crates/hekma-engine/src/domain/runs/ops.rs (a child takes its parent's wire_path), at main 82a992aa. resolved: the pages, the CHANGELOG and RELEASE_NOTES say what the binary does. 2026-12-12

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
