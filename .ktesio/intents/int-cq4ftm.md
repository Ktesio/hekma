+++
id = "int-cq4ftm"
kind = "intent"
title = "Deferred: the next call under the same identity opens a fresh Run, and the reject ends with the old one"
created = "2026-12-11"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@stop on a binding's or split Run does not... f2d3bc64#5cf18775"
+++

stop on a binding's or split Run does not keep refusing the client. source_spec: docs-port findings item 29 (found while checking point 7) summary: the next call under the same identity opens a fresh Run, and the reject ends with the old one; announce.md says this for the silent window, not for stop. evidence: crates/hekma-engine/src/domain/runs/wire.rs (releasing an ended Run's identity). Found from code only.

Deferred from: From the docs-port findings, item 29 (Websites & Content, ktesio.dev TODO, checked at cc2c7748 and 46b1cb31) — 2026-12-10
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
