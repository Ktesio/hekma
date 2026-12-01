+++
id = "int-wxz2nt"
kind = "intent"
title = "Deferred: hekma binding create takes no --identity-headers"
created = "2026-12-01"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-21-8-gateway-comple...~3#d837f7ce"
+++

source_spec: spec-21-8-gateway-complement.md (Tasks 6: the CLI) summary: hekma binding create takes no --identity-headers; a binding's own setting is set with binding set (the create body accepts identity_headers on the Control API). hekma proxy show learns forced_by_flag only from a running host, asked with a bounded call and never started; without one it reports the stored setting. evidence: crates/hekma/src/cli/{binding,proxy}.rs. Trigger: an Operator asking to create and set in one command.

Deferred from: From spec-21-8 (gateway complement — identity headers and recipes) — build, 2026-11-14
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
