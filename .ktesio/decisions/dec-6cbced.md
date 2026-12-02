+++
id = "dec-6cbced"
kind = "decision"
title = "PUT /v0/retention body rejections carry the invalid-retention code"
created = "2026-12-01"
paths = ["crates/hekma-host/src/control/routes.rs", "docs/control-api.md"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port item 20, bullet 5. `PUT /v0/retention` with a negative number or an unknown field answered 422 with no `error.code`, beside `400 invalid-retention` for 0.

Finding on the API's other routes: every body the JSON extractor rejects (422, 400 malformed, 415) answers `kind: invalid_body` with no code on every route; codes exist only where a handler maps an engine error (Run routes, bindings, retention's own range check). So there was no consistent code to copy.

Ruling (unattended): the retention route names its own refusal. Any rejection of the `PUT /v0/retention` body carries `error.code` `invalid-retention`, status unchanged (422, 400 or 415), `kind` unchanged (`invalid_body`). One code then names every refused change on the route, whether it is the range check or the shape check. A new `ApiError::with_code` does it; the other routes' extractor errors are left alone (a global code is a wider change nobody asked for). Docs: the retention section and the Errors preface.

Done: test extended in `the_retention_route_is_operator_only_and_moves_either_window` (422 shapes, malformed 400, missing content type 415).
