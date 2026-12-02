+++
id = "dec-dr79th"
kind = "decision"
title = "GET /v0/runs/{id} answers a compacted Run's summary, as the CLI does"
created = "2026-12-01"
paths = ["crates/hekma-host/src/control/routes.rs", "docs/control-api.md"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 20, bullet 2. `hekma run show` answers a compacted Run's summary; `GET /v0/runs/{id}` answered 404 run-not-found for it. The deferred item int-fskb38 said "Trigger: a Host asking for compacted Runs over the API"; the docs port is that ask.

Ruling (default direction, unattended): the Control API answers the same summary over the same surface. `GET /v0/runs/{id}` for a compacted Run is `200 {"schema_version": 1, "compacted_run": {...}}`, the exact document `hekma run show --json` prints; the `compacted_run` key in place of `run` is the marker (no new field on the live document, so existing clients are untouched). An id never stored stays `404 run-not-found`; a store failure reading the summary also stays the original not-found rather than a 500. Only this one read answers a compacted Run; the labels, limits and verb routes stay 404. The route is Operator-family, so no Run Key scope question arises.

Done: routes.rs/dto.rs, test `a_compacted_run_answers_its_summary_over_the_api_as_the_cli_shows_it`, docs/control-api.md and docs/runs.md.
