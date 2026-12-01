+++
id = "dec-pte4en"
kind = "decision"
title = "provider.api_key refusal names a raw key, not the mask"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/config.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 12 (provider.api_key refusal). The refusal no longer names the `secret:****` mask. It names what was typed without echoing it: `(a raw key, not shown)` for anything that is not a reference, `secret:` for a bare prefix, `(empty)` for nothing, and the reason says it is a raw key and points to `secret:NAME`. A bare `secret:` is the only typed text echoed, because it cannot be a key.
