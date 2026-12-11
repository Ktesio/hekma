+++
id = "int-5qehrd"
kind = "intent"
title = "Deferred: the CHANGELOG still said an agent's pause covers a Run beneath an ended one, and a conformance co..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@Leftover wording about Runs beneath an en... c49f8feb#fa9fe978"
+++

Leftover wording about Runs beneath an ended Run. source_spec: docs-port findings item 29 (point 5) summary: the CHANGELOG still said an agent's pause covers a Run beneath an ended one, and a conformance comment said a held Run's end frees the Runs beneath; since ending a Run ends every Run beneath it, neither can happen. evidence: crates/hekma-conformance/src/sm7.rs. resolved: both reworded. 2026-12-10

Deferred from: From the docs-port findings, item 29 (Websites & Content, ktesio.dev TODO, checked at cc2c7748 and 46b1cb31) — 2026-12-10
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
