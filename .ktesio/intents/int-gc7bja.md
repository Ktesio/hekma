+++
id = "int-gc7bja"
kind = "intent"
title = "Deferred: the set --dry-run plans each member on the read-only engine from the state before any member acts..."
created = "2026-12-12"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A set release --dry-run words each Run's ... b94e801b#be723c0d"
+++

A set release --dry-run words each Run's qualifier from the state before the set, so a Run is told a hold on another member stands. source_spec: docs-port findings item 32 (point 3 review, intent int-jf9y6t) summary: the set --dry-run plans each member on the read-only engine from the state before any member acts, so a Run listed first is told "held too, by the hold on Run <parent>" though the same set releases that parent. The act re-words each row once the set has acted; the dry run does not. Left alone because the set planners are being reworked in another change. evidence: plan_one in crates/hekma/src/cli/hold.rs and plan in crates/hekma-engine/src/domain/runs/dispositions.rs. Found from code only.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 2e33f3794341
