+++
id = "dec-mmcgf5"
kind = "decision"
title = "A compacted Run answers 410 run-compacted with the summary in the error body"
created = "2026-12-01"
supersedes = ["dec-dr79th"]
paths = ["crates/hekma-host/src/control/routes.rs", "docs/control-api.md"]
tags = ["docs-port-findings"]
+++

Supersedes dec-dr79th (coordinator's ruling after two reviews). A 200 on `GET /v0/runs/{id}` always means a `run` document; a response with `compacted_run` and no `run` would break clients reading `doc.run`, and the API promises additive-only changes.

A compacted Run answers `410 Gone`, `error.code` `run-compacted` (kind `not_found`), a message naming compaction, and the kept summary at the top level of the error body under `compacted_run`, same `schema_version`. A never-stored id stays `404 run-not-found`. A store failure reading the summary is the API's usual store error (500, code `store`), never a 404 (AI-18); the CLI surfaces the same error instead of "not found". `hekma run show` still prints the summary.
