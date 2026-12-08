+++
id = "int-yfsz03"
kind = "intent"
title = "Deferred: control-api.md said every route but a few omits error.code (auth, calls, Policy, custody start an..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Doc slips from the item-25 re-run f249a9cb#a0938b68"
+++

Doc slips from the item-25 re-run. source_spec: docs-port findings items 25–26 (doc slips) summary: control-api.md said every route but a few omits error.code (auth, calls, Policy, custody start and sweep add codes); hosting.md said a refused upgrade points at serve.log (it prints the host's reason; only the 150 s stall points at the log, which is serve.log only for an auto-started host); the CHANGELOG said the started notice "always names" reconnected detached agents (not after an in-place upgrade); run-keys.md omitted the bypass list's re-composition on a binding/upstream/custody change; the held-child remedy named a nonexistent hekma run release; the CHANGELOG said every other route on a compacted Run is a 404 (reconciliation is a 409). evidence: checked against the code at 51d06bc7 (findings note in the shared session notes, item-25-26-slips-findings.md). resolved: docs, the stall message and the remedy text corrected; tests in verbs.rs and dispositions_tests.rs pin hekma release 2026-12-03

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
