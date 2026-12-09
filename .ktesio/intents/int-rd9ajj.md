+++
id = "int-rd9ajj"
kind = "intent"
title = "Closing any parent Run ends the child Runs opened under it"
created = "2026-12-08"
links = ["implements:dec-ryffsq"]
supersedes = ["int-0m56ax"]
paths = ["crates/hekma-engine/src/domain/runs/ops.rs", "docs/runs.md", "docs/announce.md"]
tags = ["sweep", "runs", "bug", "status-done"]
+++

Problem: an opened child Run ends with its parent only when the parent is a supervised agent's process-owning Run. Closing a grouping Run (a "review PR 42" Run with "tests" and "lint" opened under it) leaves its children open, any Run Keys they hold stay valid, and under the default sweep scope nothing ends them. Islam ruled on 2026-12-08 (dec-ryffsq) that a child ends when any parent ends.

Acceptance checks:
ac1: Given a child Run opened under a Run that owns no process, when that parent is closed, then every open Run beneath it ends and their Run Keys and refresh credentials are revoked.
ac2: Given a parent that ends any other way (its binding removed, the sweep's silent window), then the child Runs opened under it with `hekma run open` or `POST /v0/runs` end too.
ac3: Given a supervised agent stops, then the Runs inside it end as they do today.
ac4: docs/runs.md and docs/announce.md no longer say a child of a Run that owns no process outlives it; CHANGELOG.md and docs/RELEASE_NOTES.md carry the change.
ac5: Enforcement and metering code: AI-55 two-pass review; fmt, clippy, workspace tests, coverage and check_docs pass.

Open before building: whether wire Runs a parent hint created (split and hint children) count as "opened" children under this ruling. The comments citing the superseded dec-q9m7d1 (domain/runs/announce.rs, announce_tests.rs) and dec-svksnr (domain/policy_breach_plan.rs) move to dec-ryffsq and dec-ahhe0d in the same change.

Status: done
