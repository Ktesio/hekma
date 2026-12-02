+++
id = "dec-b44gcd"
kind = "decision"
title = "Reconcile submitted_by is always operator: documented"
created = "2026-12-01"
paths = ["crates/hekma-host/src/control/routes.rs"]
tags = ["docs-port-findings", "unattended"]
+++

Ruling (docs, no code change): every submission through the CLI or Control API is recorded `submitted_by: "operator"`.

Finding: submitted_by is always "operator" on those surfaces. The Control API resolves one Operator bearer class (plus Run Key, refresh, announce and proxy-access, none of which may reconcile); there is no Host credential, so no caller identity exists to record. An open deferred item already waits on a separate Host credential class. `Engine::reconcile_run` takes a `RunActor`, so an embedder submitting as `Host` is recorded `host`.

Decision: keep as is and document it (runs.md, control-api.md, commands.md, --help, changelog). Guessing "host" from `source: host` would be unauthenticated: `source` says who confirmed the figures, not who submitted them. Pinned with the control_api assertion that a `source: host` submission is still `operator`.

Revisit when the Control API gains a Host credential class.
