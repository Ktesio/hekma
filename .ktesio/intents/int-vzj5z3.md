+++
id = "int-vzj5z3"
kind = "intent"
title = "11-2 Config & secrets batch — atomic writes, env-shadow warning, secret-to-flag steer, leading-dash values"
created = "2026-11-29"
tags = ["bmad", "type-bugfix", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-11-2-config-and-secrets-batch.md#d2b4e1b2"
+++

Problem: Six retro items (AI-24/26/27/28/33/39) record config-surface robustness gaps: set_config and the config-file renderer write agents' config files non-atomically (a crash mid-write truncates them), a mapped env target silently shadows a base-launch env var with no trace, a secret:NAME value mapped to a FLAG target puts a cleartext secret into argv with no warning at set time or start time, and kt agent config set rejects leading-dash values at the clap parse layer.

Acceptance checks:
ac1: Given any set_config or config-file render, when the process dies at ANY point during the write, then the target file holds either the complete old or complete new bytes and no temp residue remains
ac2: Given a mapped env target whose name exists in the base launch env, when the instance starts, then the config value wins AND one diagnostic names the shadowed variable
ac3: Given a secret: value set on a flag-targeted key, when it is set and again when the instance starts, then a warning names the cleartext-into-argv risk each time — and the command/start still succeeds (warn-only)
ac4: Given kt agent config set svc key -x without --, when it runs, then the value round-trips verbatim (exit 0)
ac5: Given the full battery, when run at story end, then all green

Status: done
Full text: _bmad-output/implementation-artifacts/spec-11-2-config-and-secrets-batch.md
