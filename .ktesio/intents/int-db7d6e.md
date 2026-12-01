+++
id = "int-db7d6e"
kind = "intent"
title = "Pin the set act's wire-error families keeping their own class"
created = "2026-12-01"
paths = ["crates/hekma/src/cli/fanout.rs"]
tags = ["coverage"]
+++

Problem: `Refusal::from_error_object` (crates/hekma/src/cli/fanout.rs) decodes a
set act's per-Run wire error back to its family — a registry-family error maps
onto the registry diagnostic, a config-family error onto the config one, the
decoded wording is the refusal's message (never the envelope's own), and the
envelope's code passes through untouched (defaulting to `engine` when absent) —
and no test of its own held those arms.

Acceptance checks:
ac1: `cargo test -p hekma --lib a_registry_or_config_engine_error_keeps_its_family_from_the_error_object` passes — a registry-family engine error in the error object maps onto the registry diagnostic with the decoded wording as the message while the envelope's message does not win and the envelope's code passes through; a config-family error on the same path maps onto the config diagnostic with its own wording, and an absent envelope code defaults to `engine`.

Scope: tests only — crates/hekma/src/cli/fanout.rs (mod tests). No production
change.
