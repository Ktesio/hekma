+++
id = "int-dnrj2h"
kind = "intent"
title = "Deferred: the reject ends with the Run it was set on, and the next call under the same identity opens a fre..."
created = "2026-12-11"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@stop on a binding's Run or a hint split r... 145279ce#628944c9"
+++

stop on a binding's Run or a hint split refuses nothing after the end. source_spec: docs-port findings item 29 (found while verifying point 7) summary: the reject ends with the Run it was set on, and the next call under the same identity opens a fresh Run, so the client is served again. docs/announce.md says so for the silent window, not for stop; the CLI note says stop rejects its model calls. evidence: crates/hekma-engine/src/domain/runs/wire.rs (an ended Run's identity is released). Trigger: an Operator expecting agent stop <run id> to keep a binding's client out.

Deferred from: From the docs-port findings, item 29 (stop and drain end cause; intent int-tmzkm9, 2026-12-10)
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md at b330e7e7912b
