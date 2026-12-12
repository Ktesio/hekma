+++
id = "int-zf2a83"
kind = "intent"
title = "Deferred: the keyed branch of run_verb_target words its way out for a Run that holds a key"
created = "2026-12-12"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A keyless Run with a keyed Run beneath it... 45602811#d84d46a6"
+++

A keyless Run with a keyed Run beneath it is told to act on the calls made "with its Run Key (or the Run Key of a Run beneath it)", though it never held one. source_spec: docs-port findings item 33 (point 2, the message text) summary: the keyed branch of run_verb_target words its way out for a Run that holds a key; a keyless parent reached only through a child's key reads as if it had one. evidence: run_verb_target in crates/hekma-engine/src/domain/runs/verbs.rs (the reaches_proxy branch). Re-run by the docs port on the CLI and the Control API.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
