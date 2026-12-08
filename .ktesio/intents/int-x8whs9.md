+++
id = "int-x8whs9"
kind = "intent"
title = "Deferred: The earlier entries naming story 23.1, as this build leaves them"
created = "2026-12-08"
supersedes = ["int-4gvr6e"]
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The earlier entries naming story 23.1, as... f6f124da#d39068e7"
+++

source_spec: spec-23-1-shared-metering-proxy.md (Deferrals: existing entries this story closes) summary: The earlier entries naming story 23.1, as this build leaves them. evidence: the spec's Deferrals list and the build's tests. resolved: story 23-1 (2026-11-13, ktesio/23-1-shared-proxy): 21-1 instance-less dedup: a usage row on a Run with no Agent Instance must carry a call id (store/run_store_sqlite.rs), and proxied rows key on (run, call id). 21-1 calls store: created (<state dir>/calls/), with rotation left to 24.4. 21-2 child usage before 23.1: attributed calls commit through the pipeline job. 21-3 wire enforcement through the proxy: done for warn and block (block at any depth with a wire path); pause/stop below supervised stay with 23.4. 21-5 wire usage on the listing: the Run rollup is keyed by run id; run show reads it too (a bug fixed in this build). 22-1's proxy halves of R1.6/R1.8/R1.12, and announce-credential issuance: done. 22-1 cross-engine revocation: picked up within 1 s by the foreign-commit reload; the O(changed) refinement stays with 24.4. The 19-2 fenced-marker entry stays with 23.4, and the 21-9 Caller upsert's first caller with 23.2.

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at 7c0a48bf3af5
