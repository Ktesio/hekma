+++
id = "int-ajdhjz"
kind = "intent"
title = 'Deferred: a child held with no hold of its own under a held ancestor is refused "held by parent … until t...'
created = "2026-12-12"
supersedes = ["int-n78n20"]
tags = ["bmad", "deferred", "status-done", "state-by-hand"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A set resume or release refuses, at plan ... c585caa4#b5b0a24b"
+++

A set resume or release refuses, at plan time, a child held only by its parent, even when the same set resumes that parent. source_spec: docs-port findings item 31 (point 1 review, intent int-sm5vxj) summary: a child held with no hold of its own under a held ancestor is refused "held by parent … until that ancestor resumes" when the set plans, from the state before any member acts. If the same set resumes or releases that ancestor, the child ends active under a refused row (exit 4): the same stale answer the still_parked fix removed, on a refused row. The ruling kept refusals as they are, so this needs Islam's call. evidence: crates/hekma-engine/src/engine.rs (plan_run_verb, the held-ancestor refusal) and crates/hekma-engine/src/domain/runs/dispositions.rs (apply, the release arm). Found from code only.

Deferred from: From the docs-port findings, item 30 (Websites & Content, ktesio.dev TODO, checked at 46b1cb3) — 2026-12-11
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at dbe434c8ac74
