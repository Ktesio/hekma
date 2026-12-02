+++
id = "int-hqbcdr"
kind = "intent"
title = "Run Keys: minting, hashing, refresh and revocation"
created = "2026-12-02"
links = ["depends_on:int-cyn033", "depends_on:int-r4ca9f"]
supersedes = ["int-950qz3"]
tags = ["bmad", "type-feature", "status-in-progress"]
source = "_bmad-output/implementation-artifacts/spec-22-1-run-keys.md#68d06b37"
+++

Problem: A Run has an id, labels, budgets and a status, but no credential of its own. The Control API has one credential class (the operator/Host bearer), so nothing a Run's own process holds can act on that Run — an in-process framework cannot open a child Run beneath itself without the Operator's bearer, and FR-43's child attribution has no carrier. Every later identity story (the shared proxy's identification, key custody, Scent-Check, announce, the proxy beyond loopback) needs one token format, one hash-at-rest rule, one revocation path that the data path sees on the next call, and on...

Split into 2 parts with 16 acceptance checks; each part is an intent this one depends on.

Status: in-progress
Full text: _bmad-output/implementation-artifacts/spec-22-1-run-keys.md
