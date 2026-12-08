+++
id = "dec-x5rt5h"
kind = "decision"
title = "POST /v1/metrics credential matrix: a revoked proxy-access credential stays unauthorized"
created = "2026-12-08"
supersedes = ["dec-95vkfs"]
paths = ["crates/hekma-host/src/otlp/intake.rs", "crates/hekma-host/src/control/auth.rs", "docs/control-api.md"]
tags = ["docs-port-findings"]
+++

Supersedes dec-95vkfs on the `401` rows, which it stated wrongly: commit 34bfbc98 corrected the docs and pinned the behaviour in `the_otlp_intake_refuses_by_credential_class_and_by_the_content_type_header` and in `gate`'s unit test (control/auth.rs). No behaviour changed. Checked at 8b0fbbc4.

...Content-Type (docs fixed, tests added)

Finding: docs/telemetry.md and docs/control-api.md said every credential class but the announce credential gets `403` on `POST /v1/metrics`, and that `415` is for a body that is not JSON.

Ruling (docs, behaviour kept): verified on the code and pinned by `the_otlp_intake_refuses_by_credential_class_and_by_the_content_type_header`.
- `200`: the announce credential.
- `403 forbidden`: the operator bearer, an active Run Key, an active refresh credential (recognised, not revoked, class not allowed). Except: a supervised Run's key presented beyond loopback is `401 unauthorized`.
- `401 unauthorized`: no credential, a value never issued, and a binding's proxy-access credential (`hk_pxy_`; the engine's credential state knows it as no Control API credential, so it falls through to unauthorized).
- `401 credential-revoked`: a revoked announce credential, Run Key or refresh credential, a Run Key whose Run ended, a refresh credential already traded in. A binding's proxy-access credential is `401 unauthorized` revoked or not, since no Control API route accepts the class.
- `415`: decided by the `Content-Type` header alone. A JSON body sent as `application/x-protobuf`, `application/grpc`, `text/plain` or with no `Content-Type` is `415`; protobuf bytes sent as `application/json` are read as JSON and are a `400`. The credential is judged before the header, so an unauthenticated protobuf post is `401`.

Why not change the code: refusing a proxy-access credential with `401` is the same answer every Control API route gives it (nothing on the Control API accepts that class), and a Control API client cannot tell "recognised but not allowed" from "unknown" for a credential it can never use there. The authority matrix in docs/control-api.md gains a `POST /v1/metrics` column and a line about the proxy-access credential.

Also here: the announce credential's issue note (server `note` and CLI stderr) now names `/v1/metrics` beside announce, heartbeat and close; both texts are asserted by the existing issue tests.
