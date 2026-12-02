+++
id = "ctl-rg0ewp"
kind = "control"
title = "Docs carry no 'when X ships' line: flip it in the change that ships X"
created = "2026-12-01"
paths = ["docs/**", "README.md"]
tags = ["docs-currency"]
source = "_bmad-output/implementation-artifacts/epic-23-retro-2026-12-01.md"
check = '! grep -rniE "when [a-z0-9 ,/-]{3,50} ships" docs/ README.md'
severity = "warn"
+++

docs/run-keys.md kept "When wire hold ships..." for a day after 23-4 merged (removed in 14fcbe8e). A story that ships a feature rewrites the future-tense lines about it in the same change. Exit 0 = no such line.
