+++
id = "int-y0c24x"
kind = "intent"
title = "Deferred: hekma agent start --detach still refuses an engine-observed agent (exit 5), though under a Servic..."
created = "2026-11-29"
tags = ["bmad", "deferred", "status-open"]
source = "_bmad-output/implementation-artifacts/deferred-work.md@source_spec: spec-23-1-shared-meterin...~6#b3a8d03e"
+++

source_spec: spec-23-1-shared-metering-proxy.md (build: the owner's question in the ledger) summary: hekma agent start --detach still refuses an engine-observed agent (exit 5), though under a Service Host the proxy's sticky port means a later host serves the agent's base URL again. Lifting the refusal changes a frozen exit-code contract and the start --help text. evidence: domain/supervisor/spawn.rs (DetachRefused), crates/hekma/tests/agent_cli.rs (start_detach_of_an_engine_observed_instance_is_refused_with_exit_code_5). Trigger: the owner's ruling (decisions ledger, item 9).

Deferred from: From spec-23-1 (the shared Metering Proxy) — build, 2026-11-13
Status: open
Source: _bmad-output/implementation-artifacts/deferred-work.md
