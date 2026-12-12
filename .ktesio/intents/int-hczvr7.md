+++
id = "int-hczvr7"
kind = "intent"
title = "Item 33: lifecycle-refusal docs name run close for all four verbs and say the verbs act on a Run with a wire path"
created = "2026-12-12"
paths = ["docs/commands.md", "docs/runs.md", "docs/control-api.md", "docs/metering-proxy.md", "docs/RELEASE_NOTES.md", "CHANGELOG.md"]
tags = ["docs"]
+++

Problem: after #556, Hekma's docs said only `stop` and `drain` name `hekma run close` in the lifecycle refusal, though every branch of `run_verb_target` names it; gave the hold-family refusal only for a Run reached through its own Run Key, though `lifecycle_target` reads `reaches_proxy_below`, so a keyless Run with a keyed Run beneath gets it too; still said in three passages that the lifecycle verbs act on any Run that owns no process; and gave "a child Run" unqualified as a Run with a wire path, though a child takes its parent's wire path and a child of a self-reported agent has none. Docs-port findings item 33, points 1, 2 (docs only), 3 and 6 (docs only).

Acceptance checks:
ac1: docs/commands.md, docs/runs.md and the CHANGELOG say each of the four lifecycle refusals names `hekma run close`, and only the "a reject does not end the Run" clause is particular to `stop` and `drain`.
ac2: docs/commands.md, docs/runs.md, docs/control-api.md (lifecycle route row and `verb-unavailable` row), and the CHANGELOG and RELEASE_NOTES headings give the hold-family refusal for a Run with no wire path whose calls, or those of a Run beneath it, reach the proxy through a Run Key.
ac3: docs/metering-proxy.md "Seeing it" and the RELEASE_NOTES (and matching CHANGELOG) entries say the lifecycle verbs act on the calls of a Run with a wire path and no process, not of any Run that owns no process.
ac4: docs/commands.md, docs/runs.md and RELEASE_NOTES qualify "a child Run" as a Run with a wire path only when its parent has one.
ac5: python3 scripts/check_docs.py and its --self-test pass; no planning ids in user-facing text.
