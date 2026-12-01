+++
id = "dec-fkhjwm"
kind = "decision"
title = "Calls JSON spelling is already fixed; pin it with tests"
created = "2026-12-01"
paths = ["crates/hekma-engine/src/domain/calls.rs", "crates/hekma-host/tests/control_api.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 11 (calls JSON spelling): already fixed on main. CallDisposition, CallOutcome and StatusClass serialize kebab-case or by explicit rename, and the CHANGELOG already says so. Ruling: no code change; add the missing pin. A unit test serializes a call record with serde_json and asserts `pass`, `upstream-error`, `2xx`/`5xx`/`transport-error` (and a newer build's raw value), and the control_api test asserts the same spellings on GET /v0/calls and the by-id record.
