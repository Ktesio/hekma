+++
id = "int-fjecwj"
kind = "intent"
title = "Deferred: hekma rm --force now drops the removed instance's Runs' keys from the published key index in the ..."
created = "2026-12-02"
supersedes = ["int-khj0s2"]
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@hekma rm --force now drops the removed in... 98c720c2#f6fa29e3"
+++

source_spec: spec-22-1-run-keys.md (security review pass 1, L9 remainder) summary: hekma rm --force now drops the removed instance's Runs' keys from the published key index in the same commit (fixed in the review's fix round), but the tokens rows themselves still go with the instance through ON DELETE CASCADE, so hekma run keys can no longer list them; the credential events in the outbox keep the history. Decide whether a removed instance's credential rows should be kept as an audit trail (and the foreign key relaxed). evidence: store/tokens_sqlite.rs (tokens.run_id … ON DELETE CASCADE), domain/registry.rs (remove). Trigger: story 23.1 (the proxy and its audit surface) or the first audit-export story, whichever lands first.

Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
