+++
id = "dec-vgk1vb"
kind = "decision"
title = "A start that key custody refuses answers 409 custody-refused"
created = "2026-12-01"
paths = ["crates/hekma-host/src/control/error.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Docs-port finding 12 (ktesio.dev TODO, Upstream item 12): `EngineError::Custody` had no arm in the Control API's error mapper, so a start that key custody refuses answered `500 internal`, which reads as a Hekma fault.

Decision: it answers `409 conflict` with the stable machine code `custody-refused`. The error body keeps the engine's own message (the remediation, never a secret) and the encoded engine error, so a linking client still decodes the typed `Custody` variant.

Why 409 and not 422: every custody refusal is a conflict between a well-formed start and the instance's stored configuration or state (an engine-observed agent with no held provider key, a second delivery of the same key, a provider variable in the environment, an origin that cannot be pinned). The request itself is valid; the operator fixes the configuration and starts again, and the refusal fires before any state change. That is the class the mapper already gives `PauseCommandFailed`, `DrainRefused` and `NotRunning` (409). 422 is used nowhere in the Control API except for axum's own typed-body rejections, so using it here would add a second meaning to it.

Pinned by `a_start_key_custody_refuses_maps_409_with_its_own_code_never_500` (mapper) and `a_start_that_key_custody_refuses_answers_409_custody_refused_not_500` (over HTTP, instance stays `registered`). Listed in docs/control-api.md.
