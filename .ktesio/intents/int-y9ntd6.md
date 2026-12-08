+++
id = "int-y9ntd6"
kind = "intent"
title = 'Deferred: a timeout or broken connection on POST /v0/host/upgrade prints "the host refused the upgrade: <Ru...'
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma serve --upgrade renders a transport... 10576257#82f9d9e1"
+++

hekma serve --upgrade renders a transport failure as a refusal. source_spec: docs-port findings items 25–26 (found on the way) summary: a timeout or broken connection on POST /v0/host/upgrade prints "the host refused the upgrade: <Rust debug text>" (call_message in crates/hekma/src/cli/serve.rs falls back to {:?}), which reads as a refusal. evidence: crates/hekma/src/cli/serve.rs call_message; CallError has no Display.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
