+++
id = "int-bymt1f"
kind = "intent"
title = "Deferred: it reads the compaction counts right after the compacted Run appears, so on a loaded machine it c..."
created = "2026-12-08"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@retention_pass::an_engine_with_no_proxy_s... 12081198#f3e9a91d"
+++

retention_pass::an_engine_with_no_proxy_still_compacts_and_deletes_at_start can fail under load. source_spec: docs-port findings items 25–26 (a full workspace run on a loaded machine, 2026-12-03) summary: it reads the compaction counts right after the compacted Run appears, so on a loaded machine it can read them before the pass records them; it passed 3 of 3 alone. evidence: crates/hekma-engine/tests/retention_pass.rs. Trigger: the next change to the retention pass's recording; wait for the counts (or the pass's diagnostic) instead of the compacted row.

Deferred from: From the docs-port findings, items 25–26 (Websites & Content re-run at 284afd81) — 2026-12-03
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
