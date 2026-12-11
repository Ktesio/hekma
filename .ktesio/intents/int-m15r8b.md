+++
id = "int-m15r8b"
kind = "intent"
title = "Item 30: a refused hold, release, reject or reroute of one Run prints the results document under --json"
created = "2026-12-11"
supersedes = ["int-58936x"]
paths = ["crates/hekma/src/cli/hold.rs"]
tags = ["cli", "status-done"]
+++

Problem: a refused `hekma hold|release|reject|reroute <run-id> --json` prints no results document, only the stderr line, while a refused `hekma agent resume --json` prints one with outcome "refused". Docs-port item 30, point 3. Ruled by the owner 2026-12-11: print the document.

Acceptance checks:
ac1: Given a Service Host that refuses a single hold-family verb, then with --json stdout is the results document with one row, outcome "refused", the refusal's code and message, and the exit code is unchanged.
ac2: Without --json the output is unchanged (stderr only).
ac3: docs/commands.md, CHANGELOG and RELEASE_NOTES say it; no planning ids.
