+++
id = "int-x763x8"
kind = "intent"
title = "Deferred: open_descendants and open_children count every open Run whoever opened it"
created = "2026-12-11"
tags = ["bmad", "deferred", "status-done"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@The pages and one message said the per-ro... bec0ab87#9ecdf9a2"
+++

The pages and one message said the per-root cap counts the Runs Callers created. source_spec: docs-port findings item 29 (point 2) summary: open_descendants and open_children count every open Run whoever opened it; only a Caller's open, announce or hint is refused. Five pages and RunError's message said otherwise. evidence: crates/hekma-engine/src/store/runs_sqlite.rs (open_descendants, open_children), domain/runs/mod.rs. resolved: pages, CHANGELOG, the message and the constant's doc say so. 2026-12-10

Deferred from: From the docs-port findings, item 29 (Websites & Content, ktesio.dev TODO, checked at cc2c7748 and 46b1cb31) — 2026-12-10
Status: done
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
