+++
id = "int-khj0s2"
kind = "intent"
title = "Deferred: hekma rm --force now drops the removed instance's Runs' keys from the published key index in the ..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-22-1-run-keys.md (s...~2#02fe516c"
+++

source_spec: spec-22-1-run-keys.md (security review pass 1, L9 remainder) summary: hekma rm --force now drops the removed instance's Runs' keys from the published key index in the same commit (fixed in the review's fix round), but the tokens rows themselves still go with the instance through ON DELETE CASCADE, so hekma run keys can no longer list them; the credential events in the outbox keep the history. Decide whether a removed instance's credential rows should be kept as an audit trail (and the foreign key relaxed). evidence: store/tokens_sqlite.rs (tokens.run_id … ON DELETE CASCADE), ...

Deferred from: Deferred from: implementation of spec-21-6-selectors-and-hekma-budget (2026-11-12)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
