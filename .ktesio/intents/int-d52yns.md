+++
id = "int-d52yns"
kind = "intent"
title = 'Deferred: crates/hekma-engine/tests/hermes.rs carries the same misattributed SAFETY comment ("edition 2024 ...'
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-20-3-adapter-galler...~3#15f3f1ad"
+++

source_spec: spec-20-3-adapter-gallery.md (review finding: same comment error upstream) summary: crates/hekma-engine/tests/hermes.rs carries the same misattributed SAFETY comment ("edition 2024 requires the unsafe block") — fixed in the gallery test, deferred there (untouched file). evidence: set_var/remove_var are unsafe on all editions since Rust 1.82; the workspace is edition 2021. Trigger: any change touching that block.

Deferred from: Deferred from: spec-20-3 review triage (2026-10-24)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
