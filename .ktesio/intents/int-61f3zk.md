+++
id = "int-61f3zk"
kind = "intent"
title = "Run Keys: minting, hashing, refresh and revocation"
created = "2026-12-08"
links = ["depends_on:int-89tc9j", "depends_on:int-vc1rk7"]
supersedes = ["int-1e0a0k", "int-48x7fd"]
tags = ["bmad", "type-feature", "status-done"]
source = "_bmad-output/implementation-artifacts/spec-22-1-run-keys.md#a91eb5fb.583d8f2d"
+++

Problem: A Run has an id, labels, budgets and a status, but no credential of its own. The Control API has one credential class (the operator/Host bearer), so nothing a Run's own process holds can act on that Run — an in-process framework cannot open a child Run beneath itself without the Operator's bearer, and FR-43's child attribution has no carrier. Every later identity story (the shared proxy's identification, key custody, Scent-Check, announce, the proxy beyond loopback) needs one token format, one hash-at-rest rule, one revocation path that the data path sees on the next call, and on...

Split into 2 parts with 16 acceptance checks; each part is an intent this one depends on.

Status: done
Full text: _bmad-output/implementation-artifacts/spec-22-1-run-keys.md at 7c0a48bf3af5
