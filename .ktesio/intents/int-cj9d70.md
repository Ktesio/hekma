+++
id = "int-cj9d70"
kind = "intent"
title = "Deferred: silent_ends_at is hidden only for a Run kept because of a Run beneath"
created = "2026-12-11"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@A parked silent Run with nothing busy ben... 9fe60c7b#6570953b"
+++

A parked silent Run with nothing busy beneath it still shows an end time. source_spec: docs-port findings item 29 (found while checking point 4) summary: silent_ends_at is hidden only for a Run kept because of a Run beneath; the sweep does not end a parked Run, so the time passes with nothing happening. evidence: crates/hekma-engine/src/domain/runs/listing.rs, ops.rs, lease.rs.

Deferred from: From the docs-port findings, item 29 (Websites & Content, ktesio.dev TODO, checked at cc2c7748 and 46b1cb31) — 2026-12-10
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
