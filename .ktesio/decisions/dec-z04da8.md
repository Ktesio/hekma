+++
id = "dec-z04da8"
kind = "decision"
title = "token_id filter is validated in the engine, never echoed"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/store/calls_read.rs", "crates/hekma-engine/src/domain/calls.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 11/brief (--token-id). The shape check lives in the engine's one calls-query validation site, so the CLI (exit 2 through RunInvalid) and GET /v0/calls (400 invalid-filter) refuse the same values: a token id is exactly 12 lowercase hex characters. The refusal never repeats the value, because a user could paste a whole Run Key. CallError::InvalidFilter's message becomes "invalid <param>: <detail>" so it reads for a non-list filter too (its old wording said "must be one of the values this build knows"). Alternative not taken: a new CallError variant, which would touch the CLI mapping, the host error table and the code list for one more case.
