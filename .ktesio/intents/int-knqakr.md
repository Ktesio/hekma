+++
id = "int-knqakr"
kind = "intent"
title = "Deferred: ops::open_child still starts a child held only under a held direct parent"
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A child opened with hekma run open under ... c1996364#9cb92500"
+++

A child opened with hekma run open under a Run held from further up starts active (not fixed). source_spec: docs-port findings item 25, review of PR #513 (the announce.rs nit, extended) summary: ops::open_child still starts a child held only under a held direct parent. The sweep spares the child either way (its stand is read from the chain), but its status reads active while its calls wait. evidence: crates/hekma-engine/src/domain/runs/ops.rs (open_child). Trigger: the next open_child change; use the same rule as wire.rs and announce.rs, minding children with no wire path.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
