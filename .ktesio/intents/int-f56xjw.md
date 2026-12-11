+++
id = "int-f56xjw"
kind = "intent"
title = "Item 30: a hold-family set answers held, released, rejected and rerouted, as one Run does"
created = "2026-12-11"
supersedes = ["int-gkew53"]
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["runs", "cli", "status-done"]
+++

Problem: the hold family answers a Selector's set and the Control API's set routes with the bare verb as `outcome` (`hold`, `release`), while one Run answers `held`, `released` and every other verb's set answers its past tense. Docs-port item 30, point 2. Ruled by the owner 2026-12-11: use held/released.

Acceptance checks:
ac1: Given a set hold, release, reject or reroute through the Control API or a CLI Selector, then each acted row's outcome is held, released, rejected or rerouted.
ac2: Given a set member that needed no change, then its outcome stays unchanged.
ac3: docs/control-api.md, CHANGELOG and RELEASE_NOTES say it; no planning ids.
