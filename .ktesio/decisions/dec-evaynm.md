+++
id = "dec-evaynm"
kind = "decision"
title = "schema_version on GET /v0/host and POST /v0/host/upgrade (user ruling)"
created = "2026-12-01"
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["docs-port-findings"]
+++

Item 23(b). The user ruled (Islam, 2026-12-01): "Add schema_version". `GET /v0/host` and `POST /v0/host/upgrade` now carry `schema_version` (the Control API's CONTROL_API_SCHEMA_VERSION, 1) like every other route; additive. docs/control-api.md and the CHANGELOG updated; tests in control_api.rs and the routes unit test. Not unattended: a user ruling.
